# ADR-0051: Field data explains every frame

**Status.** Proposed 2026-12-09 by the architect (FIELD-OBS design step, scope D291, narrowed by D298). Built in
part: FIELD-TYPES is in `crates/gui/src/profile*.rs` and FIELD-TOOL's fixtures are in `tools/fixtures/field/`.

**Decisions behind it.**

- D292: architecture.
- D293: timing.
- D295: dependency. Its chunk half is moot (§7).
- D299: the revision after the owner's scope cut D298, which superseded D294. Telemetry tracks, logs and measures;
  field data is not replayed.
- D300: the budget (performance-dx-lead). It corrects D296.
- D304: this amendment, which aligns the ADR with what was built.

**Source of truth.** For layouts, codes and JSON shapes, the code and the fixtures README win over this text: the
code in `crates/gui/src/profile.rs`, `profile/record.rs`, `profile/fold.rs`, `profile/site.rs`, `profile/tally.rs`
and `profile/detect.rs`, and the JSON shapes in
[`tools/fixtures/field/README.md`](../../tools/fixtures/field/README.md). `python3 tools/field.py selftest-obs`
fails when the Rust layouts and the decoder disagree. FIELD-SEND-A and FIELD-SEND-B send the JSON shapes that
README gives, or change it and the decoder with them.

**Relations.** Amends ADR-0023 (the frame report gains a fixed record and an attribution block) and ADR-0015 (the
render thread keeps a present record in every build). ADR-0040's recorder and replay are untouched. Research:
[research-2026-12-09-field-obs](../research-2026-12-09-field-obs.md). Intake measurements:
[field-spike](../m10/field-spike.md).

## 1. Context

D291 asks that, from field data alone, an agent can investigate a performance or correctness problem in a real app
and decide whether the engine's work was needed. It asks for this at profiler depth: a flame graph with real time per
component and per phase. D298 limits how: track, log and measure.

Today `gui-telemetry` sends 14 counters per 5–8 s window, summed or summarised. Everything else in `FrameReport` is
dropped. It also has accuracy bugs, each listed with its code path in the research note:

- vsync is always 0;
- the over-budget counts ignore the GPU;
- there is no input latency;
- RUM has no scroll actions;
- the last window is lost;
- there is one RUM view per run.

**The case that could not be resolved.** diskcleaner 0.3.0's App Data page ran 290–390 frames per 6.5 s with 0
setups and about 420 nodes. Each frame had about 250 layout misses, about 50 shaped texts and about 290 chunks
recorded, and uploaded about 90 KB. GPU time at p95 was 7–11 ms. The data cannot say whether this is scrolling,
the scan's progress animation, or waste.

**What peers miss.** Peers record cost, but only behind thresholds or at a cost that keeps the detail out of
release builds. None records causation (which write made the work necessary) or outcome (did it change anything).
We own every invalidation, and every op already compares its result to stop propagation, so we record both.

## 2. Invariants and owners

1. **Every op is charged to where it ran and why it ran.**
   - An op is one unit of engine work: a setup, body, binding, effect, handler, layout run, text shape, chunk
     record, encode or upload.
   - It is counted under its site (component path), its phase and its cause (the invalidation that made it
     necessary).
   - It is also counted `unchanged` when its result equals the previous one.
   - Counts are exact and deterministic. Self time comes from spans.
   - Owner: `gui::profile`. Each counting site in reactive, component, layout, text, paint and the compositor
     charges its own ops.
2. **Telemetry costs the UI thread nothing it does not account for.** On every frame it adds no allocation and no
   lock, except the first intern of a new site or name at mount. It adds no wakeup while idle. The full budget is
   in §9 (D300). Owner: `gui::profile`. Checked by `FIELD-OBS-MEASURE`.
3. **Every timing is joined to its frame by key, never by position.**
   - GPU and present times join by commit sequence.
   - Latency joins by input sequence.
   - RUM joins by `(session, frame, input_seq)`.
   - Detectors that need several frames find them by frame number and time (class 24).
4. **Gui never sends.** It produces records, attribution and detector bits. Only gui-telemetry sends, and only what
   §7 lists.
5. **Names are static.** Every name that leaves the process is a `&'static str`. The type admits no runtime
   string, so no user content leaves. D281's limits hold, and no new payload carries typed text (D298). The names
   are:
   - component types;
   - signal labels, or else `#[track_caller]` source locations;
   - page names;
   - detector names.

## 3. Vocabulary and what the engine adds

### 3.1 Site: a component path, interned once

A site is the chain of component names from the root, for example `App>AppDataPage>FileTable>Row>Cell>Text`.

- It is interned as a trie: `site = intern(parent, name)`, a `u32`.
- An instance takes its site at mount. Each layout or frame node stores its maker's site: +4 B per node, written
  once.
- Engine-made nodes get engine sites under their owner, for example `gui::Scrollbar`.
- Fixed ids: site 0 is the root, site 1 is `<other>`, the fold target.
- The interner holds 16,384 sites per session. Past that, new paths fold into a `…` site under their parent.
- Signal names and pages have interners of their own. Name 0 is `<other>`. Page 0 is "no page" and page 0xFFFF is
  `<other>`.
- An id is never reused within a session (class 3). Every fold is counted (class 13).

As built (FIELD-QUALIFIED-NAMES r3, issue 118, D395 over D392's key and hashes, D393): a site is the static code
identity of a component call, never text and never a run-time value.
- **Key.** `site::Key::Body` is `TypeId::of::<F>()` of the body, the `&'static Location` of the constructor call
  and the label. `once::component` is `#[track_caller]` in every build and asks nothing more of its body. Controls,
  engine sites and the app's root are `Key::Engine(name)` (`app`, `each`, `gui::Scrollbar`, `…`); the engine marks
  an app's root as `app` on the element its own `once::component` call made.
- **Code.** `code()` is FNV-1a over the `TypeId` (fed through its `Hash` into the fixed FNV hasher), the label and
  the call site (the file scrubbed as incident locations are, line, column). It is the same in every session of one
  build, whatever was mounted before (class 47: r2 hashed a first-mount order and two sessions disagreed). It keys
  every aggregation.
- **Interner.** `Sites` indexes `(parent, Key)` and `(parent, code)` and builds no text. A site is its code under
  its parent. In order: an unknown or absorbing parent folds; a known raw key is its site with no allocation, past
  the cap too (the fast path); else the code is computed with no allocation (`field::scrubbed_segments`, the one
  scrub `signature_path` uses too): a known `(parent, code)` is that site, and below the cap the raw key becomes its
  alias (two raw spellings of one file are one site); past the cap a new code folds; else a new site.
- **Name.** A site carries a `gui::profile::SiteName` (`Copy`, opaque). `name()` is for display only: the label,
  else the type's last path segment without generic arguments, else the engine name. `kind()` is FNV-1a over the
  verbatim type name, the label and the scrubbed file, with no line: it survives a line shift and is what
  signatures take. `at()` is `file:line:col`. Formatting runs on the gui-telemetry worker; the UI thread compares
  keys and hashes a code once per new raw key.
- **What comes apart.** Two types of one short name, two traits' method of one name on one type, an impl per type
  argument (`W<u8>`, `W<u16>`), each instantiation of a generic component, two sibling closures of one function, two
  bodies of one macro expansion, two labels on one body. One body under one parent is one site however often it
  mounts.
- **Stated limit.** A body chosen at run time is one site per (type, call site, label), as the rows of a list are:
  fn pointers or `Box<fn() -> E>` taken from a table at one call site, a closure that calls a captured fn pointer
  or `&dyn Fn`, and identical fns that a release build folds. `.named()` on each is the remedy (a label is part of
  the key); `once::component`'s doc says so. There is no debug warning.
- **Signatures.** The field recorder keeps each owner's kind (hashed by the same `site::kind_of` the first time a
  context reads it) and a panic or hang signature folds the owners' kinds beside the names its line shows. A gui-
  telemetry perf signature hashes the top site's path of kinds (`RULES_VERSION` 4). So a line shift keeps a
  signature, and two sibling closures with no label sign together until labelled; the investigator lists such
  kinds as "bodies grouped in signatures".
- **Wire** (`telemetry_version` 4): a sites row is `[id, parent, name, kind, code, at]` (§4.4).

Rejected in r1's review: a canonical type-name text (`label@a::card`) as the key. Text merges what `type_name`
prints alike (a dropped trait, dropped generic arguments, a `'>'` const char, a fn pointer type), a `>` in a label
merges paths in the tooling, and a built text outlives its session.

All rows of a list share one site. So 1,000 rows each reshaped once show as one box with count 1,000 and their summed
time: the per-row cost that Zed's 500 µs floor hides.

### 3.2 Cause: the invalidation that made an op necessary

The type is `Cause` with `CauseKind`. The old name, `Why`, belongs to the legacy render path, which `score.py` counts
as K8 legacy. "Why" stays the word in prose. A `Cause` is a `u32`: kind in bits 28–31, id in bits 0–27.

| code | kind | id | set when |
|---|---|---|---|
| 0 | `Unknown` | — | no mark was recorded for the op |
| 1 | `Signal` | name id: the label, else the creation `Location` | a write notifies a binding, effect or body |
| 2 | `Input` | input kind in bits 24–27, the sequence's low 24 bits | a handler runs for an input |
| 3 | `Scroll` | scroller site | a scroll offset moves content (ADR-0048) |
| 4 | `Resize` | window | size or scale changed |
| 5 | `Animation` | animating node's site | a transition or motion ticks |
| 6 | `Mail` | mailbox site | a job's answer is delivered |
| 7 | `Timer` | owner's site | a timer fires |
| 8 | `Mount` | mounting instance's site | the node is new this frame |
| 9 | `Theme` | — | a design or theme provider changed |
| 10 | `Engine` | `EngineReason`: 1 evicted, 2 device lost, 3 fonts, 4 other | engine-internal work |

Input kinds, in code order: pointer, key, text, wheel, drag, hover, touch, other.

**How a cause is recorded.**

- A node-phase marked dirty keeps the mark's cause, unless it already holds one this frame (first mark wins; +4 B per
  node-phase).
- Propagated work inherits the cause of the node it came from. So every op names the write at the root of its chain.
- `cause_bits` (u16) sets `1 << kind code` for each root cause of the frame. Rows mounting because of a scroll set
  only `Scroll`. The first frame sets `Mount`.

`Signal::new` and its siblings take `#[track_caller]`, which costs 8 B per signal. A label wins over the location.

### 3.3 Op, phase and outcome

`Op` (u8), in wire order: `Setup`, `Body`, `Unmount`, `Remount`, `Binding`, `Effect`, `Handler`, `MailAnswer`,
`TimerRun`, `LayoutAsk` (count only), `LayoutRun`, `Measure` (count only), `Place`, `Shape`, `Record`,
`PropertyMove` (count only), `Encode`, `Upload`, `AccessSend`, `Other`. `Other` exists only as the op of a fold;
no counting site charges it.

`Phase` (u8), in wire order: `Input`, `Effects`, `Build`, `Layout`, `Paint`, `Commit`, `Compose`, `Encode`,
`Upload`, `Gpu`, `Present`.

**Outcome.** An op is `unchanged` (waste: work that changed nothing on screen) when:

| op | unchanged when |
|---|---|
| `LayoutRun` | its answer equals the cached answer |
| `Shape` | its shaping key equals the node's previous key |
| `Record` | the display list signature equals the old one (`Drawn::signed`) |
| `Binding` | the value written equals the previous one |
| `Remount` | an instance with the same site and key path was unmounted this frame or the last |

### 3.4 Spans and the per-frame tally

The tally is a fixed table of 1,024 entries keyed `(site, phase, op, cause)`. Each entry holds `count`,
`unchanged`, total and worst self time in native clock ticks, and its first-touch order. It is allocated once and reset each frame through the
entries it touched.

**When the tally fills**, a new key is folded, never lost. It folds first into `(<other>, phase, op, cause kind)`.
Once those slots are spent, it folds into `(<other>, phase, op)` with an Unknown cause; one slot per `(phase, op)` is
reserved for that. So every op charged is counted exactly once, and the frame's folded ops are counted.

**Timed ops** are `Setup`, `Body`, `Binding`, `Effect`, `Handler`, `MailAnswer`, `TimerRun`, `LayoutRun`, `Shape`,
`Record`, `Encode` and `Upload`. All other ops are counted, not timed.

**Spans.**

- A span is a drop guard on a 64-deep stack.
- Its self time is its time minus its timed children's (pprof flat versus cum).
- D308 shares a clock read between a sibling's close and the next sibling's open when they are adjacent.
- D317 reads `gui::clock::ticks()` for span and layout-worker timing. On macOS it reads Mach absolute time.
  Other platforms read the monotonic frame clock in nanoseconds. When writing the frame, each completed entry's
  sum and maximum are scaled to `self_ns` and `max_ns` with the process timebase, rounding down once per value.
  Frame phase timestamps stay on `Instant`.
- A panic unwinds it (class 1). Re-entry nests (class 2).
- There is no sampler (D293).

### 3.5 What `FrameReport` gains

- `record: FrameRecord`, and an attribution view over the frame's tally entries.
- Typed causes. `causes: Vec<String>` stays for `Display` and devtools only.
- `Timings::vsync` is removed. It was always 0, because the UI never waits on its target. Pacing lives in the
  present record.

### 3.6 Pages

- **Automatic (D315).** A `Tabs` (primitives) or `Sidebar` (shadcn) claims its window's automatic page with
  `gui::profile::auto_page() -> AutoPage`. It sets the label with `AutoPage::name(&'static str)` or
  `AutoPage::site(page_site())`, and the claim is released when the `AutoPage` is dropped.
  - The live claim closest to the root wins, and the earliest claim breaks ties. A cleared outer claim means no
    page; a nested claim never shows through.
  - Tabs: the label is the selected value when it is a `&'static str`, else the active panel's site.
  - Sidebar: the label is the active button's `named(..)`, else its site.
  - Trigger text is never used. It is translated display text and may hold user content.
- **Explicit.** `gui::profile::page(&'static str)` sets the window's explicit page. It wins over every claim until
  `page_clear()`.
- Pages are per window (issue 842). A steady frame reads one cell. A claim allocates only when it mounts, and a
  name is interned once.
- Records carry the page id. RUM opens one view per page visit.

### 3.7 Detectors

Detectors are pure rules in `gui::profile::detect`. FIELD-DETECT runs them at frame end over:

- the frame's record and its attribution entries;
- a fixed in-memory `History` of the last 8 records;
- for each detector, the work start times (`t0_ns`) of the last two earlier frames that met its condition.

"3 within 1 s" reads those times, so it reaches past the 8 records (133 ms at 60 Hz) with nothing allocated.

A detector that fires sets its bit in `FrameRecord::detectors`: steady-redraw 1, scroll-row-work 2, remount 4,
over-budget 8, input-latency 16, waste 32. The rules read the same counters as `score.py --measure` (class 26). Each
has a floor that keeps ordinary operation silent (class 20).

| detector | rule | principle |
|---|---|---|
| `steady-redraw` | `cause_bits == 0`, yet the frame ran layout, recorded or submitted | no redraw in a steady frame |
| `scroll-row-work` | every cause is `Scroll` (plus scrollbar animation), and an op ran on a resident node under the scroller (not the scroller, its scrollbar or a sticky entry), for 3 frames in a row | no per-row work in a long list |
| `remount` | `remounts > 0` (floor 1) | no remount that loses state |
| `over-budget` | a missed vblank classed UI CPU, render CPU or GPU (never compositor or stuffing), 3 times within 1 s, or one frame ≥ 50 ms | display rate |
| `input-latency` | input-to-shown above max(3 intervals, 50 ms) for click, key and text; a scroll gesture's p95 above 2 intervals + 8 ms | input-to-photon |
| `waste` | `unchanged ≥ 64` and ≥ 50% of the timed ops ran, 3 times within 1 s; or ≥ 256 KB uploaded with damage under 1% of the window | work in proportion to change |

As built (D318): the second pass is not on the UI thread.
- `wire::end_frame` runs steady-redraw, scroll-row-work, remount and waste before it publishes the block.
- Over-budget and input-latency need shown time, so they run only in the present join.
- The join lives in `gui::profile::Joiner`, one per OS window, with no allocation. Its methods are
  `join(&mut self, frame: &mut [u8], present: &[u8], members: &[PresentInput]) -> Option<u32>` and
  `unshown(&mut self, frame: &mut [u8]) -> u32`. `join` matches by commit (present.commit ≥ frame.commit). It
  writes shown, GPU, render, input-to-shown, missed vblanks and jank, then ORs in bits 8 and 16.
- The gui-telemetry worker calls the join. It merges drained blocks with drained presents. It holds an unjoined
  frame for at most 64 frames or 1 s, then calls `unshown`. It builds incidents and blobs only from finished
  records.
- The rules stay in gui, and only telemetry sends (invariant 4).
- D319 refines this. The present v2 layout does not change. `Feed::presents` hands each present a `Shows`:
  - `members`;
  - `interval_ns`, the vsync interval when the present was drawn (never target − vblank);
  - `gesture`, the scroll gesture whose end this present showed.
  - The ledger holds the last gesture present until the next successful draw or latch expiry. Window close flushes it. If failed draws fill the eight-slot ledger behind it, newer failed draws count toward `presents_dropped`.

  `PresentInput` gains a `kind`. Bit 16 on a frame counts only click, key and text members. The worker calls
  `Joiner::shown` on every present. It sets present flag 64 when the gesture's p95 is over its floor, and the
  present is identified by `present_seq`.
- D320 amends D319. The UI-handled input seqs travel in process only, in a 516 B trailer in the block's unused
  tail. Up to 128 seqs fit; past that the set is flagged truncated. `Feed::drain` hands them as `Handled`, and the
  wire record does not change. Bit 16 counts a member only by exact seq, never by range arithmetic. An input
  dropped by truncation is not judged. A gesture that ends with no present to carry it is drained from
  `Feed::gestures` and judged by `Joiner::gesture`. It is never sent as a synthetic present.
- D325 (issue 892, class 40). The draw owns the render-side counts: encoded, uploaded, atlas, damage and layers.
  They travel as `Shows::drawn`, and the join writes them into the frame only when `present.commit ==
  frame.commit`. Frame end leaves them 0. Steady-redraw reads only UI work, and waste's upload clause runs in the
  join pass.

## 4. Records

All records are little-endian. A `FrameRecord` and its attribution block each start with version byte 1 and
share one of 64 recycled, preallocated 8 KB blocks. When the pool is full, the frame's block is
dropped, and the drop is counted. The UI thread never blocks and never allocates. The exact layouts are in
`profile/record.rs` and in the tables of the fixtures README.

- Decided (D328, D329; FIELD-DELTA, `docs/research-2026-12-10-field-delta.md`): these layouts are unchanged in
  memory and in the pool. Only the frames blob that carries them changes (§7, frames blob v3). That blob sends each
  field of §4.1, the block header and every §4.2 entry value as a column of zigzag deltas against the previous frame
  in the same blob. The decoder rebuilds these exact bytes.

### 4.1 `FrameRecord`: 384 bytes

| offset | fields |
|---|---|
| 0 | `version` u8, `flags` u8 (1 = a value was clipped), `window` u16, `page` u16, `cause_bits` u16 |
| 8 | `frame` u64, `commit` u64, `t0_ns` u64, `first_input_seq` u32, `inputs` u32 |
| 40 | 10 × u32 ns: `input`, `timers_mail`, `effects`, `build`, `bindings`, `layout`, `shape`, `paint`, `commit`, `forgiven` |
| 80 | `shown_ns` (from `t0_ns`), `gpu_ns`, `render_ns` and `input_to_shown_us` (u32 each), `missed_vblanks` u16, `jank` u8, 5 reserved bytes |
| 104 | 38 × u32 counts, in `record::COUNTS` order |
| 256 | `detectors` u32, 4 reserved bytes |
| 264 | 8 × (`name` u32, `writes` u16, pad u16): the top signal writes |
| 328 | pad to 384 |

- `t0_ns` is session-monotonic. It is the work start: the later of the grant and the first invalidation.
- `shape` is inside `layout`. `forgiven` is the lock or queue wait that Android's rule forgives.
- `jank` codes: none, ui-cpu, render-cpu, gpu, compositor, stuffing.
- The 38 counts are writes, effects, setups, unmounts, remounts, `bindings_ran` and `_unchanged`, `layout_asks`,
  `_ran`, `_unchanged`, `placements`, `measures`, `visits_resolved`, `_walked`, `_placed`, `shaped` and
  `_unchanged`, `glyphs`, `chunks` and `_recorded`, `_relaid`, `_repainted`, `_unchanged`, `_moved`, `_visited`,
  `encoded`, `uploaded_bytes`, `atlas_bytes`, `damage_px`, `damage_rects`, `layers`, `layers_kept`, `nodes`,
  `access_sent`, `allocations`, `allocated_bytes`, `duplicate_keys` and `late_writes`.
- Frame priority does not travel in the flags. The sender can include frames beyond the 1 Hz baseline when
  space permits. `first_input_seq` and `inputs` are UI-work summaries.

### 4.2 Attribution block: one per frame, at most 7,176 bytes

**Header (8 B):** `version` u8, `flags` u8 (1 = folded, 2 = folded count clipped), `entries` u16, `folded_ops` u32.

**Entries (at most 256, 28 B each),** in first-touch (execution) order: `site` u32, `why` u32, `phase` u8, `op`
u8, `flags` u16, `count` u32, `unchanged` u32, `self_ns` u32, `max_ns` u32. Entry flags: 1 resident, 2 entering,
4 saturated, 8 folded.

`why` kind codes start at 0 with Unknown, Signal, Input, Scroll, Resize, Animation, Mail, Timer, Mount, Theme,
Engine. The last op code is Other (19). See the fixtures README for the full wire enums.

**Past 256 entries**, the entries with the least self time fold into `(<other>, cause kind, phase, op)`. Ties go
to the later-touched entry. If even those are too many, they fold into `(<other>, Unknown, phase, op)`. Every op
stays counted. Kept entries keep first-touch order, and folds follow them. `folded_ops` includes what the tally
folded.

### 4.3 `PresentRecord`: one per render-thread frame, 64 bytes

| offset | fields |
|---|---|
| 0 | `version` u8 = 2, `flags` u8, `inputs` u16 (clipped summary), `gpu_ns` u32 |
| 8 | `commit`, `vblank_ns`, `target_ns`, `drawing_ns`, `submitted_ns`, `shown_ns` (u64 each) |
| 56 | `present_seq` u32, `input_to_shown_us` u32 (oldest member, clipped) |

Flags are 1 without UI, 2 renewed, 4 saturated, 8 estimated shown-by, 16 GPU timed, 32 GPU timing lost and
64 gesture input-latency. `shown_ns` is session-monotonic shown-by from the next acquire, or an estimate when
the compositor goes idle. Zero marks a failed draw. The blob supplies the OS window and the exact input
sequences and arrivals for each present (§7).

### 4.4 Names

gui-telemetry reads the interners' deltas off the UI thread. It sends them with each window as
`names: {sites: [[id, parent, name, kind, code, at]], names: [[id, text]], pages: [[id, name]]}` (wire v4, D395;
§3.1 says what each part of a site is). A site's path is its parent chain; the tool keys it by its codes and joins
its names with `>` only to print. The tool merges every delta of a session before decoding, so their order does not
matter.

## 5. Perf incidents

A detector bit leads gui-telemetry to send one `incident` log with `incident.kind: "perf"`, at most one per
signature per session minute. Fields:

| field | content |
|---|---|
| `incident.detector`, `incident.signature` | the detector, and 16 hex of `(detector, top site's path of kinds, cause kind)` (§3.1) |
| `page` | page name |
| `frame`, `window`, `t0_ns` | the frame that fired |
| `top` | up to 10 `{site, why, phase, op, count, unchanged, self_ns}` entries, names resolved |
| `jank`, `latency_ms` | as recorded |
| `blob` | a frames blob of the offending frames plus the 2 before, at most 8 frames, ≤ 32 KB |

The incident also goes to RUM as an `error` with context `{frame, detector, signature}`. No file is written, and
nothing is sealed or replayed (D298). ADR-0040's incidents keep their own fields.

## 6. The profile: as deep as the volume allows

**The tree** is cause → phase → component path → op. Each tree node carries:

- `count`;
- `unchanged` (waste);
- self time;
- the worst single op (`max_ns`);
- total time, which is the sum of self time over its subtree.

The page is a label on every stack.

**Folding the window.** `gui::profile::fold::Profile` folds every frame's attribution block into stacks keyed
`(page, cause, phase, site, op)`, off the UI thread. It keeps every stack; there is no top-N cut.

**Encoding.** LEB128 varints: `version`, `folded`, `stacks`, then per stack in key order `page, cause, phase,
site, op, count, unchanged, self_ns, max_ns`. The byte share is measured on this encoding, before deflate.

**Fitting the share.** When the encoding would exceed its share, the stacks with the least self time fold, in two
levels, until it fits:

1. into `(page, <other>, phase)`;
2. then into `(<other> page, <other>, phase)`.

A folded stack has site `<other>`, an Unknown cause and op `Other`. Folding moves whole stacks and sums their values.
Nothing is clipped, and the folds are counted.

At about 8 B a stack, a 10 KB share holds about 1,200 distinct stacks per 10 s window.

**Frame records.** Sent for interesting frames (a detector bit, a missed vblank, latency over budget) and for one
baseline frame each second. They give per-frame timelines in execution order and per-interaction breakdowns.

## 7. Transport, volume, privacy

**Spool first.** Every outgoing log is written to `<telemetry dir>/spool/` before it is sent, and deleted on a 2xx.
The next start sends whatever is left.

- The spool holds 50 MB at most and drops the oldest windows first, counted.
- The worker wakes when a block arrives, at most 4 times per active second, with no timer (D300). While idle it
  blocks.
- As built (D311, D313, FIELD-SEND-A): one worker owns the `Feed`. App events and stop wake it through
  `Feed::waker()`, which never counts as a UI wake. It blocks in `Feed::wait()` when it holds nothing unsent. It
  uses `Feed::wait_timeout` to the interval deadline only while it holds unsent RUM or app events, so idle still
  means zero wakeups. A count leaves the sender's counters only when the log that carries it is delivered (seeded
  conservation generator `crates/gui-telemetry/src/worker/conserve.rs`). The session log carries `gui::VERSION`
  (D312).
- Close (D321, restated by D322). A second thread only POSTs. The owner thread stays the spool's only writer and
  never blocks on the network. On close the owner spools the closing window and pending events, waits at most
  100 ms for in-flight answers, then exits. Drop joins the owner, never the transport. A group not yet answered is
  resent on the next start. That is at-least-once delivery. For `frames` logs, the reader identifies a resend by
  (`session_id`, `kind`, `window_index`, digest of `blob`, digest of `names`).
  Several frame batches share one reporting-window index, and distinct name spills can share the same empty
  blob. The blob digest preserves distinct batches and the names digest preserves distinct spills.
- **Volume (D310, the owner 2026-12-09, supersedes D297's numbers).** Every frame's record and attribution go in
  `frames` logs: at most 500 KB per active minute and 125 MB per install per day. A window and its frames logs take
  at most a sixth of a minute's bytes. Names are charged first; a name is cut to 256 B. When frames do not fit,
  they are kept in this order: detector, jank, input-to-shown over 50 ms, one baseline per second, then the rest.
  Frames left out are counted. A present that only draws a shown commit again goes once a second and is otherwise
  counted in `presents_repeated`, and the last 8 MB of the day are for the session log, recorder incidents and the
  app's own logs (D574). Measured: a quiet session sends every frame (about 225–300 KB a minute). A busy
  120 Hz session sends 68–97% of its frames at about 500 KB (`crates/gui-telemetry/src/measure.rs`). A frames blob
  delta-coded across frames is the open lever for sending every frame there.
- Decided (D328, D329; FIELD-DELTA, not yet built): frames blob v3 sends every frame of the three `measure.rs`
  cases at 120 Hz.
  - **Per minute.** Measured on 7,200 distinct engine frames per case, `frames` logs take 22.8 / 225 / 424 KB
    a minute (idle / 10k-row scroll / App Data). v2 takes 157 / 452 / 815 KB.
  - **Self-contained blobs.** Each blob is one delta chain, so it decodes alone, and a lost or resent log (D322)
    never breaks another.
  - **Text encoding.** Every blob becomes zlib then base85 (RFC 1924). This waits on a live intake round-trip
    probe; if the probe fails, blobs stay base64, at 24 / 241 / 452 KB.
  - **Chooser.** It sizes each log exactly, so the 1/32 estimate margin goes. Each log's frames are encoded in
    `t0` order.
  - **Cost.** Encoding takes 0.7–2.4 µs per frame on the worker, against 2.3–8.3 µs for v2. The UI thread is
    unchanged.
  - **Measure harness.** `measure.rs` must replay at least 1,200 distinct frames. A 120-frame cycle repeats
    inside each delta column, and deflate then makes App Data look like 9.7 B per frame instead of 59.
  - **Out of scope.** Field-like App Data, with render times and one present per frame, still exceeds the share
    (613 KB). The next lever is time precision in the records (−29% at 42 ns), filed separately. It is not a blob
    change.

**Windows.** A window is a fixed 10 s of session-monotonic time, aligned to the session start. Windows are sent while
frames flow, never while idle. The README is fixed to say so.

**Log kinds.** These are the sender's JSON shapes. Every log carries
gui-telemetry's decoration: `ddsource`, `service`, `version`, `commit`, `session_id`, `ddtags`, `date`, `message`,
`status`, `kind`.

| kind | content | target size |
|---|---|---|
| `session` | `mono0_epoch_ms`, `os`, `arch`, `cpus`, `displays` (currently empty), `telemetry_version` (2), `gui`, `telemetry` (crate version), `build` (`debug\|release`), `report_folder` (`ok` or the kind of error, D554) | once per run |
| `window` | `window_index`, `t0_ns`, `dur_ns`, `frames`, `frames_dropped`, `frames_sent`, `frames_unsent`, `presents_sent`, `presents_unsent`, `presents_repeated`, `presents_dropped`, `gpu_times_lost`, `incidents_unsent`, `profile_folded`, `names`, optional `names_cut`, `pages`, `profile`, `resident_bytes`, `cpu_us`, `dropped.*` | profile ≤ 10 KiB before deflate |
| `frames` | `window_index`, `frames`, optional `presents` count, `blob`. A names spill has zero frames, an empty v2 blob, a `names` delta and optional `names_cut`. | about 48 KiB |
| `incident` | §5 fields. A gesture uses `window`, `input_seq` (its first), and `present_seq` when a present carried its end. A standalone gesture omits `frame` and `present_seq`. | perf capture ≤ 32 KiB, deduplicated |
| `event` | app-provided attributes under `app.<key>` | charged to the daily cap |

`pages` is keyed by page name. Each page holds `frames`, `phases_us` (p50, p95 and max of each UI field, `ui`,
`render`, `gpu`, `shown` and `input_to_shown`), `jank` by class, `missed_vblanks`, and `waste`. The profile blob
itself keeps page ids. `ui` is the sum of the outer phases (input, timers and mail, build, layout, paint, commit),
the one judgement `gui::profile::ui_work_ns` makes and a long task reads (D389).

The `names` delta is `{sites: [[id, parent, name]], names: [[id, text]], pages: [[id, name]]}`. Loss counters
are `dropped.spool`, `dropped.cut`, `dropped.messages`, `dropped.volume`, `dropped.volume_frames`,
`dropped.rejected`, `dropped.lost_frames`, `dropped.unreadable`, `dropped.lost_presents` and `dropped.rum`.

**RUM.**

| event | content |
|---|---|
| `view` | one `view.id` per visit, updated with `_dd.document_version`. `view.name` = page, `view.url` = `app://<service>/<page>` |
| `action` | `click`, `scroll`, or `custom` (keys and other input). `action.target.name` = component path. Context includes `window`, `frame`, `input_seq`, `present_seq`, `mono_ns`, `shown_ns`, `latency_ms`, `components` and `input_kind`. Unavailable identities are null. |
| scroll `action` | one per gesture, adding `frames`, `missed` and `distance_px`; its `input_seq` is the gesture's first and its `latency_ms` the gesture's p95 |
| `long_task` | frames with UI plus render ≥ 50 ms, with `context.window` and `context.frame` |
| `error` | one per perf incident, with context `window`, `frame`, `detector`, `signature` and optional `present_seq` and `input_seq`. Gesture errors have a null frame. |

RUM's `session.id` equals the logs' `session_id`. Under queue pressure the oldest view snapshots yield to
actions, errors and long tasks. Discarded RUM events count in `dropped.rum`.

**Blobs and requests** (measured by FIELD-SPIKE):

| rule | detail |
|---|---|
| one attribute per blob | Each blob is zlib (HTTP `deflate`) then base64, in one string attribute. There is no chunking: the intake keeps a string attribute whole up to at least 1,040,000 characters. |
| frames blob v3 (D328, D329; FIELD-DELTA, replaces v2) | Version byte 3, then ULEB128 n frames. Then 113 columns (the §4.1 fields and the block header, in offset order), each n ULEB128 zigzag deltas against the previous frame in the blob, with wrapping in the field's width. `frame` is stored as delta − 1 and `t0_ns` as delta of delta. Then one flag byte per entry (1 = the same key as the entry at the same index of the previous frame), the keys of unflagged entries as ULEB128, and four value columns of deltas against the matched entry, or against 0. Then the OS window (u16), ULEB128 m presents, 12 present columns (deltas against the previous present; `target`, `drawing`, `submitted` and `shown` are taken relative to the same present's `vblank_ns` first), a member-count column, then `input_seq` and `arrival_ns` columns. Each blob starts its delta base at zero. Counts are checked against the bytes left, and trailing bytes are an error. The README's table is canonical. |
| frames blob v2 (superseded by v3 when FIELD-DELTA lands) | Version byte 2, ULEB128 frame count, then each 384-byte frame and its attribution block. The present section starts with the OS window (little-endian u16) and a ULEB128 present count. Each 64-byte present is followed by a ULEB128 member count and that many 12-byte entries (`input_seq` little-endian u32, `arrival_ns` little-endian u64). |
| profile blob v1 | ULEB128 header `version, folded, stacks`, then ULEB128 fields `page, why, phase, site, op, count, unchanged, self_ns, max_ns` for each stack. |
| deflated request bodies | Request bodies are sent `Content-Encoding: deflate` (zlib, `miniz_oxide`), which cuts blob-heavy logs to about 0.75 of their size. Budgets count the uncompressed JSON. |
| hard stop per log | A log at or above about 1 MiB gets a **202 with its attributes silently dropped**, join keys included. The sender uses a 1,000,000-byte JSON hard stop. It records bytes removed in `cut`. An oversize `frames` log is dropped whole, counted in `dropped.cut`. |
| batch limits | A request holds at most 5 MB of uncompressed JSON and at most 1,000 logs. |
| nesting | At most 19 levels below the log root. Anything deeper arrives as a string; flat ids keep well inside this. |
| investigator wait | Logs appear in search 10–25 s after the send. `field.py pull` and FIELD-ACCEPT's live run wait at least 60 s before calling data missing. |
| Continuous Profiler | Rejected: it needs a secret API key (D295). |

D295's "bundles as ≤ 192 KB chunks with sha256" is moot: there are no bundles (D298) and no chunks. FIELD-SPIKE
showed that 196,608-character chunks round-trip, should bundles ever return.

**Privacy.** What leaves the process: static names (§2.5), counts, times, damage areas, input kinds, and RUM's
D281 input data, unchanged. No new payload carries typed text, window titles or clipboard text. Opting out is
unchanged: `Config::enabled(false)`, or `GUI_TELEMETRY=off`. A replay never sends.

**Join keys.**

- `session_id` on every log.
- `(window, frame)` for a UI frame and `(window, present_seq)` for a present, scoped to the session.
- `(window, input_seq)` for an input's exact present membership. Per-input latency is `shown_ns - arrival_ns`.
- Session-monotonic ns, anchored by `mono0_epoch_ms`.

## 8. Investigator tooling and exports

`tools/field.py`:

| command | what it does |
|---|---|
| `pull` | via `tools/field_dd.py`; the token is never printed; output goes to the gitignored `field-cache/` |
| `sessions` | lists sessions |
| `timeline` | per frame, keeps input sequences |
| `rank` | waste by site × cause × sessions |
| `flame` | pprof with sample types `ops/count`, `self/nanoseconds`, `waste/count` and `max/nanoseconds`, labels `page`, `frame` and `interaction`; also speedscope and Chrome trace JSON (per-site boxes marked `synthetic`) |
| `diff` | pprof `-diff_base` between two sessions or app versions |
| `interaction` | breaks one input down from input to present |
| `explain` | names the detector, site, cause, phase and op, with time and waste |

`rank`, `flame` and `diff` collapse an `Input` cause to its kind, for example `Input(pointer)`. The §11 flame check
is read in the tree cause → phase → site → op: the site's share of self time within its cause's phase node. For an op
that is counted but not timed (`Remount`), the share is of ops.

## 9. Cost budget (D300, which corrects D296) and how it is enforced

All figures are UI thread, telemetry on minus telemetry off.

| item | budget |
|---|---|
| allocations and locks, every frame | 0, except the first intern of a new site or name at mount (≤ 16,384 per session, then fold) |
| steady idle frame | 0 timed ops and 0 tally touches |
| idle wakeups | 0 telemetry wakeups per idle second |
| dropped record blocks | 0 on every `FIELD-OBS-MEASURE` case |
| active worker wakeups | ≤ 4 per active second (drains on pool fill, no timer) |
| added UI time | ≤ 2% of the frame's UI work (`t0` to commit, telemetry off) or ≤ 3 µs, whichever is larger, on every case; ≤ 50 µs per frame on the App Data case |
| render thread | ≤ 5 µs and 0 allocations per present |
| memory | block pool 512 KB (64 × 8 KB), tally ≤ 48 KB (1,024 entries), history 3 KB (8 × 384 B), interner ≤ 1 MB; no ring file (D298) |
| volume | D310 (supersedes D297's numbers): ≤ 500 KB per active minute, ≤ 125 MB per install per day, every frame's record sent while it fits (§7) |

**Enforcement.** `FIELD-OBS-MEASURE` (built in FIELD-WIRE, with a line in `tools/measures.txt`) prints, for each
case:

- `field_alloc`, `idle_wakeups` and `dropped_blocks`. These are EXACT in `score.py`: any rise is a REGRESS. The
  harness also asserts they are 0, so a breach fails the command (R6).
- `timed_ops` and `tally_touches`. These are SIZED: +20% is a WARN.
- the case's shape.

**Cases.**

- a steady idle frame;
- a one-row scroll;
- a keystroke;
- a 10k-row scroll;
- an in-tree App Data case sized to the field shape: about 420 nodes, 250 layout runs, 50 shapes, 290 records and
  at least 919 timed ops with layout, text and paint attribution. It prints that shape.

**Timing** is recorded per D114. The harness takes the minimum of five calibrations of 20,000 operations for each
unit cost. Added nanoseconds equal standalone spans × span cost, plus shared sibling spans × sibling cost, plus
counted-only touches × touch cost, plus published entries × conversion cost. Each span cost includes its two
tally touches. The denominator for the added share is the median UI time with profiling off.

D317 checks five fresh release processes with debuginfo on a quiet reference Mac. Rerun a process whose span
cost exceeds 1.5 times the minimum. The minimum span cost must be ≤ 25 ns. Every App Data run must be ≤ 25 µs
and ≤ 1.5% with at least 919 timed ops. The other cases retain the D300 limits above. A failure goes back to the
architect before changing timing policy.

## 10. Accuracy fixes

| bug | fix |
|---|---|
| `vsync_us` always 0 | `Timings::vsync` removed. Present records carry vblank, target and shown-by. |
| `over_*` ignore the GPU | Jank is judged per present against the deadline and classified. |
| GPU time is a frame or two behind | Joined by commit sequence. |
| no input-to-present latency | `input_to_shown_us` per record, and per gesture for scroll. |
| no scroll in RUM | The render thread reports gestures with their input sequences. The 500 ms observer rate limit no longer applies. |
| run lost before the first send | Spool first. |
| one RUM view per run | One view per page visit. |
| README says 30 s, windows are 5–8 s | Fixed 10 s windows, documented. |
| the digest cannot prove a no-op | Records carry `unchanged` and damage. |
| a clean but slow session leaves nothing to explain | Window profiles are sent for every active window, and perf incidents carry their frames. |
| oversized logs vanish behind a 202 | A 1,000,000-byte hard stop per log, with cuts counted. |
| 200-log batches can exceed 5 MB | Batches are capped by bytes as well as count. |

## 11. Acceptance

1. **Investigator test, automated, from logs alone.**
   - **The demo.** `field_defects` has four switches: per-row reshape on scroll, a redraw in a steady frame, a
     remount on a key change, and wasted relayout on a progress tick. A headless scenario sends its telemetry to a
     local intake stub, which keeps the exact bytes Datadog would.
   - **What the tools must find.** `field.py explain` must name each defect's site, cause and phase. `field.py
     flame` must give the defect's site box at least 50% of its phase's self time.
   - **The referee** is the seed metadata, kept independent of the tools (class 11). The fixtures' `seed.json` plays
     this role offline. A broken variant must fail.
2. **Live check (D290).** Run the demo once on macOS against Datadog, as service `field-obs-check`. Pull its data
   after waiting at least 60 s, and apply the same assertions. Then explain diskcleaner's App Data page from its
   pulled data in a note.
3. **Failure-class tests**, each shown failing first:
   - 1, panic in a timed op;
   - 2, a write inside a span;
   - 3, disposal with live entries, and ids never reused;
   - 4, top-N ties ordered by `(site, op)`;
   - 11, the investigator referee;
   - 13, 20k paths: interner, tally, block and profile all fold, with every op counted;
   - 20, detectors silent on the docs demos and the generators;
   - 22, close never waits on the network;
   - 24, joins by sequence, and detectors find frames by number and time;
   - 25, forgiven waits are not charged;
   - 26, one counter;
   - new class, work charged where it was paid rather than where it was caused.
4. **Generators.** The reactive generator's single-write steps check every op's cause. The layout generator checks
   `unchanged` against a cold rebuild's diff.
5. **Fixtures.** `python3 tools/field.py selftest-obs` passes, and the fixtures are current.
6. **Budget.** `FIELD-OBS-MEASURE` meets D300.

## 12. Alternatives considered

| alternative | why rejected |
|---|---|
| Send `FrameReport` as JSON per frame | About 900 MB an hour, it has no attribution, and it allocates. |
| A threshold journal (GPUI profiler journal, LoAF) | GPUI keeps the exact count and total of work under its floor (`references/gpui/crates/gpui/src/profiler/journal.rs:36-40`), but it judges whole intervals against the refresh interval (measurement version 3, zed#65351) and names no site, phase or cause for a frame's cost. LoAF attributes only scripts of 5 ms or more. Taken from GPUI: work between frames is covered too (timer and mail spans, long turns that make no frame; D334, `docs/research-2026-12-10-gpui-hang-journal.md`). |
| Per-node timing (Flutter debug) | Costs more than the work it measures. |
| A sampler over our own spans | No gain in resolution, and it adds wakeups (D293). |
| Native stack sampling | Needs unsafe code outside gui-display. |
| Continuous Profiler | Needs an API key. |
| Ring file, bundles and field replay | Out of scope (D298). |
| Chunked blobs | Not needed (§7). |

## 13. Trade-offs and revisit conditions

- **Shown-by is accurate to one vblank.** Revisit with FIELD-PRESENT-OS (exact OS present times, new ADR-0029
  sites) when jank needs finer precision, or when a platform's acquire does not block on present.
- **Span timing costs about 30 µs a frame on App Data.** Revisit with sampled timing for fine ops if the `span_cost`
  check exceeds D300's 50 µs.
- **Folds at four levels** (interner, tally, block, profile share). Revisit if `<other>` holds more than 10% of
  self time in field windows.
- **The field profile stops at the op.** Node identity is not sent (D298).
- **The 10 s windows and 1 Hz baseline.** Revisit from Datadog's cost data after the first month. Whether Datadog
  bills before or after decompression was not measured.

## 14. Tasks

This ADR's peer section serves as each engine task's research note. Paths are what each task claims.

| # | task | lane | concerns | paths | after |
|---|---|---|---|---|---|
| 1 | FIELD-SPIKE | tools | Datadog limits; an API pull that never prints the token | `tools/field_dd.py`, `.gitignore`, `docs/m10/field-spike.md` | active (measured) |
| 2 | FIELD-TYPES | engine | `gui::profile`: interners, `Cause`, `Op`, tally, span guard, records, block, fold, detector rules | `crates/gui/src/profile.rs`, `profile/*.rs`, `crates/gui/src/lib.rs` | active (built, in review) |
| 3 | FIELD-WIRE | engine (reactive, structure) | sites per instance; causes on writes and marks; spans for setup, body, binding, effect and handler; typed causes; `FrameRecord` filled; explicit page; `FIELD-OBS-MEASURE` and `span_cost` | `crates/gui/src/app.rs`, `component.rs`, `reactive/runtime.rs`, `reactive/trace.rs`, `reactive/signal*.rs`, `inspect.rs`, `crates/gui/tests/field_obs_measure.rs`, `docs/api/gui.txt` | REPLAY-DOCS; 2 |
| 4 | FIELD-ATTR | engine (layout) | node sites; causes through propagation; `LayoutRun`, `Shape` and `Record` spans and `unchanged`; chunk sites | `crates/gui/src/layout/engine/*`, `layout/patch.rs`, `layout/write.rs`, `paint.rs`, `text/*`, `scene.rs` | SCALE-HIT; 3 |
| 5 | FIELD-PRESENT | engine (dispatch) | present records in release builds; shown-by; GPU by sequence; scroll gestures; `Timings::vsync` removed; input-to-shown | `crates/gui/src/compositor/thread.rs`, `compositor/mod.rs`, `gpu/mod.rs`, `window.rs`, `observe.rs`, `inspect.rs` (timings) | RESIZE-SYNC; 3 |
| 6 | FIELD-DETECT | engine | detectors wired at frame end; the new failure class; class 20 tests | `crates/gui/src/profile/detect.rs`, `crates/gui/src/app.rs` (frame-end call), `docs/failure-classes.md` | 4, 5 |
| 7 | FIELD-PAGE | port | automatic page from the outermost `Tabs` or `Sidebar` | `crates/primitives/src/tabs.rs`, `crates/shadcn/src/sidebar.rs` | 3 |
| 8 | FIELD-SEND-A | telemetry | spool; windows; profile and frames blobs; deflated bodies; a 1,000,000 B hard stop and byte-capped batches; names deltas; README | `crates/gui-telemetry/src/{lib,worker,spool,encode}.rs`, `crates/gui-telemetry/Cargo.toml`, `Cargo.lock`, `crates/gui-telemetry/README.md`, `crates/gui-telemetry/tests/*` | 1, 2; RESIZE-SYNC frees `Cargo.lock` |
| 9 | FIELD-SEND-B | telemetry | RUM view per page; actions with join keys and `input_kind`; one scroll action per gesture; perf incidents | `crates/gui-telemetry/src/{rum,incidents}.rs`, `crates/shadcn/src/run.rs` | 5, 6, 8 |
| 10 | FIELD-TOOL | tools | `field.py` subcommands; fixtures; `selftest-obs` | `tools/field.py`, `tools/field_profile.py`, `tools/fixtures/field/` | active |
| 11 | FIELD-ACCEPT | port | the demo; intake stub; investigator test; live run; diskcleaner note; `measures.txt` line | `crates/shadcn/examples/field_defects.rs`, `crates/gui-telemetry/tests/investigator.rs`, `tools/measures.txt`, `docs/m10/field-accept.md` | 4, 7, 9, 10 |
| — | FIELD-PRESENT-OS | engine (gui-display) | exact OS present times | `crates/gui-display/*` | parked |

**Order.**

1. Task 3 after REPLAY-DOCS.
2. Task 7, and tasks 4, 5 and 8 in parallel, once SCALE-HIT and RESIZE-SYNC are done.
3. Then task 6.
4. Then task 9.
5. Task 11 last.

At most two engine builders run at once.

## 15. Open questions for the owner

1. **Volume (D297).** ~~Are ≤ 100 KB per active minute and ≤ 25 MB per install per day acceptable for the shared
   Datadog account?~~ Answered 2026-12-09: five times that, sending every frame's record (D310, §7).
