# Field fixtures (ADR-0051)

Payloads in the formats of [ADR-0051](../../../docs/adr/0051-field-data-explains-every-frame.md) §4–§7, read by
`tools/field.py` (FIELD-TOOL). `make.py` synthesizes them with the writers in `tools/field_profile.py`;
`python3 tools/field.py make-fixtures` rewrites them and `python3 tools/field.py selftest-obs` checks that they are
current and runs every investigator command on them offline.

The binary layouts follow `gui::profile` (FIELD-TYPES: `crates/gui/src/profile.rs`, `profile/record.rs`,
`profile/fold.rs`, `profile/site.rs`, `profile/detect.rs`). `selftest-obs` reads that Rust source and fails if an
offset, a width, a size or an enum order differs from the decoder's. The JSON shapes follow
[gui-telemetry](../../../crates/gui-telemetry/README.md).

| file | shape | session |
|---|---|---|
| `a-logs.json` | logs intake body: a JSON array of logs, dotted keys flat, as gui-telemetry posts them | a: diskcleaner 0.3.0, macOS |
| `a-rum.jsonl` | RUM intake body: one event per line | a |
| `b-logs-api.jsonl` | Datadog log search items, one per line, as `tools/field_dd.py` caches them: `{id, type: "log", attributes: {service, status, message, timestamp, tags, attributes: {…nested…}}}`; Datadog nests dotted keys (`incident.kind` → `incident: {kind}`) | b: diskcleaner 0.3.1, Windows |
| `b-rum-api.jsonl` | RUM search items: `{id, type: "rum", attributes: {service, timestamp, tags, attributes: event}}` | b |
| `seed.json` | where each defect was planted, written from the scenario, not from the payloads: the referee of `selftest-obs` | — |

The loader accepts any of these shapes in any `.json`, `.jsonl` or `.ndjson` file under the data path. It skips
the `out/` and `selftest/` directories, which hold the tool's own exports.

## Seeded defects

Both sessions: 60 s at 60 Hz. HomePage for 12 s, then a click to AppDataPage. A scan ticks `scan.progress` every
100 ms until 50 s. A wheel gesture scrolls the file list at 30–32 s, a row is clicked at 45 s and five keys are
pressed at 47 s.

The sparse input case puts keys 1 and 3 in one UI frame and wheel input 2 in a compositor-only present
of the same commit. At 58 s, a slow compositor gesture produces one scroll action with p95 latency.
Session a marks the present that carried the end with flag 64 and repeats that present in its incident capture.
Session b reports a standalone gesture incident without a present identity. Each incident has a matching RUM
error. The two page visits each have an initial and final view snapshot with the same view ID.

| defect | site | why | phase | op | detector | in |
|---|---|---|---|---|---|---|
| per-row reshape on scroll | `App>Sidebar>AppDataPage>FileList>Row>Cell>Text` | `Scroll(App>Sidebar>AppDataPage>FileList)` | Layout | Shape | scroll-row-work | a |
| wasted relayout on a progress tick | `App>Sidebar>AppDataPage>FileList>Row` | `Signal(scan.progress)` | Layout | LayoutRun | waste | a, b |
| remount on a key change | `App>Sidebar>AppDataPage>Details>Panel` | `Signal(details.key)` | Build | Remount | remount | a, b |
| redraw in a steady frame | `App>Sidebar>Nav>Item` | `Engine(evicted)` | Paint | Record | steady-redraw | a, b |

Session b is session a with the per-row reshape fixed. So `diff diskcleaner@0.3.0 diskcleaner@0.3.1` shows it as
the top mover, and `explain` of b must not report it.

## Log kinds

Every log carries gui-telemetry's decoration: `ddsource`, `service`, `version`, `commit`, `session_id`, `ddtags`,
`date` (epoch ms), `message`, `status`, `kind`.

- `session`: `mono0_epoch_ms` (session-monotonic 0 in epoch ms, the anchor of every `*_ns` time until the first
  system sleep: the session's clock stops while the system sleeps, so the sender re-anchors RUM dates after one and
  readers map RUM events by `context.mono_ns`), `os`, `arch`,
  `cpus`, `displays` (the sender currently sends an empty list; fixtures set `id` and `refresh_ns`),
  `telemetry_version`, `gui`, `telemetry` (crate version) and `build` (`debug` or `release`).
- `window`: `rules_version` (below), `window_index` (10 s windows aligned to session start), `t0_ns`, `dur_ns`, `frames`, `frames_dropped`,
  `profile_folded`, `names` (the delta, below), `pages` (below), `profile` (blob). `window_index` is a JSON
  integer with no width limit: a u16 would wrap after 7.6 days of session (FIELD-SEND-A must not narrow it). It is
  not `FrameRecord.window`, which names the OS window by the session's dense number for it: 1 for the first window
  the session records, and so on, kept while that window lives; 0 is no window; past 65,534 windows every later one
  is 65,535 with the record's clipped flag set (issue 927).
  `frames_sent` and `frames_unsent` count frames kept and left out of the window's share. `presents_sent`
  and `presents_unsent` count whole presents kept and left out. `presents_repeated` counts those that only drew a
  shown commit again and were left out for that (D574). `presents_dropped` counts the feed's lost
  presents, `gpu_times_lost` counts lost timings and `incidents_unsent` counts perf incidents left out.
  Process usage travels in `resident_bytes` and `cpu_us`.
- `frames`: `window_index`, `frames` (records in the blob), optional `presents` count, and `blob`. A window
  may have several `frames` logs. Names that exceed the window log's share continue in `frames` logs with
  zero frames and an empty v3 blob. Window and spill logs can carry `names_cut`, a count of names shortened
  to at most 256 bytes including the final ellipsis.
- `incident` with `incident.kind: "perf"`: `incident.detector`, `rules_version`, `incident.signature` (16 hex), `page` (name),
  `frame`, `window`, `t0_ns` (of the frame that fired), `top` (up to 10 `{site, why, phase, op, count, unchanged,
  self_ns}` with names resolved), `jank`, `latency_ms`, and `blob`: a frames blob of the offending frames plus the
  2 before, at most 8. A gesture incident has `window`, its first `input_seq`, `latency_ms` (p95), and
  `present_seq` if a present carried its end. ADR-0040 incidents keep their own fields.
- `event`: app fields under `app.<key>`.

`rules_version` is gui-telemetry's `incidents::RULES_VERSION` (4 in the fixtures): the version of the rules that
judged the frames (the `detectors` bits of `gui::profile::detect`, the jank classes, long tasks and the perf
incident rules). It is bumped whenever one of them changes, so a series never mixes two definitions. A log without
it was judged before rules were versioned; the tool reads it as 0, `sessions` lists each session's versions, and
says so when the sessions it shows differ. `selftest-obs` checks the fixtures' version against the Rust constant.

A trimmed log carries `cut`, the bytes removed to fit the 1,000,000-byte hard stop. An oversize frames log
is dropped whole. Window logs carry the sender's loss counters.

| Counter | What it counts |
|---|---|
| `dropped.spool` | logs lost to a full spool or partial write |
| `dropped.cut` | logs lost at the hard stop |
| `dropped.messages` | inputs or app events lost at a full queue |
| `dropped.volume`, `dropped.volume_frames` | logs refused by the daily cap across all kinds, and the frames they accounted for |
| `dropped.rejected` | logs refused by intake |
| `dropped.lost_frames`, `dropped.lost_presents` | frames and presents accounted for by logs lost to spool eviction, cutting or refusal |
| `dropped.unreadable` | records that did not decode |
| `dropped.rum` | RUM events discarded before delivery |

`pages` in a window log is keyed by page **name**, not id: `{frames, phases_us: {<ui field>|ui|render|gpu|shown|
input_to_shown: {p50, p95, max}}, jank: {<class>: n}, missed_vblanks, waste: {ops, unchanged, self_ns, waste_ns}}`.
`ui` is the sum of the outer phases: `input`, `timers_mail`, `build`, `layout`, `paint` and `commit`
(`gui::profile::ui_work_ns`, D389). `effects`, `bindings` and `shape` run inside them, and `forgiven` is not work.
The generator charges each simulated op's self time once to the outer phase that ran it (an effect to `build`) and
again to its nested metric; `selftest-obs` checks every frame's phases hold at least their ops' self time. A Chrome
trace (`flame --format trace`) lays out only the outer phases and the forgiven wait in sequence and draws the
nested ops inside their phase.
Logs with `rules_version` below 3 counted `effects` and `bindings` twice in `ui` and in long tasks. Below 4, a perf
signature hashed the top site's printed path, so bodies of one short name signed together (issue 118).

`names` delta: `{"sites": [[id, parent, name, kind, code, at]], "names": [[id, text]], "pages": [[id, name]]}`. A
site's path is its parent chain up to the root. Site 0 is the root, site 1 `<other>` (the fold target) and `…` a fold
site; name 0 and page 0xFFFF are `<other>`, page 0 is "no page". The tool merges the deltas of every log of a session
before decoding, so their order does not matter.

The collector escapes literal `%`, `>` and `@` in page labels as `%25`, `%3E` and `%40`. A literal
dash is `%2D` when it is the entire label. A site page joins its labels with `>` and appends `@` and the
16-hex hash of its path of site codes. An oversized path drops ancestors first. When the qualified leaf
alone exceeds the 256-byte name budget, the page row carries `[id, bounded_identity, label]`. The label
field has the usual 256-byte UTF-8 limit. Window summaries, RUM and samples all use the same identity.
`--page Watcher` selects all pages with that label and lists their identities on stderr when ambiguous.
The exact selector printed in a report, such as `=App>Watcher@0123456789abcdef`, selects one identity.

A sites row (wire v4, D395, `gui::profile::SiteName`):
- `name` is for display only: a body's label, else its type's last path segment without generic arguments
  (`card`), else an engine name (`app`, `each`, `gui::Scrollbar`, `…`). Two sites may print one name, and a label
  may hold `>`, `@` or NUL, so a path is never keyed or split by its text.
- `code` (16 hex digits) tells sites apart within a build and is the same in every session of it: FNV-1a over the
  body's `TypeId`, its label and the constructor's call site (the file scrubbed as below, line and column). No
  mount order takes part (class 47). A body chosen at run time (a table of fn pointers at one call site) is one
  code until each is labelled. An engine site's code is its kind. Every aggregation keys a path on its codes
  (`Names.path` gives Keyed segments).
- `kind` (16 hex digits): FNV-1a over the full type name, the label and the scrubbed file, with no line, so it
  survives a line shift. A perf incident's signature hashes the top site's path of kinds. Bodies that share a kind
  and differ in code are listed by `explain` as "bodies grouped in signatures" (label them to sign them apart).
- `at`: the constructor's call site, `file:line:col`, the file without a machine prefix (a registry path from
  `<crate>-<version>/` on); null for an engine site.

A v3 row, `[id, parent, name]`, has neither: the tool keys it by its name.

## RUM

- Every event carries its session time in `context.mono_ns` (a view: when the visit began). `date` is the wall
  time of that moment, re-anchored after a system sleep, so readers join and order on `context.mono_ns` and map a
  date through `mono0_epoch_ms` only for events without it.
- `view`: one `view.id` per page visit, with `_dd.document_version` for snapshot revisions.
  `view.name` = page, `view.url` = `app://<service>/<page>`, `view.time_spent` in ns.
- `action`: `action.type` (`click`, `scroll`, or `custom` for keys); `action.target.name` = component path;
  `context: {window, frame, input_seq, present_seq, mono_ns, shown_ns, latency_ms, components, input_kind, …}`.
  A scroll action is one per
  gesture. It adds `frames`, `missed` and `distance_px`; its `input_seq` is the gesture's first and its
  `latency_ms` the gesture's p95. Its present identity refers to the first input's present.
- `long_task`: a frame whose UI plus render time is at least 50 ms, with `context.window`, `context.frame` and
  `context.mono_ns` (its `t0_ns`).
- `error`: one per `perf` incident with context `{window, frame, detector, signature, mono_ns}` and optional
  `present_seq` and `input_seq`. A gesture's frame is null and its present, if supplied, carried the end.

RUM `session.id` equals the logs' `session_id`. Under pressure the sender drops the oldest view snapshot
before dropping actions, errors or long tasks.

## Blobs

A frames, profile or incident blob is zlib level 6 (HTTP `deflate`, RFC 9110 §8.4.1.2), then base85
in the RFC 1924 alphabet (Python `base64.b85encode(data, pad=False)`), in one JSON string.
The session's `telemetry_version` is 4 (3 sent sites rows as `[id, parent, name]`).

**`profile` blob** (§6, `gui::profile::fold`): unsigned LEB128 varints `version, folded, stacks`, then per stack,
in key order, `page, why, phase, site, op, count, unchanged, self_ns, max_ns`. A folded stack has site `<other>`,
why Unknown and op Other. `folded` counts the stacks folded to fit the byte share plus the additions folded on
arrival (the profile holds at most 5,131 stacks between clears).

### Frames blob v3

The decompressed bytes start with version byte 3 and a ULEB128 frame count `n`. The frame and attribution
header columns come first, followed by attribution entries and the present section. Columns are written
in field order, with all values in a column written before the next column. Every delta chain starts
at zero within this blob.

For a field of width `w` bits, subtraction and addition wrap modulo `2**w`. Interpret the wrapped
difference as a signed two's-complement integer `d` and write `2*d` if nonnegative or `-2*d-1` otherwise,
as unsigned LEB128. The reader inverts zigzag, then adds with the same wrapping.

The 109 `FrameRecord` columns below and the four block header columns that follow each contain `n`
values. The base is the value in the previous frame. For `frame`, subtract 1 from the wrapped delta before
zigzag. For `t0_ns`, subtract the previous wrapped delta from the current delta before zigzag. The first
frame has previous value and previous delta zero.

`FrameRecord` columns in offset order (rebuilt as 384 little-endian bytes, `record.rs`):

| offset | fields |
|---|---|
| 0 | `version` u8, `flags` u8 (1 = a value was clipped), `window` u16, `page` u16, `cause_bits` u16 |
| 8 | `frame` u64, `commit` u64, `t0_ns` u64, `first_input_seq` u32, `inputs` u32 |
| 40 | 10 × u32 ns: `input`, `timers_mail`, `effects`, `build`, `bindings`, `layout`, `shape`, `paint`, `commit`, `forgiven` |
| 80 | `shown_ns` u32 (from `t0`), `gpu_ns` u32, `render_ns` u32, `input_to_shown_us` u32, `missed_vblanks` u16, `jank` u8 |
| 99 | 5 × u8 reserved |
| 104 | 38 × u32: writes, effects, setups, unmounts, remounts, bindings_ran, bindings_unchanged, layout_asks, layout_ran, layout_unchanged, placements, measures, visits_resolved, visits_walked, visits_placed, shaped, shaped_unchanged, glyphs, chunks, chunks_recorded, chunks_relaid, chunks_repainted, chunks_unchanged, chunks_moved, chunks_visited, encoded, uploaded_bytes, atlas_bytes, damage_px, damage_rects, layers, layers_kept, nodes, access_sent, allocations, allocated_bytes, duplicate_keys, late_writes |
| 256 | `detectors` u32, reserved u32 |
| 264 | 8 × (`name` u32, `writes` u16, pad u16) |
| 328 | 14 × u32 pad |

Block header columns, in order (8 little-endian bytes at offset 384): `version` u8, `flags` u8
(bit 0: some entry holds folded ops, bit 1: the folded count was clipped), `entries` u16 (at most 256),
`folded_ops` u32 (sum of the counts of the folded entries, clipped at u32::MAX).

Attribution entries are traversed in frame order, then in entry order within the frame. First write one
flag byte per entry. A 1 means its key matches the entry at the same index of the immediately preceding
frame. Otherwise write 0. Then write the key of each 0 entry as five ULEB128 values in order:
`site` u32, `why` u32, `phase` u8, `op` u8, `flags` u16 (1 resident, 2 entering, 4 saturated, 8 folded).
Finally write four u32 delta columns in order: `count`, `unchanged`, `self_ns`, `max_ns`. The base is the
corresponding field of the matched entry if the flag was 1, or zero if the flag was 0. A missing slot
in the preceding frame cannot be matched. A rebuilt entry has 28 little-endian bytes.

The present section starts with the little-endian u16 OS window (its `FrameRecord.window` number) and a ULEB128
present count `m`. It has
12 columns of `m` deltas based on the previous present. For `target_ns`, `drawing_ns`, `submitted_ns`
and `shown_ns`, subtract the same present's `vblank_ns` before delta coding, even when `shown_ns` is zero.
Add it back after decoding.

| PresentRecord offset | Fields in column order |
|---|---|
| 0 | `version` u8 (2), `flags` u8, `inputs` u16 (clipped summary), `gpu_ns` u32 |
| 8 | `commit`, `vblank_ns`, `target_ns`, `drawing_ns`, `submitted_ns`, `shown_ns` (u64 each) |
| 56 | `present_seq` u32, `input_to_shown_us` u32 |

Present flags are 1 without UI, 2 renewed, 4 saturated, 8 estimated shown-by, 16 GPU timed,
32 GPU timing lost and 64 gesture input-latency.

Write one ULEB128 member count per present, then the `input_seq` u32 delta column, then the
`arrival_ns` u64 delta column. Members are flattened in present order, then member order within
each present. In each column the first base is zero and each subsequent base is the preceding
member's value, including across adjacent presents. The exact join key is
`(session, OS window, input_seq)`. The member's latency is its present's `shown_ns` minus its own `arrival_ns`.

Reject truncated blobs, counts that require more bytes than remain, ULEB128 values wider than
their field (including varints over 10 bytes), impossible same-key references, flags other than
0 and 1 in the same-key stream, and trailing bytes. Apply the record version, enum code and
present membership checks to the rebuilt data.

## Enumerations (wire code = index)

- `Why` u32: kind in bits 28–31, id in bits 0–27. Kinds: Unknown, Signal, Input, Scroll, Resize, Animation,
  Mail, Timer, Mount, Theme, Engine. The id is a name id (Signal), a site id (Scroll, Animation, Mail, Timer,
  Mount), the window (Resize), nothing (Theme, Unknown) or an engine reason (1 evicted, 2 device-lost, 3 fonts,
  4 other). An Input id is the input kind in bits 24–27 and the sequence's low 24 bits. Input kinds: pointer,
  key, text, wheel, drag, hover, touch, other.
- `cause_bits` u16: bit `1 << kind code` for each root cause of the frame. Rows mounting because of a scroll set
  only Scroll; the first frame sets Mount. The steady-redraw detector fires on `cause_bits == 0`; `explain` also
  counts a frame with only Unknown or Engine bits as steady.
- `Op` u8: Setup, Body, Unmount, Remount, Binding, Effect, Handler, MailAnswer, TimerRun, LayoutAsk, LayoutRun,
  Measure, Place, Shape, Record, PropertyMove, Encode, Upload, AccessSend, Other.
- `Phase` u8: Input, Effects, Build, Layout, Paint, Commit, Compose, Encode, Upload, Gpu, Present.
- `jank` u8: none, ui-cpu, render-cpu, gpu, compositor, stuffing.
- `detectors` bits: steady-redraw 1, scroll-row-work 2, remount 4, over-budget 8, input-latency 16, waste 32.

## Where ADR-0051 is ambiguous or differs from what is built

1. §3.2 describes causes by name. The wire enum starts at 0 with Unknown. Op code 19 is Other, used for folds.
2. The profile header in §7 specifies the wire framing for §6. Window summaries use page names and µs.
   Profile stacks use page IDs.
3. Rank, flame and diff collapse an Input why to its kind (`Input(pointer)`). Timeline keeps the sequence.
4. §11's flame check ("the defect's site box holds ≥ 50% of its phase's self time") is read in the flame tree
    why → phase → site → op: the share of the site within its why's phase node. For an op that is counted but not
    timed (Remount), the share is of ops, since its self time is 0.
