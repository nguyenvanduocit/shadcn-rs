# Engineering infrastructure for a high-performance Rust GUI (memory, threading, testing, devtools, hot reload)

Scope note: findings come from (a) local reference checkouts under `/Users/firegroup/projects/shadcn-rs/references/` (cited as `references/<repo>/<path>:<line>`, read 2026-11-21), and (b) a small number of web primary sources. Items labelled "(prior knowledge, not re-verified this session)" in Inferences come from general background and need a check before going in the final report.

Project baseline (from the repo itself): workspace lints `unsafe_code = "forbid"`, deny `unwrap/expect/panic/indexing_slicing/arithmetic_side_effects/as_conversions` (`/Users/firegroup/projects/shadcn-rs/Cargo.toml`, `[workspace.lints]`); a counting global allocator already exists (`crates/gui/src/heap.rs:1-10`: "a binary that installs [`COUNTING`] as its global allocator gets what each frame allocated ... The counts are the process's, every thread's allocations included"); bench reports p50 allocations/bytes per steady frame (`crates/shadcn/examples/docs/bench.rs:108-109,364-365`); verdict screenshot diff has a `Tolerance` struct (`crates/shadcn/examples/docs/verdict.rs:60,148`); devtools over a socket and a headless `Scenario` (`crates/gui/src/devtools.rs:1-15`, `crates/gui/src/app.rs:833-1079`); a cross-thread `mailbox` built on thread-local `RefCell` drains (`crates/gui/src/mailbox.rs:62-65`).

## Memory: arenas, generational handles, per-frame bump allocation, interning, allocation budgets

### Takeaway
GPUI (Zed) is the closest production precedent: elements live in a per-window, per-frame bump arena that is cleared after every draw, while long-lived state lives in a handle-addressed entity map; Ladybird's new Rust LibWeb goes further with copy-on-write chunked columns (struct-of-arrays) so a frame can be "published" to another thread for one refcount. Both require `unsafe` internally, so under `forbid(unsafe_code)` we must take these from vetted crates (bumpalo, slotmap/generational-box) rather than hand-roll them, and we should turn the existing counting allocator into a CI allocation budget.

### Cited Findings
- GPUI allocates every element of a frame into a thread-local bump `Arena` of 1 MiB chunks: `pub(crate) static ELEMENT_ARENA: RefCell<Arena> = RefCell::new(Arena::new(1024 * 1024));` — `references/zed/crates/gpui/src/window.rs:338`; elements are placed there at `element.rs:671` (`with_element_arena(|arena| arena.alloc(|| Drawable::new(element)))`).
- GPUI's `Arena` has `begin_scope`/`end_scope`/`clear`/`alloc<T>` returning an `ArenaBox<T>` and runs destructors via a stored `drop: unsafe fn(*mut u8)` per element; it guards stale boxes with a `valid: Rc<Cell<bool>>` flag — `references/zed/crates/gpui/src/arena.rs:12-30,81-161,218`. The file contains 12 `unsafe` sites (grep count), i.e. a hand-rolled frame arena is not writable under our `forbid(unsafe_code)`.
- Ladybird's Rust LibWeb stores render state as `CowColumn`s: "keeps its rows in fixed-size chunks behind `Arc`s ... Publishing shares the spine, so a `ColumnSnapshot` costs one reference count however large the rows are ... A write copies the spine, the row's group and the row's chunk only where a snapshot still shares them" and "a write that leaves a row as it was never copies a chunk" — `references/ladybird/Libraries/LibWeb/Rust/src/cow_column.rs:1-16`. Chunks are cache-line aligned "so rows do not share a line with the reference counts or with another chunk" (same file, following doc comment).
- Ladybird's `fork.rs`: "A fork is a copy of the render state as one frame left it, for the render clock to hover and present on while the host goes on writing its own ... A `ForkReset` part, such as a cache ... starts the fork empty." — `references/ladybird/Libraries/LibWeb/Rust/src/fork.rs:1-5`.
- Ladybird counts memory per owner deterministically: "A count is what the structure asked the allocator for: a vector's capacity, a hash table's buckets ... so a count is the same on every allocator and every run of the same document. An allocation several owners hold, as an `Arc` is, is counted once" — `references/ladybird/Libraries/LibWeb/Rust/src/heap_size.rs:1-8`.
- Ladybird's Rust crate depends on `smallvec` with `const_generics`+`union` features and `rayon` — `references/ladybird/Libraries/LibWeb/Rust/Cargo.toml:27,30`.
- Dioxus `generational-box` (the storage behind Dioxus signals) has `UnsyncStorage` and `SyncStorage` variants and uses `unsafe impl Send/Sync for GenerationalBoxId` — `references/dioxus/packages/generational-box/src/lib.rs:15,31-33`.
- GPUI's Criterion bench macro installs a `CountingAllocator` as the global allocator "so reports include heap allocations per iteration" and can count retired instructions/cycles via `BENCH_MEASUREMENT=instructions|foreground-instructions|wall-time` — `references/zed/crates/gpui/src/bench.rs:1-14,35-58`.
- dhat-rs has a "heap usage testing" mode (`Profiler::builder().testing().build()`, `HeapStats::get()` exposing `total_blocks/total_bytes/max_blocks/max_bytes/curr_*`, `dhat::assert!`) that writes a heap profile on failure; it requires `#[global_allocator] static ALLOC: dhat::Alloc`, is slow, should be run in release, is fragile under the parallel test runner (one heap test per integration-test file, or `--test-threads=1`), and release builds may optimize away allocations — [dhat docs](https://docs.rs/dhat/latest/dhat/).

### Inferences
- Allocation budgets: we already have the counting allocator and per-frame p50 counts; the missing piece is a gate. Recommend a `tests/alloc_budget.rs` (one test per file, per dhat's caveat) that runs a `Scenario` headless, settles, and asserts steady-frame allocations ≤ a checked-in budget (e.g. start at today's 36k for the 1,366-node docs page and ratchet down), plus `dhat` only as the diagnosis tool when the gate trips. Instruction counts (GPUI's `BENCH_MEASUREMENT=instructions`) are far less noisy than wall time in CI; on Linux CI use `perf_event`/iai-callgrind-style counting (prior knowledge, not re-verified).
- `forbid(unsafe_code)` conflict: `forbid` cannot be relaxed with `#[expect]`, so a per-frame arena must come from a dependency: `bumpalo` (bump allocator; note `bumpalo` does not run `Drop` for values allocated with `alloc` — only `bumpalo::boxed::Box` does — so transient frame data should be `Copy`/POD or use bumpalo collections; prior knowledge) or the simpler "reuse Vecs across frames" pattern (clear-not-drop `Vec`s owned by the pipeline), which needs no unsafe at all and gets most of the win. Given 443 MB/frame on the 60k table, retained buffers (`Vec::clear()` keeping capacity) for layout/scene/display lists are likely the first, unsafe-free step.
- Handles: for the arena reactive graph, `slotmap` (`SlotMap`/`SecondaryMap`/`SparseSecondaryMap`, `KeyData` u32 index + u32 version) or `thunderdome` give Copy generational keys with no unsafe in our code (prior knowledge). `generational-box` is designed for exactly "Copy signal handles owned by a scope" and offers sync/unsync storage, but adds its own leak/borrow-tracking semantics; worth comparing against a plain `SlotMap<NodeKey, Node>` owned by a `Runtime`.
- Ladybird's design points at a struct-of-arrays layout for the retained element/layout tree (style column, layout column, paint column keyed by node index) rather than `Vec<Node{...}>`; this pairs naturally with interning `NodePath → u32` and makes "publish frame to render thread" an `Arc` clone. This is a later-stage optimization than buffer reuse and component-level skipping.
- Interning: map `NodePath` (today a path string/vec) to a dense `u32` NodeId at build time, keep `NodePath` only for devtools output (`@0/1/k3`). Small strings: `SharedString`-style `Arc<str>`/`&'static str` enum (GPUI uses `SharedString`, imported in `references/zed/crates/gpui/src/profiler.rs:32`) or `compact_str`/`smol_str` for labels (prior knowledge).
- Deterministic memory reports per owner (Ladybird `heap_size.rs`) would be a natural `devtools` command ("memory by owner: text cache, image cache, layout, scene") — complementary to the process-wide counter we have.

### Gaps
- Did not inspect Bevy ECS table/sparse-set storage or Masonry's widget arena in this session (Masonry/Xilem not checked out; docs.rs `masonry::testing` URL returned 404).
- No measured numbers found comparing bumpalo vs Vec-reuse for GUI frame data.

## Threading: what runs off the UI thread; Send/Sync implications

### Takeaway
Production engines keep a single "foreground" thread that must never block and push everything else (I/O, decode, search, style/layout of large trees, display-list recording) to background executors or dedicated stage threads, handing results back as owned data. Our `Rc/RefCell` signals are fine as long as only owned, `Send` snapshots cross threads; the render/paint thread needs an immutable published frame (Ladybird's CowColumn/fork, GPUI's scene) rather than shared signals.

### Cited Findings
- GPUI has a `ForegroundExecutor` (main thread) and `BackgroundExecutor` (GCD global queue on macOS); "Zed uses thin wrappers around GCD and crates such as `async_task`"; "The main thread should never, ever block"; "if it's quick, you can do it on the main thread" — [Zed blog: Zed Decoded, async Rust](https://zed.dev/blog/zed-decoded-async-rust).
- GPUI now routes executors through a `scheduler` crate: `PlatformScheduler` is "A production implementation of [`Scheduler`] that wraps a [`PlatformDispatcher`] ... use the scheduler crate's executor types with the platform's native dispatch mechanisms (e.g., Grand Central Dispatch on macOS)" — `references/zed/crates/gpui/src/platform_scheduler.rs:23-27`.
- Ladybird runs a Render thread and a Paint thread per process: "the Render thread, which runs the jobs on every document's render state that the host does not run itself, and the Paint thread, which records display lists from the frames the render states publish"; `StageThread::run` (may borrow from the host's frame), `submit` (owns its inputs; host collects from `InFlight`), `post` (fire-and-forget); "Nothing spins or polls" — `references/ladybird/Libraries/LibWeb/Rust/src/stage_thread.rs:1-14`.
- Ladybird's paint stage enforces ordering by capability: only jobs handed to the Paint thread are lent a `Presenting` token, "so frames reach the compositor in the order their jobs were handed out, and code that runs anywhere else cannot present a frame" — `references/ladybird/Libraries/LibWeb/Rust/src/paint_stage.rs:1-5`.
- Ladybird parallelizes style and layout passes on a shared pool: threads default to "three of every four logical processors" with a cap because "Beyond this many, passes over a thousand elements take no less time, while each thread more faults in pages of its own and keeps a stack and an allocator heap" — `references/ladybird/Libraries/LibWeb/Rust/src/style_layout_pool.rs:1-12`; `rayon = "1.12"` in `Cargo.toml:27`.
- GPUI journals all foreground work (task polls, actions, input dispatch, draws, presentation) into a bounded ring and a `HangDetector` reports "any single piece of foreground work ... that blocked the foreground thread for at least a threshold duration" and intervals whose total spend reached the frame budget — `references/zed/crates/gpui/src/profiler/hang.rs:1-11`, `profiler/journal.rs:1-13`.
- Dioxus `generational-box` exposes both `UnsyncStorage` and `SyncStorage` — `references/dioxus/packages/generational-box/src/lib.rs:15`; Leptos `reactive_graph` has a `send_wrapper_ext.rs` module (a `SendWrapper` for non-Send values in a Send-required graph) — `references/leptos/reactive_graph/src/` listing.

### Inferences
- Off-thread candidates, in order of payoff for us: (1) image decode and SVG/icon rasterization (pure, owned input → owned output; deliver via the existing `mailbox`); (2) text shaping of large/new strings with a cache keyed by (text, font, size) — cosmic-text/parley `FontSystem` is `Send` but needs `&mut`, so shard per thread or use a dedicated shaping worker (prior knowledge); (3) GPU submission/present on a render thread fed an immutable `Scene` snapshot; (4) only later, rayon over independent subtrees in layout (Ladybird shows a measured diminishing return beyond ~¾ of cores and that it pays off for passes over ~1000+ elements).
- Keep signals `!Send` (`Rc`) on the UI thread — this is what GPUI does (entities live on the foreground thread; only `Task` results cross) and avoids atomic refcounts in the hot reactive path. Provide a `spawn_background(fut) -> Task<T>` whose result is written into a signal on the UI thread (the Dioxus/Leptos "resource" shape). Conflict to flag: if the arena graph is later made `Sync` "just in case", every read pays atomics/locks; decide explicitly and document it in an ADR.
- For a render thread, the published frame must be immutable and cheap to hand over (Ladybird: `Arc`-shared CowColumns; GPUI: a `Scene` built then presented). Our `scene.rs` + `gpu/` should be shaped so `Scene: Send` with no `Rc` inside.
- Adopt a hang/jank journal (GPUI style) inside devtools: record every UI-thread work item with duration and attribute dropped frames — we already have frame reports, but not per-task attribution.

### Gaps
- Did not verify current cosmic-text/parley thread-safety APIs or Leptos/Dioxus resource internals in this session.
- No primary data found on rayon-parallel Taffy layout speedups for GUI-sized trees.

## Testing: determinism, snapshots, pixels, property/fuzz, differential vs browser

### Takeaway
The strongest practices are: a deterministic, seeded test scheduler with a fake clock (GPUI), seed-driven randomized tests reproducible with `SEED=`, randomized element trees for both tests and benchmarks (GPUI), browser-generated layout fixtures (Taffy via Chrome for Testing), and golden images with explicit tolerance via a pluggable comparator (Flutter). We have the scenario runner and verdict diff; we lack seeded randomization, layout-tree snapshots, and cold-vs-cached equality checks.

### Cited Findings
- GPUI's `TestDispatcher::new(seed)` builds a `TestScheduler` with `seed`, `randomize_order: true`, `allow_parking: false`, `timeout_ticks: 0..=1000`; it exposes `advance_clock`, `advance_clock_to_next_timer`, `simulate_random_delay` (`yield_random`), `tick(background_only)`, `run_until_parked`, `forbid_parking`, and `set_num_cpus` — `references/zed/crates/gpui/src/platform/test/dispatcher.rs:17-100`.
- GPUI seeds: "With `$SEED` set, runs `$SEED..$SEED + iterations` ... Otherwise runs `0..iterations` followed by `explicit_seeds` ... `$ITERATIONS` overrides `iterations`. Tests and benchmarks share this so that one `SEED` reproduces either." — `references/zed/crates/gpui/src/seeds.rs:3-10`.
- GPUI has "A seeded, mutable element tree for benchmarks and tests of GPUI rendering" with topologies (flat, deep chain, random parents, one deep branch) — `references/zed/crates/gpui/src/randomized_element_tree.rs:1-40` (2,058 lines); gated behind `bench-support` / `test-support` features — `references/zed/crates/gpui/Cargo.toml:22,33`.
- Taffy fixtures: each test is an HTML file in `test_fixtures/`; `just gentest` renders it in Chrome via ChromeDriver and writes a Rust test asserting Taffy matches; `scripts/getchrome` downloads a matching Chrome for Testing + ChromeDriver; fixtures prefixed `x` are disabled; benchmarks are generated from the same fixtures — [Taffy CONTRIBUTING.md](https://github.com/DioxusLabs/taffy/blob/main/CONTRIBUTING.md); scripts present at `references/taffy/scripts/{gentest,getchrome,diff-test-fixtures-with-yoga.sh}`.
- Flutter: `goldenFileComparator` is the global hook behind `matchesGoldenFile`; projects may install a comparator with tolerance (docs example uses 0.01); the comparator runs in `runAsync`, outside fake async — [flutter_test goldens.dart](https://flutter.googlesource.com/mirrors/flutter/+/HEAD/packages/flutter_test/lib/src/goldens.dart). The default comparator demands perfect matches; tolerance comparators are third-party (e.g. `golden_delicious`, `--dart-define=golden_tolerance`) — [golden_delicious](https://pub.dev/documentation/golden_delicious/latest/).
- Dioxus ships a `fuzz` package and `playwright-tests` in-tree — `references/dioxus/packages/` listing.

### Inferences
- Deterministic replay: our `Scenario` already makes "time pass only when told to" (`devtools.rs:8-9`). Add (a) a recorder that logs input events + labeled signal writes + clock advances from an attached session into a script the headless `Session::run_script` replays, and (b) a seeded randomized scheduler for the mailbox/background tasks (GPUI's `randomize_order` + `SEED`/`ITERATIONS` env) so async ordering bugs reproduce. One `SEED` should reproduce both a failing test and a bench (GPUI's rule).
- Reactive-graph property tests: generate random DAGs of signals/computeds/effects plus random write/batch sequences (proptest or a seeded `StdRng` like GPUI), and check AGENTS.md invariants as oracles: each effect runs ≤1 time per batch, never observes mixed versions (glitch-free), equal writes trigger nothing, order equals subscription order. A naive "recompute everything" model is a free differential oracle. `cargo fuzz` on the same generator finds panics, though our lints already deny panics in non-test code.
- Cache-correctness: for every scenario step, compare incremental layout/scene against a cold rebuild of the same state (layout tree equality, scene equality). This is the single most valuable test once component-level skipping lands (AGENTS.md rendering item 2); it turns every existing scenario into a cache test.
- Snapshot testing: dump the layout tree / accessibility tree / scene as the plain-text form devtools already prints and snapshot it with `insta` (`cargo insta review` workflow; prior knowledge) — text snapshots are reviewable in diffs, unlike PNGs.
- Pixel tests across renderers: keep the verdict vs shadcn web, and add GPU-vs-CPU(tiny-skia) diffs with a per-pixel/percentage tolerance like Flutter's comparator; pin fonts and disable subpixel AA in tests to reduce flake.
- Differential layout vs Chrome: copy Taffy's gentest approach for our style → layout path: render shadcn component HTML in Chrome for Testing, extract boxes, compare to our layout tree with a px tolerance — this generalizes the current screenshot verdict into exact, per-node assertions.
- Mutation testing (`cargo-mutants`) is cheap to run periodically on `reactive.rs`/`computed.rs` to find untested branches (prior knowledge; not verified this session).

### Gaps
- Did not read Compose test rules / semantics-tree testing or Flutter `WidgetTester`/`fake_async` docs in depth (only the golden comparator).
- No sources fetched on insta, proptest, cargo-fuzz, cargo-mutants specifics this session.

## Devtools and profiling

### Takeaway
Use `tracing` spans as the single instrumentation vocabulary and route them to Tracy (deep, remote, nanosecond) or puffin (lightweight, in-app flamegraph) behind feature flags; add an in-scene frame-time overlay that bypasses layout (GPUI), a hang journal, and visual "repaint/rebuild flashing" plus rebuild counters (Flutter) driven by our reactive graph.

### Cited Findings
- Bevy exposes Tracy via cargo features `trace_tracy` and `trace_tracy_memory` (`tracing-tracy 0.12`, `tracy-client 0.19`) — `references/bevy/Cargo.toml:471,474`, `references/bevy/crates/bevy_log/Cargo.toml:13,33-35`; Bevy also has `bevy_diagnostic`, `bevy_dev_tools`, and `bevy_remote` crates — `references/bevy/crates/` listing.
- tracy-client: "nanosecond precision, ability to profile remotely and a full-featured graphical interface"; Tracy versions must match across crates (version table in docs) — [tracy-client docs](https://docs.rs/crate/tracy-client/0.18.4). puffin is "a lightweight instrumentation profiler" and `puffin_egui` shows profiles "with only one line of code"; requires `GlobalProfiler::lock().new_frame()` per frame — [puffin README](https://docs.rs/crate/puffin/latest/source/README.md), [puffin_egui README](https://docs.rs/crate/puffin_egui/latest/source/README.md). The `profiling` crate is "a very thin abstraction over instrumented profiling crates like puffin, optick, tracy, and superluminal-perf" — [profiling](https://docs.rs/crate/profiling/latest).
- GPUI debug overlay: "paints frame-time statistics directly into the scene, bypassing layout, text, and view invalidation entirely (to avoid infinitely triggering new frames)", cycling Hidden → FrameTime → Detailed — `references/zed/crates/gpui/src/debug_overlay.rs:1-3,21-22`. GPUI's profiler (2,226 lines) uses `hdrhistogram` behind a `profiler` feature — `references/zed/crates/gpui/src/profiler.rs:4`, `Cargo.toml:49`. Zed also has its own `ztracing`/`ztracing_macro` workspace crates — `references/zed/Cargo.toml:257-258,531-532`.
- Flutter: `debugRepaintRainbowEnabled` "to help visually monitor render tree repaints in a running app" and `debugProfilePaintsEnabled` to show repaints in the DevTools timeline — [RepaintBoundary API docs](https://api.flutter.dev/flutter/widgets/RepaintBoundary-class.html); DevTools inspector "Highlight repaints" — [Flutter inspector docs](https://docs.flutter.dev/tools/devtools/inspector.md); an option to "track widget rebuilds and repaints from the Flutter inspector" landed in Flutter commit #23534 — [flutter commit](https://flutter.googlesource.com/mirrors/flutter/+/10bcddcc5cc658e44ecdf929335ae58cf8aec825%5E%21).

### Inferences
- We already have the hardest part (a text command protocol over a socket). Add: `tracing` spans around build/layout/paint/present and per-component render (feature `trace`), with `tracing-tracy` and puffin as optional subscribers; keep the existing bench p50/p95 as the CI number.
- "Why did this re-render": since every effect/computed run is triggered by specific signal writes, record (writer label, write site via `#[track_caller]`, dependents dirtied, components rebuilt) per frame and expose a `why <node>` devtools command; this is the equivalent of Vue devtools' render-trigger events and Solid devtools' graph view. Requires the arena graph to keep debug labels (feature-gated) per node.
- Overdraw/damage: once damage tracking exists, a "paint flashing" mode that tints rebuilt/relaid/repainted rects with rotating colors (Flutter rainbow) is cheap to draw in the scene, bypassing layout like GPUI's overlay. Keep rebuild vs repaint counts separate.
- Graph visualizer: export the reactive graph as DOT/JSON from devtools; avoid building a GUI for it until needed.

### Gaps
- Did not fetch Vue devtools / Solid devtools / Chrome paint-flashing primary docs; Flutter "track widget build counts" exists per the commit title but exact current DevTools UI not verified.

## Hot reload

### Takeaway
Dioxus `subsecond` binary patching is real and already integrated by GPUI behind a `hot-reload` feature, but it patches only the tip crate, cannot change struct layouts without "re-instancing", resets tip-crate thread-locals, and needs `unsafe` to apply patches plus the `dx` CLI — feasible for us only as an opt-in dev feature in a crate outside the `forbid(unsafe_code)` lint, with function-level hot points at component render.

### Cited Findings
- subsecond "works by detouring function calls through a jump table"; "Patching pointers is wildly unsafe"; run with `dx serve --hotpatch` — `references/dioxus/packages/subsecond/subsecond/src/lib.rs:37-53`.
- Limits: "only patches the 'tip' crate - ie the crate in which your `main.rs` is located" (lib.rs:69); new globals' "destructors will never be called"; renamed globals are new globals (lib.rs:79-82); "thread-locals in the 'tip' crate ... will seemingly reset to their initial value on new patches ... Sufficiently complex setups might crash or even segfault" (lib.rs:88-91); "does not support hot-reloading of structs ... If layout or alignment change ... the program will crash", mitigated by framework "re-instancing"; "Dioxus and Bevy circumvent this issue by using the TypeID of structs passed to hot functions" (lib.rs:96-115). Platform support lists all major platforms incl. wasm32 (lib.rs:195-202).
- When a hot function is running during reload, subsecond "will rewind the stack to the 'cleanest' entrypoint"; framework authors place their own hot entry points — [subsecond README](https://github.com/DioxusLabs/dioxus/tree/main/packages/subsecond).
- GPUI integrates subsecond: feature `hot-reload = ["dep:async-tungstenite","dep:dioxus-cli-config","dep:dioxus-devtools-types","dep:smol","dep:subsecond"]` — `references/zed/crates/gpui/Cargo.toml:51-56`; it resolves `subsecond::aslr_reference()` on the foreground thread and applies patches "between foreground updates [to avoid] replacing code during a render" via `unsafe { subsecond::apply_patch(table) }` — `references/zed/crates/gpui/src/hot_reload.rs:32-48`.
- Dioxus also has a separate RSX-template hot reload (`rsx-hotreload`) and `devtools`/`devtools-types` packages — `references/dioxus/packages/` listing.

### Inferences
- Conflict with our lints: `apply_patch` is `unsafe`, and `forbid(unsafe_code)` cannot be locally overridden. Put the integration in a small `gui-hotreload` crate that does not inherit `[lints] workspace = true` (or overrides `unsafe_code = "deny"` + one `#[expect]`), enabled only by a dev feature; never in release builds.
- Thread-locals reset in the tip crate is a direct hazard for us: our reactive runtime and mailbox use thread-locals (`crates/gui/src/mailbox.rs:62-65`). Since `gui` is a dependency, not the tip crate, its thread-locals are not patched — but app-level thread-locals would be. Hot points should be at "re-run the root render with the existing signal arena", so state survives and only render code changes; struct changes force a restart.
- Cheaper alternatives with higher reliability: (1) hot-reload of theme/tokens/style data (shadcn CSS variables as a watched file) — no code patching; (2) fast incremental builds (`debug = "line-tables-only"` already set; cranelift backend / mold or the macOS default linker improvements — prior knowledge, not verified). Slint live preview and Makepad live design both rely on an interpreted DSL, which we do not have (not verified this session).

### Gaps
- Did not verify Slint live-preview or Makepad live-design internals or hot-lib-reloader limitations in this session.

## API stability / ergonomics: compile time, dyn boundaries, feature gates, macros vs builders

### Takeaway
Reference frameworks keep heavy or dev-only machinery behind cargo features (GPUI: `test-support`, `bench-support`, `profiler`, `hot-reload`; Bevy: `trace_tracy*`) and expose test/bench helpers from the framework crate itself so apps reuse them; we should do the same and keep builder-style APIs (as GPUI does) over proc macros for compile time.

### Cited Findings
- GPUI feature gates: `test-support` (line 22), `bench-support = ["profiler", "dep:criterion", "dep:bench_metrics"]` (line 33), `profiler = ["dep:hdrhistogram"]` (line 49), `hot-reload` (line 51) — `references/zed/crates/gpui/Cargo.toml`. The randomized tree notes its action is unregistered so builds "that enable `bench-support` through feature unification (such as the workspace's tests) don't gain an action namespace" — `references/zed/crates/gpui/src/randomized_element_tree.rs:15-17`.
- Bevy gates Tracy behind `trace_tracy`/`trace_tracy_memory` — `references/bevy/Cargo.toml:471,474`.
- GPUI uses a builder API (`FluentBuilder`, `Styled`) — imported at `references/zed/crates/gpui/src/element.rs:39`; files `styled.rs`, `style.rs` in `references/zed/crates/gpui/src/`.

### Inferences
- Gate `devtools` socket, `trace`, `hot-reload`, `test-support` (seeded scheduler, randomized trees, golden comparator) behind features of `gui`; keep the default build lean for app compile times.
- Use `dyn` at component boundaries (one vtable call per component, not per element) to cut monomorphization; keep generics inside leaf hot loops. Builders compile faster and are debuggable with plain tools; a macro can be added later as sugar over the builder (prior knowledge; no measured data found this session).

### Gaps
- No primary measurements found comparing compile times of macro (rsx!/view!) vs builder APIs.

## Conflicts with our current plan (summary for the report writer)
- `forbid(unsafe_code)` vs frame arenas and hot patching: GPUI's arena (`arena.rs`, 12 unsafe sites) and subsecond (`apply_patch` is unsafe) cannot live in our crates; use dependencies (bumpalo/slotmap) and an exempt dev-only crate.
- Thread-local runtime vs hot reload: subsecond resets tip-crate thread-locals (lib.rs:88-91); keep runtime state in `gui`, not in app crates.
- Rc signals vs render thread: fine if only immutable `Send` scene snapshots cross threads (Ladybird fork/CowColumn, GPUI foreground/background split); do not make the graph `Sync`.
- Counting allocator is process-wide (`heap.rs:10`): once background threads exist, per-frame UI allocation counts will include worker allocations; add per-thread counters or attribute by thread before gating CI on them.
