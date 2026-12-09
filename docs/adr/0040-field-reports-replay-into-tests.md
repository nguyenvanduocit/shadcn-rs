# 0040. Field reports replay into tests

Status: accepted 2026-11-30 (D117, approved by the owner; architect, field data loop). Amended 2026-12-09 by
[ADR-0050](0050-a-ui-turn-reads-one-logged-time.md) (D289), which introduces field log format 4 and logged UI turn time.
Ledger: FIELD-REC = FIELD-1..3, FIELD-REPLAY = FIELD-4..6. Extends ADR-0015 and ADR-0033's input log,
ADR-0023's frame report and hang log, and ADR-0028's mismatch record ("Sampling in release": the record and its
diagnostics port are defined here). Changes no component code.

## Goal

The user's direction (2026-11-30): bring the toolkit to a release standard, build real apps on it, and feed what those
apps record back into the toolkit; after release, improve it step by step. The data loop has to be right from the start.

What the user sees:

- An app built on `gui` outside this repo turns on field recording with one call. When something goes wrong (a panic,
  a hang, a slow input, a frame that does not match its cold rebuild, an abort), the app keeps a **field report**: one
  local text file. The recorder itself sends nothing. Typed text and other user content are redacted unless the app
  opts in. (D281, 2026-12-09, supersedes "nothing is sent" for apps: `gui-telemetry`, which `shadcn::run` starts by
  default, sends these reports, frame timings and input to Datadog when a client token is set; an app opts out with
  `Config::enabled(false)` or `GUI_TELEMETRY=off`.)
- The report replays deterministically with the same app build: `GUI_REPLAY=<report> <app binary>` runs the app
  headless on the recorded input and says `reproduced <signature> at line N`, or `diverged at frame F` and why.
- The replay becomes a regression test, a generator seed or a bench case through one option, and a minimizer shrinks
  it first.
- Reports from all apps merge into one table, `docs/field-issues.tsv`, with one row per signature, counted by the
  sessions it hit. The product manager ranks the post-release backlog from that count.

## Invariant and owner

**Replay determinism.** Take a session log and the same app build. In replay, the UI thread takes the same turns in
the same order, with the same inputs, and every frame digest matches the recorded one. This holds only if everything
the UI thread reads from outside `gui`'s deterministic core comes through a logged boundary, and the replay feeds the
log in its recorded order.

- **Owner:** `gui`. The render or platform thread stamps the input and hands its record to the UI with the message.
  The UI writes the order of the turns it handles. `gui::field` owns the session, incidents, redaction, signatures
  and replay.
- **The boundary**, and where each source is logged:

| Source the UI thread reads | Logged as | Exists today |
| --- | --- | --- |
| Platform input (pointer, wheel, keys, IME, AccessKit actions) | event lines | yes (`compositor/input_log.rs:15-60`) |
| What the platform says about the window (resize, focus, visible, chrome, a11y on or off, quit) | `told` lines | yes |
| Render thread decisions (grant, commit, drawn, seen, diverted) | `obs` lines | yes |
| Mail from other threads, including `spawn` answers | `obs mail <site> <nth>`: the order only | yes (`window.rs:1110-1135`) |
| Final mailbox sender went away | `obs mail-ended <site> <nth>` | yes (ADR-0050) |
| Frame time and wall time | `grant <ms>` per main frame; header `wall <epoch>` | grant yes, wall no |
| Elapsed time as read by app code | `<T> obs turn` before each UI turn's work | yes (ADR-0050) |
| `gui::random` with no seed set | header `seed <origin>` (`random.rs:19-31`) | no |
| Clipboard paste (a synchronous input read, ADR-0028) | `paste <len>` (content only if the app opts in) | no |
| Settings read when focus returns (text smoothing, `focused()`, `app.rs:1920`) | `told settings <...>` | no |
| Renderer lost (ADR-0015 invariant 7) | `told lost` | no |
| Fonts and locale | header `env <fingerprint>` (font set hash, locale) | no |

- **What the engine itself must keep:** no observable order may come from iterating a `RandomState` hash map. The
  layout pool already does identical per-node work on every schedule (ADR-0039). Timers already run on `gui::clock`,
  and the lints keep components on `gui::clock` and `gui::random` (ADR-0028, "What lands at K4a").
- **Detection, not prevention, for app code (AGENTS.md threat model).** An app that reads `Instant::now`, `rand`,
  `std::fs` or its own `Arc<Mutex>` state inside the UI thread breaks determinism. The engine cannot stop that. Replay
  reports the first diverging frame and, when it can tell, the cause: `mail <site> <nth> never arrived`, `a frame the
  log has no grant for`, `env differs: fonts`. `gui` ships a `clippy.toml` snippet with the same disallowed methods
  `primitives` and `shadcn` use, and recommends it to apps.

## What a field report contains

A report is a **session log**: the field input log, format version 4, with the incident lines in it. It stays text with one
line per fact (ADR-0015's reason: a log can be read, cut and written by hand), and it replays through the one routing
(`Router::route`, `compositor/replay.rs`).

- **Header:** `gui-input-log 4`; platform; `window <w> <h> <scale>`; `build <app
  name> <app version> <app commit|->`, taken by a macro in the app's crate (`gui::field::app!()`); `gui <version>
  <commit|->` from `option_env!("GUI_COMMIT")`; `profile release|debug`; `seed <origin>`; `wall <unix ns>`; `content
  redacted|full`; `env <fingerprint>`.
- **Body:** the existing event, `obs` and `told` lines. Added:
  - `<T> obs turn`: the pinned elapsed sample from the start of a UI turn. The first body line gives setup's time.
    Each later turn line comes before the app work and any message record for that turn.
  - `<t> obs frame <n> <digest>`: one line per main frame. Before F4 the digest is FNV-1a over counts already in the
    `FrameReport`: rendered instances, layout `placements`, misses and measures, the `LayoutDiff` counts, chunks
    recorded, and the a11y update's node count. After F4 it is the content hashes F4 keeps on snapshots.
  - `<t> incident <kind> <signature> frame <n> <fields…>`: one line per incident. The kinds are `panic`, `hang`,
    `slow-input`, `mismatch`, `faulted`, `render-failed`, `duplicate-key`, and `abort` (written at the next launch).
  - `<t> report frame <n> <counts…>`: the `FrameReport` of the incident frame and the 8 main frames before it. Counts
    and timings only: `timings`, `layout`, `visits`, `paint`, `footprint`, `drawn`, and the component *type* names
    that rendered. No `causes` strings, because they can quote user text.
- **Trailer:** `end clean` at a clean exit. A file without a trailer at the next launch becomes an `abort` incident,
  appended to it.
- **Privacy by default:** `content redacted` maps each typed character to a substitute of its class (`a`, `A`, `0`,
  and a space stays a space; other characters become `x`). The same mapping covers IME preedit and commit text,
  AccessKit `value` data, window titles in `chrome` lines and paste content (length only). Panic messages are left
  out, as Rake does (`references/rake/docs/crash-reports.md:5`). The panic location (`file:line` in the app's source)
  is code, not content, so it is kept. `content full` is the app's choice, made in code, for its own builds or with
  its user's consent. Redaction happens on the recorder thread, before anything is written to disk.
- **Local only:** the app gives a directory (`RunOptions::field`, or `GUI_FIELD=<dir>` for a developer run). `gui`
  writes there and nowhere else, never uploads, and has no sink API. An app that wants its reports elsewhere copies
  the files itself.
- **Retention:** a session that ends `clean` with no incident is deleted at exit. A session with an incident is kept.
  At most 2 sessions per signature and 32 reports in all are kept, oldest deleted first. `index.tsv` in the directory
  keeps the counts of every signature, including those whose sessions were deleted. A session stops growing at
  32 MB: the log then writes `truncated` and keeps only incident lines. Such a report still counts, but it does not
  replay from the start, and the triage table marks it so.

## Cost budget

To be confirmed by performance-dx-lead, who owns the budgets. Proposed:

- **Off (the default):** no thread, no file, no allocation. Each event costs one branch on `Option<Recorder>`, which
  is already there (`window.rs:1176`). The frame digest and the panic-location hook are not installed.
- **On:**
  - UI thread: 0 allocations added per steady frame. The digest line is a fixed-size record sent down a bounded
    `sync_channel` (preallocated, so a send does not allocate).
  - Render thread: input hop p99 at most 0.02 ms above recording off. ADR-0033 measured 0.03 ms idle.
  - Recorder thread: under 1% of one core with the pointer moving at 120 Hz.
  - Disk: 2 MB or less per hour of typical use, 32 MB cap. Writes flush every 250 ms, at each incident and at exit.
  - Idle: no wakeups. The recorder blocks on its channel, and the flush timer is armed only after a write.
  - A full channel never blocks the render thread. The line is dropped and the session is marked `lossy`. A lossy
    report is counted but never claimed to reproduce.

## How replay reproduces

`gui::field::replay(log, setup) -> Replayed` runs the app's own `setup` closure in a headless `Scenario`. It is the
same closure `gui::run` takes, so an app gets replay without writing anything. `gui::run` checks `GUI_REPLAY` first,
like `GUI_RECORD_INPUT` and `GUI_DEVTOOLS`, and then runs the replay instead of opening a window.

- The header sets the wall time and random seed. Replay takes setup's elapsed time from the first `obs turn`.
- Each later `obs turn` installs elapsed time and drains all timers due at that sample. Producer stamps still drive
  compositor routing and motion. Recorded format-3 field logs require a new recording.
- Each line is fed in order through `Router::route`, the compositor's wheel and gesture handling, and the UI turn.
  This is the path `compositor/replay.rs` drives today for its probe scene, now driven with the app's root.
- A main frame runs at each `grant`, with the frame time the grant names. With no `obs` lines (a hand-written or
  minimized log), the synthesized schedule `replay.rs` already has is used.
- **Mail is fed in its order, and its content is made again.** Jobs run for real during replay. At `obs mail <site>
  <nth>` the turn waits, with a timeout, for that mailbox's `nth` value, then delivers it. A job that is pure on its
  inputs (a sort, a filter, a parse) reproduces exactly. A job that reads the network or the disk may not: before F3,
  replay reports `diverged: mail <site> <nth>` and names the site. After F3, a port whose message type implements
  `field::Recorded` (a text codec) has its content logged, subject to the content mode, and replay hands back the
  recorded answer instead of running the job. This is rr's rule (`docs/m10/research-scroll.md:63-70`): the log is
  written by the party that defines the order, and replay feeds it sequentially.
- After every main frame, replay compares its digest with the logged one. The first difference stops the replay with
  `diverged at frame F (line L)`, and with the env or mail cause when the header or log names one. This is the
  per-frame state hash of deterministic lockstep engines (`references/rune/research/14-research-determinism-verification.md:144-148`).
- The outcome is `Reproduced { signature, line }`, `Diverged { frame, line, why }`, or `Clean`.

## From replay to test, seed and bench

`GUI_REPLAY_TO=<what>:<path>` together with `GUI_REPLAY=<file>`:

- `min:<path>` shrinks the log with ddmin (Zeller and Hildebrandt, "Simplifying and Isolating Failure-Inducing Input",
  TSE 2002). It removes chunks of event lines and keeps a chunk out if the replay still gives the same signature. It
  first tries without the `obs` lines (the synthesized schedule). If the incident still reproduces, the result does
  not depend on timing; if it does not, the `obs` lines are kept and the result is marked `timed`.
- `test:<path>` writes a Rust test: the log, minimized first, next to it as a `.log` file, and
  `gui::field::replay(include_str!(…), setup)` asserted `Clean`, with a comment line `// field: <signature>`. The test
  is red until the fix lands, which is the AGENTS.md rule that a failing test comes before the code.
- `seed:<path>` adds the minimized log to an engine area's corpus (`crates/gui/tests/corpus/<area>/`). That area's
  seeded generator replays each corpus log as a prefix and then goes on with seeded random actions. This is the
  corpus seed of a fuzzer, and it explores the state space around the field failure.
- `bench:<path>` writes the log as a bench workload. A `hang` or `slow-input` incident becomes a case that replays at
  display rate and reports p95 and allocations per interaction (ADR-0023's measures).

**Where the test lives.** A report replays only with the app's code, so the exact reproduction lives in the app's
repo. Two kinds of report come back into this repo:

1. **App-independent:** the incident is in input routing, scroll, gestures or the compositor. The minimized log goes
   into `crates/gui/tests/input_logs/` and replays against the probe scene with no app, as the six logs there do
   today.
2. **App-dependent:** the incident's component path is all `gui`, `primitives` and `shadcn` types (the report lists
   them). The minimized log plus that path are enough for an engineer to rebuild the tree in a docs page or a
   `Scenario`. The test carries `// field: <signature>` and must fail on the reported `gui` commit and pass after the
   fix. Incidents in app-only types stay with the app.

## Triage

- **Signature.** The kind, plus the engine site and phase (the `reach` site of ADR-0036, or the check or frame
  phase), plus the panic location's file in the app's crate without the line, plus the innermost 3 component type
  names (`std::any::type_name`). For `hang` and `slow-input`, the slowest phase and the duration bucket (50 ms ×2^k)
  stand in for the location. It is hashed to 16 hex digits. The line number and the build go in the row as sub-keys,
  so an edit that moves a line does not split one bug into many. Ladybird's signature hashes the whole stack
  (`references/ladybird/Libraries/LibWebView/CrashReportDiagnostics.cpp:94-102`), and an unresolved frame changes it
  (`references/ladybird/Tests/LibWebView/CrashReportLateLibrary.cpp:11-26`). Ours holds no address or stack.
- **Location.** The turn's arbiter records every incident (`engine/turn.rs:180-205`), with or without a panic hook.
  The location comes from a hook that `gui::field` chains in front of the previous one, only while recording is on.
  If the app later installs a hook that does not chain, the incident is still recorded, as `location -`. Rake shows
  the fragility that this degraded path avoids (`references/rake/docs/crash-reports.md:71-80`).
- **Table.** `tools/field.py triage <dirs…>` merges the `index.tsv` files and the reports into
  `docs/field-issues.tsv`. The columns are signature, kind, site, phase, file, component path, sessions, occurrences,
  apps, builds, first seen, last seen, status, test and issue. Status is `new`, `reproduced`, `tested` (a test with
  `// field: <sig>` exists in the repo), `fixed`, `regressed` (seen again in a build after the fix), `k8` (a site on
  AGENTS.md's bridge list), or `lossy`/`truncated`.
- **Rank:** sessions affected, times a weight (abort 8, panic 4, mismatch 4, faulted 4, render-failed 4, hang 2,
  slow-input 1, duplicate-key 1). Sessions, not occurrences, so one looping session does not inflate the count. The
  score is input to the product manager, who sets priorities. The script prints the top rows; it decides nothing.

## Minimal slice before the first release, and what comes after

The slice touches only `crates/gui` (`compositor/input_log.rs`, `window.rs`, `app.rs`, `random.rs`, a new
`field.rs`, `devtools.rs`'s `FrameLog::push`, and the arbiter's top in `engine/turn.rs`), plus `tools/field.py`. It
changes nothing in `primitives` or `shadcn` and nothing in the run-once port.

| In the slice (FIELD-1 to FIELD-6) | After it |
| --- | --- |
| Log v3, header, redaction, bounded channel, trailer, retention | F2: incidents from the release fork; the `mismatch` kind from F4's sampled check feeds the same incident line |
| Incidents: panic, hang, slow input, faulted check, render failed, duplicate key, abort | F4: digests from content hashes on snapshots replace the count digest |
| Count digest per frame | F3: `field::Recorded` ports carry mail content; exact replay of I/O apps |
| Replay of an app's `setup`, divergence report | K8: bridge sites leave the `k8` status list as the code goes |
| `min`, `test`, `seed`, `bench` outputs | Keyframes and seek: only if real sessions pass the cap (revisit) |
| Triage table | An opt-in delivery sink: only if the user asks for one |

## Peers and where they break

- **Alacritty ref tests.** `--ref-test` (`references/alacritty/alacritty/src/cli.rs:30`) writes the PTY bytes, grid,
  size and config (`alacritty/src/window_context.rs:501-527`), and `alacritty_terminal/tests/ref.rs:100-138` replays
  them as a test. It works because a terminal is a pure function of one byte stream. Its limits are ours to avoid.
  Config is captured partially (`history_size` alone, `ref.rs:89-92`), so the other options fall back to defaults.
  Keyboard input is not in the recording, so input bugs never become ref tests. The oracle is the recorded grid, a
  golden that breaks when serialization changes. We record the full UI-thread boundary, and our oracle is the cold
  rebuild and the incident signature, not a recorded picture.
- **Blinc's recorder** (`references/blinc/crates/blinc_recorder`). Its `standard` preset drops pointer moves
  (`session/config.rs:38-48`). Its ring buffer drops the oldest events (`session/recording.rs:165-169`), so a replay
  starts without the state they built. Its replay clock runs on `Instant::now` (`replay/clock.rs:70-104`), so replay
  timing changes run to run. We never throttle or drop events silently: a dropped line marks the session `lossy`, and
  a size cap marks it `truncated`. Time in replay is the log's.
- **Rake's crash records** (`references/rake/docs/crash-reports.md:1-11`, `:42-50`, `:71-80`). Records are local, the
  panic message is left out by default, delivery is opt-in, the version comes from the consumer's crate and never from
  Rake's, and a caught panic is still recorded. Its tests are named after the failures they cover:
  `huge_panic_payload_is_never_serialized`, `hook_io_failure_preserves_original_panic_without_recursive_abort`,
  `concurrent_panics_and_two_delivering_processes_do_not_duplicate`,
  `killed_retention_owner_is_recovered_on_next_open_and_delivery`
  (`crates/rake/tests/crash_reports.rs:267`, `:330`, `:283`, `:427`). We adopt local-only storage, the omitted
  message, the build taken in the app's crate, and the bounded retention. The record does not depend on a hook here:
  the turn records it.
- **Burin record/replay** (`references/burin/tests/l5_record_replay.rs:1-7`). Its replay did not rebuild the tree
  (B1), one recorded kind was a no-op (B2), and the recorder had no hover, scroll, drag or key events (B3). Every kind
  in our boundary table has a round-trip test, and replay always starts from the app's `setup`.
- **rr and ReVirt** (`docs/m10/research-scroll.md:63-70`). Each nondeterministic input is logged at its point in the
  one execution order, by the party that defines that order. That is already ADR-0033's single producer.

## Alternatives considered

- **A state snapshot (heap dump or signal arena dump) instead of an input log.** It would replay from any point. But
  app state is not serializable in general (closures, handles), a snapshot holds user content, and it is large.
  Rejected; keyframes are a revisit condition.
- **A trace export only (Perfetto, Chrome tracing).** Good for hangs and nothing else: a trace cannot reproduce a
  panic or a mismatch. Our `report` lines carry what a trace would.
- **Record mail content always, through `serde`.** It would need a new dependency and a bound on every message type,
  and it would log user data. Rejected for the slice. F3's opt-in `Recorded` codec covers the ports that need it.
- **Recording on by default** (Rake). The log is a keystroke-shape log on the user's disk. A toolkit should not write
  one without the app's decision. The app turns it on in one line.
- **One opaque binary format.** Smaller, but it breaks the "cut and write by hand" property that the minimizer and
  human triage rely on. Text compresses well if size ever matters.
- **An OS-level recorder (rr).** Linux only, and blind to Metal, AppKit and the GPU. At most a later escape hatch for
  native crashes on Linux.

## Tradeoffs

- Redacted text changes glyph widths, so a bug that depends on the exact content may diverge in replay. The replay
  says so (`content redacted`), and the app can switch to `full` for its testers.
- Replay of an app that does I/O in jobs is exact only after F3, or for jobs that are pure.
- A count digest can miss a divergence that keeps all counts equal. The replay then fails later, at the incident or
  the next digest that differs. F4's content hashes close this gap.
- A signature without line numbers merges two distinct panics in one file under one component path. The line is a
  sub-key, so triage can split them.

## Revisit when

- Real sessions hit the 32 MB cap: add keyframes, or ask apps for restart points.
- More than a fifth of reports end `diverged` from mail: bring forward `Recorded` ports (F3).
- Signatures merge distinct bugs more than about 1 time in 10 when checked by hand: add the line to the hash.
- Recording on breaks a budget above: move the digest off the UI thread, or sample it.
- The user wants reports from apps they do not build themselves: design an opt-in delivery sink, still with no
  default destination.

## Tasks

The lane for all of these is **engine** (D112). That means a peer note (this ADR's peer section serves as it), red
failure-class tests first, and a seeded generator with a referee. None of them touches `crates/primitives`,
`crates/shadcn` or the run-once port. Test only what changed (D106).

| Id | What and where | Acceptance (machine check) | Depends on |
| --- | --- | --- | --- |
| FIELD-1 | Log v3: header lines, redaction on the recorder thread, bounded `sync_channel` with the `lossy` mark, 250 ms flush, `end clean` trailer, `truncated` cap, retention and `index.tsv`. `gui::field::{FieldConfig, app!}`, `RunOptions::field`, `GUI_FIELD`. Paths: `crates/gui/src/field.rs` (new), `compositor/input_log.rs`, `window.rs` (`record_input`), `random.rs` (expose the origin), `clock.rs` (wall epoch). | `tests/field_log.rs`: every boundary kind round-trips through write and parse; a seeded generator of random event and text lines finds no typed character in a redacted file (referee: grep against the generated text; a variant that skips redaction fails); `field_off_costs_nothing` (`heap::measure` over 600 steady frames is equal with field off and before, and no `gui input log` thread exists); a full channel marks the log `lossy` and the render thread does not block | — |
| FIELD-2 | Incidents and signatures: the arbiter's top (`engine/turn.rs`) records `panic` with the site and the innermost component types; a chained hook supplies the location; `FrameLog::push` records `hang`; hop latency above budget records `slow-input`; `CheckReport::Faulted`, render failure and duplicate keys; `abort` from a missing trailer at the next launch; `report` lines for 9 frames. | `tests/field_incidents.rs`: a panicking handler writes exactly one `panic` line with a stable signature across two runs and across a line shift in the test file; a later non-chaining hook still gives `location -`; a child process that aborts gives an `abort` at the next open (the Rake pattern); a 60 ms frame gives one `hang` | FIELD-1 |
| FIELD-3 | Frame digest: one `obs frame <n> <digest>` line per main frame from the `FrameReport` counts. Paths: `app.rs`, `window.rs`. | A docs demo session scripted twice gives identical digest lines; a mutant that skips one layout write changes a digest (the referee catches it); 0 UI-thread allocations added per steady frame with field on | FIELD-1 |
| FIELD-4 | Replay: `gui::field::replay(log, setup)`; `GUI_REPLAY` in `gui::run`; clock, seed and wall time from the header; mail waits for `nth` with a timeout; divergence by digest, with its cause. Reuses `compositor/replay.rs`'s routing. Engine determinism audit: no observable order from `RandomState` iteration in `crates/gui/src`, made a test. | `tests/field_replay.rs`: record a scripted app with a panic and replay it: `Reproduced` with the same signature 10 times out of 10; a replay variant that ignores the header seed gives `Diverged` (referee); a job reading the clock outside `gui::clock` gives `Diverged` and names the frame; the seeded generator of random logs gives identical outcomes and digests on two replays | FIELD-1, FIELD-2, FIELD-3 |
| FIELD-5 | Outputs: `GUI_REPLAY_TO=min|test|seed|bench:<path>`; ddmin with the schedule-free attempt first; the corpus prefix hook in the seeded generators of the dispatch and list-window areas; the bench reader. | A 2 000-line log with a 3-event trigger minimizes to 10 event lines or fewer and still reproduces; the generated test compiles, fails on the recorded commit and passes when the bug is removed; a corpus file is picked up by the generator test (seen in its log) | FIELD-4 |
| FIELD-6 | `tools/field.py triage` → `docs/field-issues.tsv`; ranking, the `tested`, `regressed` and `k8` statuses; a `clippy.toml` snippet for apps in `docs/field.md`. | `python3 tools/field.py selftest`: sample `index.tsv` files from two apps merge to the expected rows and rank, a `// field: <sig>` test flips a row to `tested`, the same signature in a later build flips it to `regressed` | FIELD-2 |
| FIELD-7 (after F3, F4) | `mismatch` from F4's sampled check; content-hash digests; `field::Recorded` ports with logged content and replay answers. | Release monkey with a planted mismatch writes one `mismatch` incident that replays to `Reproduced`; a network-style job behind a `Recorded` port replays exactly with the network cut | F2, F3, F4 |

## Replay watchdog (amendment 2026-11-30, architect, D123)

FIELD-REPLAY reached its cap with failure class 25 back twice (`docs/m10/field-replay-r3-claude-verify.md`). The
watchdog was one wall-clock budget, the log's last stamp + 5 s (`crates/gui/src/field/replay.rs:83-92`, `:25`). It
covered thread spawn, engine start, setup and playback. At this machine's normal load (17-31 on 10 CPUs), a correct
47 ms replay ran past it and reported `Hung { frame: 0 }`, which looks the same as a real hang. This amendment changes
only how replay bounds time. Nothing it supersedes was a standing decision: the deadline was an implementation choice
under FIELD-4. So this is an amendment, not a new ADR.

**Guarantees, owned by `gui::field::replay`:**
- (G1) A correct replay never reports `Hung` because the machine is slow or a lock is contended. No replay reports
  `Hung` while the replay thread is in engine-only code.
- (G2) If app code never returns (class 22), replay ends within a bounded time and names the hang: the frame, the log
  line, and whether it was in setup, a turn, or a job's mail.
- (G3) Minimization has the same result on a quiet machine and on a loaded one. Otherwise it fails and says why. It
  never quietly returns a different or larger log.

### The rule

1. **What the watchdog measures: time without progress, in credited wall time, in app code only.** The replay thread
   publishes two values in its `Origins`, both relaxed-cost and replay-only:
   - `progress`: the log line index from `Driver::before`, plus the frame from `start_frame`.
   - `phase`: one of `Engine`, `Setup`, `Line(n)` or `Mail(site, nth)`.

   A watchdog loop on the calling thread wakes every `P = 100 ms` (`recv_timeout(P)` on the result channel). It adds
   `min(elapsed since last wake, 2P)` to a stall counter. It resets the counter to zero whenever `progress` or `phase`
   has changed. The `2P` cap credits no time to a wake that came late, for example during system sleep or when the
   watcher itself was descheduled. This is zed's rule: `HangDetector::take_active_time` caps the credited span at
   `max_elapsed` "so time this thread spent suspended isn't counted"
   (`references/zed/crates/gpui/src/profiler/hang.rs:200-207`, `:101-128`, test at `:1299`; the monitor passes
   `interval * 2`, `references/zed/crates/gpui/src/profiler/hang/monitor.rs:97`).
   - Inside app code (`Setup`, `Line(n)`, `Mail`), the stall limit is `W = 10 s + 4 × (the longest duration on any
     timing incident in the log)`. The live app recorded that duration as legitimate work, so replay allows for it.
     W is fixed by the log, the same on every machine.
   - Inside `Engine` (thread spawn, engine and font start, building the `Scenario` outside the setup call, and the end
     of the log), there is no hang limit. Only a backstop `B = 120 s` of stall applies.
   - There is no budget for the whole replay. A long session gets the same per-step bound as a short one.

2. **How a hang is told from a slow machine: by where the thread is stuck, not by how long it took.** Engine code
   between two log lines is finite and deterministic for a finite log. Only app code can fail to return in an ordinary
   way (a parked handler, a callback that spins, a timer that keeps rescheduling itself, a job that never sends). The
   driver already marks every point where it hands control to app code: the setup closure, each `before(index)` line
   turn, and each mail wait. So `phase` comes from the driver at those points. It is not set at the per-call
   `UserCode` gate (`crates/gui/src/engine.rs:3637-3662`). That gate is debug-only and on the hot path, and a
   per-line phase is precise enough for this purpose.

   An engine stall still counts as progress-free time. But under load it only ever reaches `Starved`, after 120 s,
   never `Hung`. A starved thread and a blocked one both use about zero CPU, so CPU time cannot separate them.

3. **The outcomes.** The `Replayed` enum changes, with no backward compatibility:
   - `Hung { frame, line, at: Stuck }`, where `Stuck` is `Setup`, `Turn` or `Mail { site, nth }`. It is reported when
     app code makes no progress for W. The CLI prints `hung in <at> at frame F (line L)` and exits 1.
   - `Starved { frame, line, waited }` is new. It means engine-only code made no progress for B: either the
     environment or an engine bug, and never app code. The CLI prints `starved at frame F (line L) after Ns` and exits
     2, so a script can tell it from a verdict.
   - **No automatic retry.** Replay is deterministic, so a real hang in app code happens again at the same frame, line
     and phase. A retry would double the cost of every true hang and teach nothing new. The fix for slowness is that
     slowness no longer counts outside app code, not a second attempt.

4. **The mail wait has no clock of its own.** Replay does not decide a job's result. Jobs run for real (see "How
   replay reproduces"), so the wait is a wait on app code. The fixed 1 s `recv` at
   `crates/gui/src/compositor/replay.rs:1636-1643` is replaced with:
   - The driver sets `phase = Mail(site, nth)`.
   - It waits for that address in slices of P, and checks `cancelled` between slices.
   - It stops when the mail arrives (deliver it), when the mailbox closes with no value (`Diverged`, "mail never
     arrived", the same as today), or when it is cancelled. A cancel happens when the watchdog reports
     `Hung { at: Mail }`.

   The non-field replay path, the 5 s branch at the same site, has no watchdog and stays as it is (issue 147).

5. **ddmin trials have three outcomes** (Zeller and Hildebrandt 2002: pass, fail and unresolved; only a failing
   outcome reduces the input).
   - A trial that prints `reproduced <sig>` counts as reproduced.
   - A trial that exits with a classified other outcome (`clean`, `diverged`, `hung`) counts as not reproduced. These
     outcomes are deterministic.
   - A trial that exits `starved`, is killed by the parent's backstop (`B + 10 s`), or fails at I/O is unresolved.
     An unresolved trial is retried once in a fresh process. If it is still unresolved, `export` stops with
     `minimization unresolved at trial N: <why>`, writes no files and exits 2.
   - The schedule-free probe (`timed = !reproduces(free)`) follows the same three outcomes.
   - The parent no longer applies `trial_budget`. The child's own watchdog decides `hung`, and the parent keeps only
     the backstop that reaps a child that never ends (`replay.rs:738-776`).

   This is the one retry in the design. It is in a killable child process, and it exists so that G3 holds on a busy
   machine.

### Alternatives

- **One wall budget, made longer (for example last stamp + 60 s).** Rejected. It moves the threshold, but still
  counts startup and queueing, and the measured slowdown is already 13× (230 ms to 3.07 s). Class 25 asks for a budget
  that measures only the work.
- **Separate startup and playback wall budgets.** This is part of the rule: the startup stall gets B, not W. But a
  playback budget for the whole replay still grows with the log and is eaten by load. A per-step stall window does
  not have that problem.
- **CPU time of the replay thread.** Rejected:
  - `std` has no thread CPU clock. Reading it needs `clock_gettime`/`thread_info` through unsafe code, which would
    widen ADR-0029's single OS boundary (`gui-display`) for a test utility, or a new dependency.
  - A thread blocked in a hang and a thread starved by load both use about zero CPU, so it does not separate the two
    cases G1 needs separated.
  - It does catch a spinning hang, but the phase rule catches that already.
- **A deterministic step budget (count turns or work).** Rejected as the hang detector. A hang is one step that never
  returns, and nothing counts inside it. A timer that keeps rescheduling itself produces turns without end. Counting
  log lines handles that case, and that is what `progress` is.
- **A cross-thread "in user code" flag at the `UserCode` gate.** Rejected for now. It would add an atomic store on
  every effect, computed and handler call in release builds (a hot path; performance-dx-lead would have to sign it
  off), and it would only move a stall inside engine work during a turn from `Hung` to `Starved`. Per-line phases
  are enough at W ≥ 10 s.
- **Retry on `Hung`.** Rejected (rule 3).

### Prior art

- zed's `HangDetector` (cited above) caps credited time per poll, so suspension does not count as a hang.
- makepad's Metal watchdog (`references/makepad/platform/hal/src/backend/apple/metal/timing.rs:272-284`, message at `:304`) reports a
  stall it cannot attribute as a diagnostic, never as a verdict ("A runaway shader ... or the GPU starved by another
  process"). That is the line between `Starved` and `Hung`.
- nsh's lifecycle watchdog (`references/nsh/crates/nsh-tui-host/tests/host/lifecycle/supervise.rs:129-148`) is one
  wall deadline for a whole case. That is the shape that failed here.
- cargo-nextest (from its documentation, not in `references/`) has `slow-timeout = { period, terminate-after }`.
  It reports SLOW for each period, and TIMEOUT only after N periods. That is the same split between a period without
  progress and a verdict.

### Revisit when

- A correct replay reports `Hung` at the machine's real load, meaning one app step took more than W. Then raise the
  W floor or scale it, using the per-phase stall maxima the brief requires.
- `Starved` shows up in field triage or test runs more than rarely. Then find out which engine-only span is slow
  (startup is the suspect), and consider the `UserCode`-gate flag with performance-dx-lead.
- The non-field replay path gets a watchdog. Then apply rule 4 there too.
