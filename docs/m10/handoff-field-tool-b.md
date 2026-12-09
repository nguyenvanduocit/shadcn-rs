# FIELD-TOOL-B brief (tools lane, cap 3)

Canonical sources:
- ADR-0051 §4 (records, attribution, present v2 per D316), §5 (perf incidents), §7 (logs and RUM shapes), §8
  (investigator commands), §11 (acceptance: class 11 investigator referee, fixtures current,
  `python3 tools/field.py selftest-obs`).
- Decisions D316, D318, D319, D320 in docs/decisions.tsv.
- Issues 823, 824, 829, 850, 855, 863, 872 in docs/issues.tsv. The issue id is the row number minus 1.

## Goal

From pulled logs and RUM alone, an agent can run `tools/field.py explain` and `interaction`, `timeline`, `rank`,
`flame`, `diff`. It then says, for each frame and interaction:
- why the frame ran: the detector bit, the cause and the page;
- what changed against what was recomputed (waste);
- where: the site path;
- when: frame, present, shown time and input-to-shown.

Everything FIELD-DETECT and FIELD-SEND-B now send must decode (commit 71328eaa).

## Items

1. Issue 872, frames blob v2.
   - Decode it in tools/field_profile.py: the OS-window header, 64-byte present records, and ULEB128 member counts
     with 12-byte entries.
   - Index each (session, OS window, input_seq) to its present_seq.
   - Deduplicate repeated captures.
   - Reject conflicting membership.
   - Compute input-to-shown from shown_ns − arrival_ns.
2. Detector bits.
   - Read `detectors` at FrameRecord offset 256 with the bit names in ADR-0051 §3.7, plus present flag 64 (gesture
     latency, D319).
   - Read perf incident logs (§5 fields) and the RUM errors joined to them. A standalone gesture incident (D320) has
     only window + first_input_seq.
   - `explain` leads with them.
3. RUM.
   - One view per page visit, with view ids.
   - Action context join keys: frame, input_seq, present ids, input_kind.
   - One scroll action per gesture, with frames, missed, distance and p95.
   - `timeline` and `interaction` join each action to its frame and present exactly. No guessing by time when the
     keys are present.
4. New log keys.
   - Issues 850, 855 and 863: frames_unsent, the dropped.* family, names_cut, dropped.lost_frames, frames_sent,
     dropped.volume_frames, resident_bytes and cpu_us.
   - FIELD-SEND-B added dropped.rum, incidents_unsent and the RUM drop priority.
   - The decoder reads them, and the fixtures README names them. The source of truth is crates/gui-telemetry/README.md
     and the code in crates/gui-telemetry/src.
5. Fixtures.
   - Regenerate tools/fixtures/field/ with `make-fixtures` so they hold:
     - v2 present blobs;
     - detector bits;
     - a perf incident;
     - two page visits;
     - a scroll gesture;
     - a sparse membership case (UI handles [1, 3], compositor [2]).
   - `selftest-obs` must check each of these through the commands an agent uses. The expected answers must be
     computed independently of the decoder under test (class 11 referee).
   - Show that a deliberately broken decoder fails it, for example one that drops flag 64 or reads membership by
     range.
6. Issues 823 and 824. Correct the ADR-0051 §4 and §7 tables to match what is built (sizes, field order, JSON
   shapes). Edit the as-built text only, not decisions.
7. Issue 829. `field_dd.rum_query` must enforce the gui-telemetry application itself, and refuse cleanly when none is
   configured.

## Paths

tools/field.py, tools/field_profile.py, tools/field_dd.py, tools/fixtures/field/, and
docs/adr/0051-field-data-explains-every-frame.md (§4 and §7 tables only).

## Not yours

crates/ (FIELD-CLOSE works in gui-telemetry and gui in parallel). If the decoder exposes a sender bug, file it with
`guard.py issue`.

## Rules

- Never read `.env`, never print a token, and make no live Datadog calls. Everything works offline on fixtures.
- Run only `python3 tools/field.py selftest-obs` and `selftest`, plus any focused checks you write. If you need
  real bytes from the sender, you may run a filtered gui-telemetry test, with `SHADCN_RS_AGENT=FIELD-TOOL-B` on every
  cargo call.
- Edit with Edit/Write only.
- Finish with `tools/check.sh <your paths>`.

Append your report to this file, per item:
- what changed;
- the check that proves it, and whether it fails on the broken variant;
- the commands you ran.

## FIELD-TOOL-B r1 report

1. **Frames blob v2 (872).** The decoder reads the OS-window header, 64-byte present, and ULEB128 count of
   12-byte input members. It indexes memberships per session and OS window, deduplicates repeated present
   captures, and rejects a conflicting capture before adding any of its records. Per-input shown time and
   latency come from the enclosing present and each member's own arrival. A hand-packed 128-member blob
   checks the multi-byte count, and focused cases check truncation, an overflowing varint, duplicate captures,
   OS-window isolation and conflicting membership.
2. **Detectors and incidents.** `explain` leads with perf incidents, joined RUM errors, and the detector hits
   from frame and present records. `timeline` reports those same identities. Checked frame attribution and
   RUM error joins for both a gesture carried by its ending present and a standalone gesture.
3. **RUM.** View snapshots coalesce by ID and document revision. Timeline and interaction use the RUM frame
   keys and exact present identities and retain the view and gesture metrics. The interaction flame filter uses
   the same frame join. The referee checks UI keys 1 and 3 against compositor wheel 2 on a shared commit, plus
   the scroll action's first present and the incident's separate ending present.
4. **Log keys (850, 855, 863).** Timeline reads sender counters and process usage, including cut names from
   spill logs. The fixture README records the shapes and RUM drop priority. Checked the counters in both the
   flat intake and nested API formats.
5. **Fixtures and class 11 referee.** Regenerated both logs and RUM sets. Expected identities, timestamps,
   latency and gesture metrics are calculated from the scenario before decoding. The CLI referee rejects an
   in-memory decoder variant that clears flag 64. The existing referee still rejects scrambled causes and
   cleared sites. `selftest-obs` passed 114/114.
6. **ADR (823, 824).** Updated the as-built record and transport descriptions in §§4 and 7 against
   `gui::profile` and the telemetry sender. The conformance checks compare widths, offsets and enum orders
   to the Rust writer, and the fixtures exercise the JSON shapes.
7. **RUM query scope (829).** `rum_query` resolves the configured gui-telemetry application itself, rejects a
   different requested application and raises `DatadogError` when neither configuration nor the shared default
   supplies one. Both checks ran with fixture configuration.

Verification commands ran offline with `PYTHONDONTWRITEBYTECODE=1`.

- `python3 tools/field.py make-fixtures`
- `python3 tools/field.py selftest-obs`
- `python3 tools/field.py selftest`
- `python3 tools/field_dd.py --self-test`
- `git diff --check` on claimed files
- `SHADCN_RS_AGENT=FIELD-TOOL-B tools/check.sh tools/field.py tools/field_profile.py tools/field_dd.py tools/fixtures/field/ docs/adr/0051-field-data-explains-every-frame.md docs/m10/handoff-field-tool-b.md`

The scoped check exited 0 and printed `check: PASS`. The scoreboard reported 29 open engine-debt
issues against 20 on its previous row.

## Round 2

| Item | Change | Check | Broken variant |
|---|---|---|---|
| 1. Frame-to-present join | Index successful presents by increasing sequence and covering commit per OS window. Prefer the RUM action's keyed present when available. Read the absolute shown time from the chosen present. | Hand-packed captures exercise tied shown times, a clipped frame duration, failed draws, out-of-order capture, and a keyed action that identifies a later present than the coverage lookup. | The old timestamp lookup fails the tie, clip and keyed-action checks. |
| 2. GPU timing | Report flag 32 as lost, exclude it from GPU and presentation timing averages, and keep flag 16's measured zero. | Three actions carry lost, zero and 12 ms GPU timing. Rows report loss, and measured values average to 6 ms. | The old calculation yields a 4 ms mean and omits the loss marker. |
| 3. Long tasks | Include OS window alongside frame in timeline JSON and text. | Frame 10 appears in two OS windows with distinct identities. | The old rows and text lose both window IDs. |
| 4. Interaction trace | Filter physical frames by distinct `(window, frame)` keys before exporting slices. | The `flame --interaction key --format trace` fixture exercises two keyed inputs on one frame. | The old flattening emits the same slice twice. |
| 5. Resend key | Document and encode the frames-log key with blob and names digests under D322. | Two batches and two name spills share a window index. Replaying each log keeps four distinct captures. | The old ADR text fails the document check. A window-only key collapses the four captures. |
| 6. Referee and layout | Check estimated shown-by for presents and actions, and compare queue, render and GPU timing against scenario values. Hand-pack present fields at literal offsets. Missing Rust layout sources fail conformance. | Fixture checks cover both JSON shapes. A focused missing-source check exercises the failure. | Masking flag 8 and zeroing phase timings fail their CLI referee checks. The old conformance skips the missing-source check. |
| 7. Incident errors | Consume one error per incident using the exact identity and sender's millisecond date when anchored. Retain unmatched errors as RUM-only rows. | Repeated identities include two logs in the same millisecond, another at a later time, and an error from a different window. | The old grouping attaches every same-identity error to the first incident. |

`make-fixtures`, `selftest-obs` (135/135), `selftest`, `field_dd.py --self-test`, and the scoped
`git diff --check` ran offline. The broken variants ran in memory using the Round 1 implementations or
targeted mutations. The scoped `tools/check.sh` ran with `SHADCN_RS_AGENT=FIELD-TOOL-B` and exited 0.
The scoreboard again reported 29 open engine-debt issues against 20 on the previous row.
