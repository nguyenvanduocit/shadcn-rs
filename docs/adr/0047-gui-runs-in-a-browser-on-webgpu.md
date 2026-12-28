# ADR-0047: gui runs in a browser on WebGPU

Status: proposed 2026-12-07 (architect, issue WEB, D250). Not yet built. **Parked until after RELEASE** (D115): the
product-manager decides when SPIKE-WEB starts and whether the goal is a docs showcase or apps on the web. Consult
performance-dx-lead before acceptance on the size, first-frame and input-latency budgets, and on the step split,
which touches the UI and render hot paths. Evidence base: [research note](../research-2026-12-07-web-wasm.md).

## Context

gpui-kit.com runs GPUI's real components in the browser as WASM on a canvas. The user asked whether `gui` can do the
same. The user-visible goal is that a docs page's demo is the real component, live in an iframe, rather than a
recorded WebP (`site/build.mjs:135-160`). Later, if the PM chooses it, an app built on `gui` runs on the web.

`gui` does not compile for `wasm32-unknown-unknown` today in any way that runs. The note lists 21 blockers with
file:line. The ones that shape the design, checked against the tree on 2026-12-07:

- **Threads that block.** There are three threads (`window.rs:1202,1292,1313`, `ui_loop` at `:594`). The render
  thread waits on its queue (`compositor/thread.rs:687` `recv_timeout`) and on vsync (`:1428` `wait_vsync`, a
  `Condvar` in `gui-display/src/ticks.rs:327`). `run` never returns (`window.rs:1439`, `app.rs:2322`). A browser's
  main thread must never block.
- **Async GPU setup.** The renderer uses `pollster::block_on` on the adapter and device (`gpu/mod.rs:150,810,923,976,
  1070`) and `poll(wait_indefinitely)` for readback (`:959,1808,1833`). On WebGPU, `PollType::Wait` returns
  `CantWait` (`references/wgpu/wgpu/src/backend/webgpu.rs:2919-2926`). The backend set is hard-coded to
  `VULKAN | METAL | DX12` (`gpu/mod.rs:2014`).
- **The layout pool aborts.** If no thread can be built, `pool()` ends in `process::abort()`
  (`layout/engine/mod.rs:405-420`). The serial "here" path already exists (`:160-166`).
- **Time and entropy.** `Instant::now` and `SystemTime::now` panic on this target (`clock.rs:106,392,429`). The
  fresh seed comes from `RandomState::new()` (`random.rs:95-100`), which has no entropy there.
- **Panics.** The failure-class invariant "a panic in app code leaves the engine correct" rests on `catch_unwind`
  (`engine/turn.rs:800-813` and more than a hundred other sites). ADR-0028's check also assumes unwinding ("none of
  it under `panic = "abort"`"). `wasm32-unknown-unknown` defaults to `panic=abort`.
- **Clipboard, fonts, files.** `arboard` has no web backend (`clipboard.rs:35,47`). fontique finds no system fonts
  (`text/fonts.rs:215-220`). Field reports and devtools use files and Unix sockets.

Owner: gui (platform driver, clock, GPU setup, layout scheduling, accessibility), with gui-display (the display
backend). Target workload: one shadcn demo per iframe (Button, then Select for layers, keys and IME) at display rate
on Chrome WebGPU. Later, every docs page. A million-row list on the web is in scope for the design but not for the
spike.

## Decision

1. **WebGPU only, no GL fallback.** The renderer requires compute, indirect dispatch and storage atomics
   (`gpu/contract.rs`, `path_compute.wgsl`, ADR-0016, ADR-0017, ADR-0018). WebGL2 has none of them, so a GL path
   would be a second renderer, which the simplest-mechanism principle rejects. wgpu's WebGPU backend reports the full
   downlevel set (`webgpu.rs:1881-1884`), so `contract::REQUIRED_DOWNLEVEL` passes unchanged. The optional features
   map to browser features (`dual-source-blending`, `timestamp-query`). `BROWSER_WEBGPU` is the only backend on wasm.
   A browser without WebGPU gets the static WebP poster the site serves today.
2. **One thread on the web (mode A).** The platform, render and UI steps run on the main thread from one pump,
   driven by rAF and DOM events.
   - The UI loop (`ui_loop`) and `RenderThread::run` are split into `step(now) -> NextWake` functions. Natively a
     thread loop becomes a thin driver around the same step, so native behaviour does not change. This split is
     target-neutral engine work, and it is also the first half of mode B.
   - The pump keeps ADR-0033's order: the platform hands input to the render step, which applies wheels and hands
     UI-bound input on with what it scrolled; then the UI step runs; then the render step presents. There is one
     queue and one producer, as natively.
   - Layout islands and `View::batch` (ADR-0039) run serially on the caller through the existing "here" path.
   - `gui::spawn` runs its job from `wasm_bindgen_futures::spawn_local` after the frame, through the same answer and
     cancel path. A long synchronous job blocks the page, and is reported as a slow task naming its site. Component
     code does not change, because the ADR-0028 lint already routes it through `gui::spawn`.
   - The rAF loop is requested only when something is due, so a steady page schedules nothing and redraws nothing.
     A hidden tab gets no rAF, which is our idle.

   **What holds on web, from ADR-0014, 0015 and 0039:**
   - layout results, because 0014 and 0039 already promise bit-identical results and identical per-node work on
     every schedule, one thread included;
   - one-pass layout, the cache and its counters;
   - the `BeginMainFrame` / `Commit` protocol as data;
   - compositor-only frames when the UI has nothing to do;
   - input order and the input log (ADR-0033);
   - frame latency 1 (input taken in a rAF is presented on the next vsync);
   - device-loss rebuild from the UI's `Arc`s.

   **What is relaxed on web:**
   - ADR-0015's core promise. A long UI step (a 30 ms layout) stalls scrolling, flings and compositor animations,
     because they share the thread.
   - ADR-0014's parallel speedup.
   - Display-priority threads. There are none to raise.
   - Presentation timing. See item 5.

   **Mode B (wasm threads: a UI worker, a render worker on an `OffscreenCanvas`, layout through
   `wasm-bindgen-rayon`) is the revisit path, not the plan.** It needs SharedArrayBuffer, COOP/COEP on the site and
   on every embedding page, and atomics through `-Zbuild-std`. It also adds a postMessage hop to every input. It is
   taken up only on the evidence under "Revisit when".
3. **Panics unwind on the web too. The invariant is not relaxed.** The web build uses `-C panic=unwind` with Wasm
   exception handling, built with `-Zbuild-std=std,panic_unwind` unless the toolchain ships an unwinding std for the
   target. Every browser with WebGPU also has Wasm exception handling, so this costs no browser coverage. An abort
   build may be used only to reach the spike's first frame. It never passes acceptance, and nothing ships with it.
   How we get an unwinding std is **spike question 1**. The deciding evidence is whether `shadcn-forge` (stable
   rustc 1.100.1, and D249 notes that `-Z` needs bootstrap there) can build std for wasm32 with `panic_unwind`, and
   what that costs in wasm size and frame time. If only a second toolchain can, the architect records that in a new
   ADR with the performance-dx-lead, as an exception to "one compiler for every machine" (D236, D237). Shipping
   abort-on-panic would need a new ADR that changes the failure-class invariant, and the user would decide it.
   A stack overflow is a trap on wasm and cannot be caught; this is the same as native, where it aborts.
4. **One `Instant` type, read through `gui::clock`.** `web_time::Instant` is `std::time::Instant` natively, because
   web-time re-exports std off the web (`web-time-1.1.0/src/lib.rs:140-144`). On the web it is backed by
   `performance.now()`. web-time is already in `Cargo.lock`. `gui::clock` re-exports it, and gui-display's `Stamp`
   uses the same type. `clippy.toml` in gui and gui-display bans `std::time::Instant` and `SystemTime::now`.
   Wall time comes from `Date.now()` through `gui::clock::wall_time`. Seeds come from `getrandom` with `wasm_js`
   (`crypto.getRandomValues`). Scripted clocks and replay never read the real clock, so replay stays bit-exact. The
   browser's coarsened resolution (100 µs, or 5 µs when isolated) is sub-visible, which makes it a NIT.
5. **rAF ticks are `Predicted` stamps.** The rAF `DOMHighResTimeStamp` is the begin time of the frame, aligned to
   vsync. It is not a presentation time, and wgpu has none on the web (`webgpu.rs:1899-1902`). The web display
   backend stamps each tick `Predicted` at `rAF time + one fitted interval`. The interval is fitted from rAF
   deltas, and the `Refresh` is marked as fitted. This keeps ADR-0029's rule that the render step takes a phase from
   the display and never a synthesized one, and it keeps ADR-0015's "time is the predicted present time". Ticks are
   pushed from the rAF task, and nobody waits on them.
6. **gui-display gets a web backend with no `unsafe`.** It is web-sys calls only:
   - one output, "the screen this document is on";
   - scale from `devicePixelRatio` and the ResizeObserver's `devicePixelContentBoxSize`, with the Safari fallback
     and the Firefox CSS-pixel check (below);
   - DPR changes watched with a re-armed `matchMedia(resolution)`;
   - gamut and HDR as booleans from `matchMedia`, so headroom is "unknown, HDR capable".

   HDR output (`rgba16float` with `toneMapping: extended`) is a later step.
   **No `#[wasm_bindgen]` attribute appears in any of our crates.** Its expansion emits
   `pub unsafe extern "C-unwind" fn` exports and `#[export_name]` (`wasm-bindgen-macro-support-0.2.130/src/
   codegen.rs:535-539,1452-1454`). Under the workspace's `forbid(unsafe_code)` these do not compile, and `forbid`
   cannot be lifted at a site. We reach JS only through web-sys, js-sys and `wasm_bindgen::closure::Closure`, whose
   `unsafe` stays inside those crates, as winit's and wgpu's does natively. The entry is a binary's plain
   `fn main()`, which wasm-bindgen should run as the start function (spike question 2 confirms this). Host-page messages (theme, demo selection) come in as
   DOM events or `postMessage`, read through closures, never as exported functions. If the spike finds an export
   that cannot be avoided, it lives in `gui-display` as one ADR-0029 site, with its count pinned in `tests/sites.rs`.
   ADR-0029's boundary does not grow.
7. **Fonts are embedded as natively, and fallbacks are fetched.** Inter and Geist Mono stay embedded. They are the
   same bytes as natively, so the raster is the same. Fallback faces (emoji, CJK, other scripts) are fetched from the
   site on demand by Unicode range, as uncompressed font files under brotli transfer encoding. That needs no WOFF2
   decoder dependency. Each face is pinned by content hash. A completed fetch is mail: it is logged and arrives at
   the same frame on replay, and the text re-shapes through the existing font-set invalidation. There is no
   Canvas 2D fallback, because it draws in the visitor's fonts, which replay and verdict cannot reproduce. Raster
   parameters (ADR-0019) are chosen from the browser's reported platform at start and logged with the session. LCD
   subpixel text is off on the web, because a canvas does not know the subpixel order.
8. **Input, IME and clipboard.**
   - Pointer, wheel and key events are stamped on arrival with the clock of item 4 and go into the same input log,
     with `KeyboardEvent.code` for physical identity and `.repeat` for repeats (D243 key-up pairing).
   - The IME target is one hidden editable element. When the a11y mirror is on, the IME target is the focused
     mirror input itself (Makepad's model). We keep gpui_web's coalesced writes of a context window.
   - In an iframe, nothing takes focus on load, and the soft keyboard rises only while a text field has focus.
   - Paste comes from the DOM `paste` event's `clipboardData`. It is synchronous inside the gesture, so it is logged
     and replays as today (`field::paste`). Copy uses the `copy` event inside a gesture, and otherwise
     `navigator.clipboard.writeText`, answered later through the existing `answered` callback.
9. **Accessibility is a hidden ARIA DOM mirror fed by ADR-0021 deltas.** We own the adapter in our tree: a module
   of gui's web driver that applies each AccessKit `TreeUpdate` to a transparent, pointer-events-none layer of real
   elements. Each element has a `role`, `aria-*` attributes and node bounds. The layer also has polite and
   assertive live regions. DOM focus is kept equal to `gui` focus, and DOM actions come back as `ActionRequest`s,
   which the input log already replays. It is shaped as an AccessKit adapter so it can be offered upstream later
   (AccessKit lists a web adapter as planned, `references/accesskit/README.md:45-47`), but that offer is not on the
   path. A web page cannot tell whether assistive technology listens, so the mirror is on by default. This amends
   ADR-0009/0021's "sent only while assistive technology listens" for the web target, and its per-frame cost is
   measured in WEB-A11Y.
10. **Packaging in `site/`.** The entry is a leaf binary crate, `crates/shadcn-web`, so its wasm-only dependencies and
    size settings stay out of shadcn. It reads `?demo=<page>/<Demo>` and calls `gui::web::start(canvas, setup)`, which
    returns. The build runs `cargo build --target wasm32-unknown-unknown --release`, then `wasm-bindgen --target web`
    (the CLI pinned to the lockfile's wasm-bindgen version, installed by `tools/setup-toolchain.sh`), then
    `wasm-opt -Oz`. `site/build.mjs` copies the output to `dist/gallery/`. A page's WebP becomes the poster of an
    "interactive" iframe that loads on demand. Mode A needs no COOP/COEP headers. The main-thread stack is set with
    `-C link-arg=-zstack-size=`. Its size comes from the deepest docs page's measured depth (spike question 5), not
    from `layout::STACK` (64 MiB, `layout/mod.rs:80`).

### The cfg boundary

Target cfgs sit on declarations only, in these places:

- **`crates/gui/src/sys.rs` (new).** This is the one seam. It holds thread and job spawn, `STACK`, the layout pool or
  the serial path, the clipboard, seed entropy, the wgpu backend set and the readback wait. Every other gui module
  calls `crate::sys` and has no target cfg.
- **`crates/gui/src/lib.rs`.** It declares `mod web` (the pump, the DOM input, IME and clipboard, the a11y mirror)
  and gates the native-only modules whole: the winit driver in `window`, the devtools socket, the field recorder,
  `priority`, `process` and `instructions`.
- **`crates/gui-display/src/lib.rs`.** Backend selection is already per OS (`:498-505`). It gains `web`.
- **`Cargo.toml` target tables.** web-sys, js-sys, wasm-bindgen, wasm-bindgen-futures, getrandom `wasm_js`, and
  jiff's `js` feature in primitives.

GPU setup becomes one `async` constructor. The native driver wraps it in `pollster::block_on`, and the web pump
awaits it before the first frame, so `gpu/` has no cfg. shadcn and primitives have no target cfg in code. A check
in the style of `tests/sites.rs` counts the `cfg(target_*)` lines per file and fails on any file outside this list.

## Peers, and where they break

- **gpui-kit / gpui_web** (`references/zed` HEAD, `crates/gpui_web`; `references/gpui-component/crates/story-web`).
  It has one document-owned canvas and one window (`gpui_web.rs:1-4`). It falls back to WebGL2
  (`platform.rs:230-290`). Rendering runs on the main thread, and workers do background work only
  (`dispatcher.rs:167-210`). Where it breaks:
  - main-thread spin locks with an unresolved "TODO-Wasm: Verify this lock-free protocol" (`dispatcher.rs:72-86`);
  - Firefox reporting `devicePixelContentBoxSize` in CSS pixels, so clicks land offset (gpui-component #3950,
    patched in JS at `story-web/www/src/main.js:96-131`);
  - a hidden input focused on open and on every pointerdown, which raises the phone keyboard and steals an
    embedding page's focus (`main.js:3-44`);
  - font subsets that break the moment a visitor types, covered by a Canvas 2D fallback in local fonts
    (`canvas_fallback.rs:17-27`);
  - a text system that panics without a bundled system font (`story-web/src/lib.rs:121-125`);
  - an 8 MiB stack forced by one story's render depth (`build-wasm.sh:24-58`);
  - no screen-reader support.

  We take its rAF-per-request loop, the synchronous render on resize (`window.rs:380-394`) and its DPR watch
  (`window.rs:499-523`). We decline the GL fallback, the subsets and the Canvas fallback.
- **winit web.** In 0.30, `run_app` throws so it never returns, and `spawn_app` is the fix
  (`references/winit/winit/src/changelog/v0.27.md:39`). On master it registers the app and returns
  (`winit-web/src/event_loop/mod.rs:86-89`). Its resize handling, with the Safari fallback, is the reference for
  ours (`winit-web/src/web_sys/resize_scaling.rs:135-170,227-240`). There is no vsync event on the web.
- **wgpu WebGPU backend.** It cannot wait (`webgpu.rs:2919-2926`) and has no presentation timestamp (`:1899-1902`).
  It assumes full downlevel support (`:1881-1884`). HDR is limited to an extended-sRGB or extended-P3 canvas, with
  no PQ or HLG (`:4580-4630`).
- **Makepad.** It has an a11y DOM mirror over "the same semantic tree and action wire format as native adapters"
  (`references/makepad/platform/src/os/web/a11y.js:1-3`), positioned on node bounds (`:199-204`), with live
  regions (`:41-47`), focus and actions routed back (`:304-386`), and the focused mirror input as the IME target
  (`:49-60`). We adopt this design, in Rust, driven by ADR-0021's deltas.
- **Bevy tasks.** On wasm32 the same `TaskPool` API runs `scope` inline and `spawn` on `spawn_local`
  (`references/bevy/crates/bevy_tasks/src/lib.rs:26-29,95-104`). That is the model for `sys` in mode A.
- **rayon-core 1.13.** Only the implicit global pool falls back to the current thread. A built pool errors
  (`rayon-core-1.13.0/src/lib.rs:22-35`), which in our code means an abort. This is why layout goes through `sys`.

## Alternatives

- **WebGL2 fallback or a second renderer.** It would buy browsers without WebGPU and cost a renderer with no compute
  paths, charts or exact path coverage. Rejected unless the PM names the audience it buys (spike question 6).
- **Mode B first.** It keeps ADR-0015 whole, but it forces cross-origin isolation on every embedding page, a nightly
  atomics build and an input hop, for a gain that no web workload has shown yet. Kept as the revisit path.
- **Render to the DOM** (HTML and CSS, as Leptos and Dioxus do). The browser would become the layout and paint
  engine, losing typed layout, replay, the cold check and our verdict. Rejected.
- **A CPU raster into a 2D canvas.** The CPU renderer is gone (ADR-0011), and compute paths have no CPU twin.
  Rejected.
- **Abort on panic.** It is simpler and smaller, but it breaks a stated invariant and ADR-0028. Rejected as a shipped
  mode (item 3).
- **The `emscripten` target.** Its unwinding is mature, but wgpu's WebGPU backend, web-sys and winit's web support
  all target `wasm32-unknown-unknown` with wasm-bindgen. Rejected.
- **Wait for AccessKit's web adapter.** It has been listed as planned with no code. Rejected. We build ours in the
  adapter's shape.

## What this amends on the web target

Native behaviour is unchanged by every item below.

- **ADR-0015.** For the web target, its three-thread schedule is replaced by mode A, with the guarantees listed in
  item 2. A UI stall stalls scroll and animation, there are no thread priorities, and time comes from rAF-predicted
  ticks.
- **ADR-0014 and ADR-0039.** Islands and batches run serially. The bit-identical and identical-work promises hold
  unchanged.
- **ADR-0016.** It gains a `BROWSER_WEBGPU` backend, and readback is asynchronous or absent (capture is devtools-
  and verdict-only). "No GL" holds.
- **ADR-0019.** There are no system fonts and no platform fallback, and fallback faces are fetched and pinned. The
  raster parameter set comes from the reported platform, and LCD is off.
- **ADR-0009 and ADR-0021.** Deltas are unchanged. A DOM mirror is a new adapter, and it is on without a
  listening signal.
- **ADR-0023.** There are no retired instructions and no thread CPU time on the web ("not measured"). Heap
  counting stays if `smelt-perf` compiles for the target (spike question 3).
- **ADR-0029.** It gains a web backend with zero `unsafe`. Its Open section gains "no headroom number in
  browsers". The boundary does not grow (item 6).
- **ADR-0040 and ADR-0010.** Field recording and devtools are off on the web. Field storage (OPFS) and devtools
  over `postMessage` are later tasks.
- **ADR-0028.** It is unchanged, because item 3 keeps unwinding.

## Acceptance for SPIKE-WEB (engine lane, cap 3)

- Button, then Select, renders on Chrome WebGPU in an iframe under `site/dist/gallery/`. The verdict diff against
  the native baseline on the same OS is within NIT.
- Keyboard, pointer, wheel and IME composition work. Loading the iframe takes no focus.
- A recorded web input log replays natively to the same frames, and `GUI_COLD_CHECK=1` passes on the demo's
  scenario.
- **The panic failure class holds on the web.** A handler that panics in the running demo leaves the engine
  correct, and the next input is handled. The build unwinds.
- `forbid(unsafe_code)` holds in every crate but gui-display. No `#[wasm_bindgen]` appears in our crates. The cfg
  check passes with only the files listed above.
- Wasm size (raw and brotli), first-frame time, frame time, and input-to-rAF latency (the event `timeStamp` to the
  rAF that consumed it) are recorded in a `docs/m10/` note, against the budgets the performance-dx-lead sets. The
  note proposes 4 MB brotli per demo and 1.5 s to the first frame on a cached load.
- Native is unchanged: `tools/release-check.sh` is clean, and `score.py --measure` counts do not rise.
- **First steps, before any port:** questions 1–3, the step split, `sys.rs`, the clock type, the async GPU
  constructor and the serial layout path.

## Open questions for the spike

1. **Unwinding std.** Can `shadcn-forge` build `wasm32-unknown-unknown` std with `panic_unwind`, and does Forge
   accept the target? If not, a second pinned toolchain needs a new ADR (item 3).
2. **wasm-bindgen entry.** Confirm that a binary's `fn main()` starts without any `#[wasm_bindgen]` in our code,
   and that `Closure` and web-sys cover every JS call we need.
3. **Crate compiles.** Do `gdt-cpus`, `cpu-time`, `memory-stats` and `smelt-perf` compile for wasm32? Crates that do
   not are gated out in `lib.rs`.
4. **The Predicted offset.** Is `rAF + one interval` the right forecast in Chrome? Check it with motion-phase
   fitting on a 120 Hz display.
5. **Stack.** What depth does the deepest docs page reach on the main thread, and what does that reservation cost in
   linear memory? If the cost is too high, layout recursion becomes iterative, which is its own engine task.
6. **Browser coverage.** What share of the site's visitors have WebGPU? That decides how central the WebP fallback
   stays.

## Staged plan

1. SPIKE-WEB (above).
2. WEB-A11Y (engine lane). The DOM mirror, with ADR-0021's consumer-equality check read back from headless Chrome.
   VoiceOver or NVDA reads the Select demo's roles, names and states, and focus follows.
3. WEB-GALLERY (port lane, cap 2). Every docs page is interactive, with fetched fallback fonts, theme sync with the
   host page, and size within budget.
4. WEB-THREADS (mode B), only on the evidence below.

## Revisit when

- **Mode B.** A field-data web app (D115) shows long UI frames during scroll, or the gallery's measured frames go
  over budget because a UI step shares the thread with scrolling. Also when browsers allow shared-memory workers
  without COOP/COEP.
- **Panic strategy.** Spike question 1 has no route to an unwinding std on an allowed toolchain.
- **No `#[wasm_bindgen]`.** An export turns out to be unavoidable. It then becomes an ADR-0029 site, or this ADR is
  superseded.
- **WebGPU only.** WebGPU coverage among visitors stays low and the PM names an audience that needs a GL path.
- **Predicted stamps.** wgpu or the browser gains presentation feedback (`Presented`).
- **Fonts.** Fetched fallback faces cost more first-paint time than the budget allows, which favours embedding a
  per-page subset beside the fetch.
