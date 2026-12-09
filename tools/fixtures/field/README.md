# Field fixtures (ADR-0051)

Payloads in the formats of [ADR-0051](../../../docs/adr/0051-field-data-explains-every-frame.md) §4–§7, read by
`tools/field.py` (FIELD-TOOL). `make.py` synthesizes them with the writers in `tools/field_profile.py`;
`python3 tools/field.py make-fixtures` rewrites them and `python3 tools/field.py selftest-obs` checks that they are
current and runs every investigator command on them offline.

The binary layouts follow `gui::profile` (FIELD-TYPES: `crates/gui/src/profile.rs`, `profile/record.rs`,
`profile/fold.rs`, `profile/site.rs`, `profile/detect.rs`). `selftest-obs` reads that Rust source and fails if an
offset, a width, a size or an enum order differs from the decoder's. The JSON shapes (log attributes, how blobs
travel, the names delta, RUM context) are not fixed by any code yet: FIELD-SEND-A and FIELD-SEND-B should either
send them as below or change this file and the decoder with them.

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

- `session`: `mono0_epoch_ms` (session-monotonic 0 in epoch ms, the anchor of every `*_ns` time), `os`, `arch`,
  `cpus`, `displays: [{id, refresh_ns}]`, `telemetry_version`, `gui`.
- `window`: `window_index` (10 s windows aligned to session start), `t0_ns`, `dur_ns`, `frames`, `frames_dropped`,
  `profile_folded`, `names` (the delta, below), `pages` (below), `profile` (blob). `window_index` is a JSON
  integer with no width limit: a u16 would wrap after 7.6 days of session (FIELD-SEND-A must not narrow it). It is
  not `FrameRecord.window`, which is the OS window id.
- `frames`: `window_index`, `frames` (records in the blob), `blob`. A window may have several `frames` logs.
- `incident` with `incident.kind: "perf"`: `incident.detector`, `incident.signature` (16 hex), `page` (name),
  `frame`, `window`, `t0_ns` (of the frame that fired), `top` (up to 10 `{site, why, phase, op, count, unchanged,
  self_ns}` with names resolved), `jank`, `latency_ms`, and `blob`: a frames blob of the offending frames plus the
  2 before, at most 8. ADR-0040 incidents keep their own fields.

`pages` in a window log is keyed by page **name**, not id: `{frames, phases_us: {<ui field>|ui|render|gpu|shown|
input_to_shown: {p50, p95, max}}, jank: {<class>: n}, missed_vblanks, waste: {ops, unchanged, self_ns, waste_ns}}`.
`ui` is the sum of the UI times without `shape` (inside layout) and `forgiven`.

`names` delta: `{"sites": [[id, parent, name]], "names": [[id, text]], "pages": [[id, name]]}`. A site's path is
its parent chain up to the root. Site 0 is the root, site 1 `<other>` (the fold target) and `…` a fold site; name
0 and page 0xFFFF are `<other>`, page 0 is "no page". The tool merges the deltas of every log of a session before
decoding, so their order does not matter.

## RUM

New sender keys: `presents_dropped`, `gpu_times_lost`, `presents_sent`,
`presents_unsent`, `incidents_unsent`, `dropped.lost_presents`, and `dropped.rum` (RUM events discarded before
delivery) on window logs. A frames log
with presents includes their count in `presents`. A slow-scroll incident includes `present_seq` and `input_seq`
in place of a UI frame identity. RUM actions carry `context.window` and `context.present_seq`.

- `view`: one per page visit. `view.name` = page, `view.url` = `app://<service>/<page>`, `view.time_spent` in ns.
- `action`: `action.type` (`click`, `scroll`, or `custom` for keys); `action.target.name` = component path;
  `context: {frame, input_seq, mono_ns, shown_ns, latency_ms, components, input_kind}`. A scroll action is one per
  gesture. It adds `frames`, `missed` and `distance_px`; its `input_seq` is the gesture's first and its
  `latency_ms` the gesture's p95.
- `long_task`: a frame whose UI plus render time is at least 50 ms; `context.frame`.
- `error`: one per `perf` incident; `context: {frame, detector, signature}`.

RUM `session.id` equals the logs' `session_id`.

## Blobs

A blob is zlib (HTTP `deflate`, RFC 9110 §8.4.1.2, what `miniz_oxide` writes), then base64, in one JSON string.
The reader also takes raw deflate, gzip, and a list of strings joined in order, in case FIELD-SPIKE finds that
long attributes must be split.

**`profile` blob** (§6, `gui::profile::fold`): unsigned LEB128 varints `version, folded, stacks`, then per stack,
in key order, `page, why, phase, site, op, count, unchanged, self_ns, max_ns`. A folded stack has site `<other>`,
why Unknown and op Other. `folded` counts the stacks folded to fit the byte share plus the additions folded on
arrival (the profile holds at most 5,131 stacks between clears).

**`frames` blob** (§4): byte 0 = version, a varint record count, then per record the 384-byte `FrameRecord`
followed by its attribution block; then a varint count of `PresentRecord`s and the records. The framing around
the records is this tool's choice; the records and the block are `gui::profile::record`'s encodings.

`FrameRecord`, little-endian, 384 bytes (`record.rs`, `mod at`):

| offset | fields |
|---|---|
| 0 | `version` u8, `flags` u8 (1 = a value was clipped), `window` u16, `page` u16, `cause_bits` u16 |
| 8 | `frame` u64, `commit` u64, `t0_ns` u64, `first_input_seq` u32, `inputs` u32 |
| 40 | 10 × u32 ns: `input`, `timers_mail`, `effects`, `build`, `bindings`, `layout`, `shape`, `paint`, `commit`, `forgiven` |
| 80 | `shown_ns` u32 (from `t0`), `gpu_ns` u32, `render_ns` u32, `input_to_shown_us` u32, `missed_vblanks` u16, `jank` u8 |
| 104 | 38 × u32: writes, effects, setups, unmounts, remounts, bindings_ran, bindings_unchanged, layout_asks, layout_ran, layout_unchanged, placements, measures, visits_resolved, visits_walked, visits_placed, shaped, shaped_unchanged, glyphs, chunks, chunks_recorded, chunks_relaid, chunks_repainted, chunks_unchanged, chunks_moved, chunks_visited, encoded, uploaded_bytes, atlas_bytes, damage_px, damage_rects, layers, layers_kept, nodes, access_sent, allocations, allocated_bytes, duplicate_keys, late_writes |
| 256 | `detectors` u32 |
| 264 | 8 × (`name` u32, `writes` u16, pad u16) |
| 328 | pad to 384 |

Attribution block: header `version` u8, `flags` u8 (bit 0: some entry holds folded ops; bit 1: the folded count
was clipped), `entries` u16 (more than 256 is an error), `folded_ops` u32 (exactly the sum of the counts of the
entries flagged folded, clipped at u32::MAX); then at most 256 entries of 28 bytes: `site` u32, `why` u32, `phase` u8, `op` u8, `flags` u16 (1 resident, 2 entering, 4
saturated, 8 folded), `count` u32, `unchanged` u32, `self_ns` u32, `max_ns` u32.

`PresentRecord`, 64 bytes: `version` u8, `flags` u8 (1 without UI, 2 renewed, 4 saturated), `inputs` u16,
`gpu_ns` u32, `commit` u64, `vblank_ns` u64, `target_ns` u64, `drawing_ns` u64, `submitted_ns` u64, `shown_ns`
u64, `first_input_seq` u32, pad.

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

1. §4.2 says an attribution entry is 24 bytes, but its fields add up to 28. `gui::profile` keeps all 28, plus an
   8-byte block header (version, flags, entries, folded ops) that §4.2 does not mention. Worst case 7.2 KB a frame.
2. §4.1 gives the groups, not the field order. The built order puts `page` and `cause_bits` before `frame`, puts
   `input_to_shown_us` before `missed_vblanks` and `jank`, has 38 counts, and stores `detectors` as its own u32
   at 256. There is no baseline flag: the tool treats a sent record with no detector bit and no missed vblank as
   the 1 Hz baseline.
3. §3.2 lists no `Unknown` kind; the built `Cause` has kind 0 = Unknown ("no mark recorded"), which shifts every
   other kind code by one. `Op` gains `Other` (the fold op). Input kinds and engine reasons are named only in code.
4. §4.3 lists no window in `PresentRecord`, and §7 sends present records in no log. Here they travel at the end
   of the `frames` blob and join by `commit`.
5. §6 does not frame the profile blob; `gui::profile::fold` leads with `version, folded, stacks`. Pages have
   their own id table in the names delta.
6. §5 and §7 say "deflated". Read as zlib (HTTP `deflate`), base64 in a string attribute; a list of chunks is
   accepted until FIELD-SPIKE settles long attributes.
7. Window summaries key pages by name and give spreads in µs; the profile blob keeps page ids.
8. RUM `input_kind` is carried in `context`, so key presses (action type `custom`) can be told from other custom
   actions. A scroll gesture's action carries its first input sequence and its frame and missed counts.
9. Rank, flame and diff collapse an Input why to its kind (`Input(pointer)`); `timeline` keeps the sequence.
10. §11's flame check ("the defect's site box holds ≥ 50% of its phase's self time") is read in the flame tree
    why → phase → site → op: the share of the site within its why's phase node. For an op that is counted but not
    timed (Remount), the share is of ops, since its self time is 0.
