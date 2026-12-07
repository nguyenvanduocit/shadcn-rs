# gui in a browser: WASM on a canvas (parked, post-release)

Question (the user, 2026-12-07): gpui-kit.com renders its real GPUI components in the browser as WASM on a
canvas. Can `gui` do the same, how, and at what cost? This note is a plan to pick up after the release. It holds
no code. Citations to `references/zed/crates/gpui_web/...` point into the zed git tree at HEAD. That crate is
outside the sparse checkout, so read it with `git -C references/zed show HEAD:<path>`.

## Answer

Yes, but the first target is WebGPU only. A demo in an iframe is a medium task: about one engine-lane task for the
spike, then a gallery. A web mode that keeps all of ADR-0014/0015's guarantees is a large task.

- **Graphics port: small.** WebGPU covers everything the renderer requires. That is compute, indirect dispatch,
  storage atomics and `unpack2x16float`. Dual-source blending and timestamps are optional on our side.
- **WebGL2 is not possible.** gpui-kit falls back to WebGL2. We cannot, because path coverage and the data chunks run
  in compute shaders (ADR-0016). A browser without WebGPU gets a static preview, as the site serves today.
- **Threading: the real cost.** `gui` assumes three threads that block on channels and on vsync. The main thread of
  a browser must never block. The work turns each loop into a step function driven by rAF and DOM events.
- **Panics: a correctness gap.** The failure-class guarantee "a panic in app code leaves the engine correct" rests
  on `catch_unwind` (`crates/gui/src/engine/turn.rs:801-813`, about 100 sites in gui/primitives/shadcn). On
  `wasm32-unknown-unknown` the default is `panic=abort`, so one app panic kills the page. Keeping the guarantee
  needs nightly `-Zbuild-std` with `panic=unwind` and Wasm exception handling. Our pinned `shadcn-forge`
  toolchain may not allow that. It is the first thing to check (open question 1).
- **Accessibility: where we can do better than gpui-kit.** gpui-kit ships with no screen reader support. We already
  send AccessKit deltas (ADR-0021). A hidden DOM mirror of that tree gives the canvas real ARIA. Makepad does this
  (below), and AccessKit lists a web adapter as planned but has not built one.

## How gpui-kit does it

- The gallery crate is `cdylib` plus `rlib`. `gpui_web` is the crates.io package `gpui-pre-web`, pinned at
  `=0.3.14` in the checkout (`references/gpui-component/Cargo.toml:71`); the live site reports 0.3.15. The build
  runs `cargo rustc --target wasm32-unknown-unknown -- -C link-arg=-zstack-size=8388608` and then
  `wasm-bindgen --target web` (`references/gpui-component/crates/story-web/scripts/build-wasm.sh:24-58`). The
  8 MiB stack exists because "ButtonStory's large render tree needs more than wasm-ld's default 1 MiB". The
  toolchain is nightly (`story-web/rust-toolchain.toml`). Vite serves the result under `base: '/gallery/'`, and the
  dev server sends COOP/COEP (`story-web/www/vite.config.js:62-75`).
- **One window, one canvas.** "GPUI's browser platform uses one document-owned canvas and supports one top-level
  window" (`gpui_web/src/gpui_web.rs:1-4`). It tries WebGPU first and falls back to WebGL2 on a fresh canvas
  (`gpui_web/src/platform.rs:230-290`).
- **Threads.** The `multithreaded` feature, on by default, spawns `wasm_thread` workers for background tasks only
  (`gpui_web/Cargo.toml` features; `dispatcher.rs:180-210`). When there is no SharedArrayBuffer, Atomics or shared
  memory (`dispatcher.rs:13-34`), it "falls back to single-threaded dispatcher" (`dispatcher.rs:167-178`).
  Foreground work, rendering included, always runs on the main thread. Delayed work uses `setTimeout`, and idle
  work uses `requestIdleCallback`, with a macrotask fallback on Safari (`dispatcher.rs:333-375`). The authors'
  open doubts are left in the code: "TODO-Wasm: Verify this lock-free protocol", and spin-locks "because we can't
  acquire a lock on the main thread" (`dispatcher.rs:72-86`).
- **Frames.** One rAF closure per pending request (`gpui_web/src/window.rs:449-486`). On resize, the
  ResizeObserver callback renders synchronously "so the newly resized CSS canvas is never presented with its
  previous backing image stretched" (`window.rs:380-394`). Size comes from `devicePixelContentBoxSize` where it
  exists, which excludes Safari (`window.rs:488-497`, `686-700`). A DPR change is detected with a re-armed
  `matchMedia('(resolution: Ndppx)')` (`window.rs:499-523`).
- **Known bug.** Firefox can report `devicePixelContentBoxSize` in CSS pixels, so clicks land offset from what is
  drawn (gpui-component #3950). gpui-kit patches `ResizeObserverEntry.prototype` in JS
  (`story-web/www/src/main.js:96-131`).
- **Fonts.** Subsets of Inter, JetBrains Mono, IBM Plex Sans and Noto Sans SC are embedded with `include_bytes!`,
  holding only the glyphs the stories use (`story-web/src/lib.rs:111-130`, `story-web/fonts/`: subsets
  42–94 KB, sources up to 1.2 MB, made by `scripts/subset-fonts.py`). Missing glyphs (emoji, and CJK when opted
  in) are measured and rasterized with Canvas 2D in the visitor's local fonts (`CanvasFontFallback`,
  `gpui_web/src/canvas_fallback.rs:17-27`, `story-web/src/lib.rs:60-83`). Without a bundled
  `.SystemUIFont` "the text system panics" (`story-web/src/lib.rs:121-125`).
- **IME and keyboard.** A hidden editable element takes keys and composition. Newer `gpui_web` mirrors a 512-unit
  window of the document text into a hidden `<textarea>` so IMEs see context (`gpui_web/src/ime_mirror.rs:1-40`).
  gpui-kit's page has to fight it: on phones the element raises the soft keyboard, and in an iframe it steals the
  host page's focus. The JS marks it `readonly`/`inputmode=none` and blurs it (`story-web/www/src/main.js:3-44`).
- **Clipboard.** Async `navigator.clipboard.read()`, which is unavailable outside secure contexts
  (`gpui_web/src/platform.rs:616-640`).
- **Theme.** `set_theme` is exported to JS, and the host page's `dark` class is watched with a MutationObserver
  (`story-web/src/lib.rs:39-58`, `main.js:71-94`).

## Other peers

- **winit web.** In 0.30, `run_app` throws a JS exception so it never returns. The fix is `spawn_app` /
  `EventLoopExtWebSys::spawn` (`references/winit/winit/src/changelog/v0.27.md:39`). On winit master,
  `run_app` simply registers the app and returns (`winit-web/src/event_loop/mod.rs:86-89`;
  `v0.31.md:153`). Redraws are rAF (`winit-web/src/window.rs:125`). Size comes from a ResizeObserver with a
  `devicePixelContentBox` box and a Safari fallback (`winit-web/src/web_sys/resize_scaling.rs:135-170,227-240,278`).
  `ControlFlow::Poll/WaitUntil` map to the Scheduler API, `requestIdleCallback` or `setTimeout`
  (`winit-web/src/web_sys/schedule.rs:14-30`). There is no vsync event on web either.
- **wgpu WebGPU backend** (references at 30.0.0; we lock 30.0.2).
  - `PollType::Wait` returns `CantWait` (`references/wgpu/wgpu/src/backend/webgpu.rs:2919-2926`). A `map_async`
    completes only after control goes back to the browser.
  - There is no presentation timestamp: `INVALID_TIMESTAMP` (`webgpu.rs:1900-1902`).
  - Downlevel capabilities are the full set: "WebGPU is assumed to be fully compliant" (`webgpu.rs:1881-1884`).
    So `contract::REQUIRED_DOWNLEVEL` passes.
  - Features come from the browser's names (`webgpu.rs:779-789`), which include `dual-source-blending` and
    `timestamp-query` (`wgpu-types/src/features.rs:1392,1503`).
  - HDR: `SurfaceColorSpace::ExtendedSrgb`/`ExtendedDisplayP3` set canvas `toneMapping: extended`. That is the
    W3C HDR-canvas mechanism in Chrome 129+ (`webgpu.rs:4580-4630`). PQ/HLG and linear canvases are not
    representable.
- **Makepad: an a11y DOM mirror.** `references/makepad/platform/src/os/web/a11y.js` (470 lines) consumes "the same
  semantic tree and action wire format as native adapters" (`:1-3`).
  - It builds a transparent, pointer-events-none layer of real elements with `role`/`aria-*`
    (`:19-23`, `:141-197`), positioned on node bounds (`:199-204`).
  - It adds polite and assertive live regions (`:41-47`).
  - It routes DOM focus and actions back (`:304-386`).
  - When the mirror is on, the focused semantic text input is the IME element itself, so there is no separate
    hidden textarea (`:49-60`).
  - It has a self-check hook (`:24-26`).

  This is the design to adopt.
- **AccessKit.** It lists "web (for applications that render their own UI elements to a canvas)" under planned
  adapters (`references/accesskit/README.md:45-47`). On web, `accesskit_winit` compiles to its null adapter
  (`references/accesskit/adapters/winit/src/platform_impl/mod.rs:38`, `null.rs`).
- **Bevy tasks.** On wasm32, the same `TaskPool` API swaps to `single_threaded_task_pool`
  (`references/bevy/crates/bevy_tasks/src/lib.rs:26-29,95-104`). `scope` runs its tasks inline, and `spawn` goes
  to `wasm_bindgen_futures::spawn_local` (`single_threaded_task_pool.rs:30-33,111-200`). That is the model for
  layout islands in option A.
- **rayon-core 1.13.** When spawning a thread is unsupported, only the implicit global pool falls back to "the
  current thread" (`rayon-core-1.13.0/src/lib.rs:22-35`, `registry.rs:218-220`). A `ThreadPoolBuilder` pool
  returns an error instead. For us that means an abort (blockers table).

## Blockers in our crates

"Test only" sites are left out; they never build for wasm. Line numbers are as of 2026-12-07.

| Blocker | Where | Fix |
|---|---|---|
| `Instant::now` and `SystemTime::now` panic on wasm32-unknown-unknown | `gui/src/clock.rs:29,106,392,429`; `window.rs:380,671,691,694,716`; `access.rs:493,525`; `compositor/thread.rs:687,698`; `gui-display/src/ticks.rs:20,32-38,160`; `field.rs:21` | One `Instant` type re-exported by `gui::clock` (`web-time` on wasm, backed by `performance.now()`), used everywhere, including `gui_display::Stamp`. Wall time comes from `Date.now()`. Add a lint banning `std::time::Instant::now` outside clock. |
| UI and render threads, and blocking `recv_timeout` | `window.rs:1219-1330` (`spawn`, render and UI threads), `window.rs:594` `ui_loop`, `:716`; `compositor/thread.rs:915-1000` `run`, `:1428` `wait_vsync`, `:1065` | Threads option A or B, below. Both need the loops split into `step(now) -> NextWake`, with the thread loop on native as a thin driver. |
| Waiting on vsync (`Condvar`) | `gui-display/src/ticks.rs:1-20` (`Ticks::wait`) | A web backend whose ticks are rAF callbacks: push, never wait. |
| winit `run_app` never returns on web (it throws) | `window.rs:1439,1448,1474,1482`; `app.rs:2314` (`run -> !`) | A `gui::web::start(canvas, setup)` that returns. It uses `spawn_app` in 0.30, or `run_app` on 0.31. Our winit features list x11/wayland; the web backend is selected by target. |
| GPU backends hard-coded | `gpu/mod.rs:2014-2016` (`VULKAN \| METAL \| DX12`) | Add `BROWSER_WEBGPU` on wasm. Make an async instance, adapter and device. |
| `pollster::block_on` on adapter and device | `gpu/mod.rs:150,810,923,976,1070` | Async `GpuRenderer::new_web(canvas).await` from `spawn_local`, before the first frame. |
| Blocking readback (`map_async` + `poll(wait_indefinitely)` + `recv`) | `gpu/mod.rs:1805-1809` (capture), `window.rs:368-372` (devtools capture) | On web, deliver the capture through a callback a frame later. Capture is devtools- and verdict-only, so the web build can drop it at first. |
| Layout pool aborts: custom rayon pool build fails, then the 1-thread fallback fails, then `process::abort()` | `layout/engine/mod.rs:405-420`, `:157-168`, `:184-204` | Option A: `plan_parallel`/`parallel` run their chunks in order on the caller. The code already has the "here" path (`:160-166`), so put that behind `cfg`. Option B: a worker pool through `wasm-bindgen-rayon`. |
| 64 MiB stack for deep layout | `layout/mod.rs:80` `STACK`, `window.rs:1315` | On the main thread, `-C link-arg=-zstack-size=` at link time; it is linear memory reserved up front, and gpui-kit uses 8 MiB. Measure the depth the docs pages reach before picking a size. |
| `gui::spawn` (app background work) is a std thread | `port.rs:361-410` | Option A: run the job from `spawn_local` after the frame, through the same answer and cancel path. A long job is the app's fault and is logged as a slow task. Option B: a worker. The ADR-0028 lint already routes component code here, so callers do not change. |
| Mail wait | `mailbox.rs:552-554` (`Take::One` `recv_timeout`) | `try_recv` on web; the wake is a posted task. |
| Clipboard is synchronous arboard | `clipboard.rs:35,47`; dep `arboard` (no web backend) | Paste comes from the DOM `paste` event's `clipboardData`, synchronous inside the gesture, and is logged as input as today (`field::paste`). Copy uses the `copy` event or `navigator.clipboard.writeText` (async, needs a secure context), and the answer goes through the existing `answered` callback. |
| Font discovery | `text/fonts.rs:215-220` (`system_fonts: true`) | Compiles; fontique finds no system fonts on web. Inter and Geist Mono are already embedded (`text/fonts.rs:19-20`, 1.05 MB). Fonts below. |
| Field reports and devtools use files and Unix sockets | `field.rs:11-21,299,464`; `devtools.rs:2340,2365,2394` (`std::os::unix::net`) | `cfg(not(wasm))`. Devtools on web can be postMessage to the host page later. Field reports go to OPFS or are off (ADR-0040). |
| Thread priority, CPU time and memory stats | `priority.rs:64-89` (`gdt-cpus`, spawns a thread at `:89`), `process.rs:22-23` (`cpu-time`, `memory-stats`), `engine.rs:3255`, `engine/disposal_cost.rs:25` | `cfg` out; report "not measured". Web compile support of these crates is unverified, so the spike finds out. |
| Seed entropy | `random.rs:95-100` (`RandomState::new()`, which has no randomness on wasm32-unknown-unknown) | `getrandom` with `wasm_js` (`crypto.getRandomValues`). Replay seeds are unchanged. |
| `TimeZone::system()` | `primitives/src/date/mod.rs:52,351,362` (jiff) | jiff's `js` feature on wasm; otherwise it falls back to UTC. Wall "now" already comes from `gui::clock::wall_time`. |
| `catch_unwind` with `panic=abort` | about 100 sites; `engine/turn.rs:801` | Nightly `-Zbuild-std=std,panic_unwind -C panic=unwind` with Wasm exception handling. Otherwise the web build documents that a panic ends the page, which breaks a stated invariant. Architect call. |
| OS display boundary | `gui-display/src/lib.rs:498-505` (fallback `Unsupported`) | A web backend; it compiles today through the fallback. Design below. |
| `#[wasm_bindgen]` exports under `forbid(unsafe_code)` | `Cargo.toml:17` (workspace) | Check whether the macro's expansion trips `forbid`. If it does, the JS-facing exports live in `gui-display` (the one boundary crate, ADR-0029) or in a site-only crate outside the forbid set. |
| Forge toolchain and wasm target | `rust-toolchain.toml` (`shadcn-forge`, rustc 1.100.1) | Check that it has the `wasm32-unknown-unknown` std, and that Forge accepts the target, or that the web build may use a plain upstream toolchain. |

`gui-tls` needs nothing: `thread_local!` works on one thread and on wasm threads. In `shadcn` and `primitives`,
nothing beyond `jiff` and the size of the embedded data (below) blocks the build. Their clippy files already send
threads and files through `gui` (`crates/shadcn/clippy.toml:14-22`).

## GPU on WebGPU

Requirements of ours, and what WebGPU gives:

- **Required downlevel** (`gpu/contract.rs:198-200`): compute, indirect execution and `SHADER_F16_IN_F32`. All are
  core WebGPU.
- **Storage atomics** (`gpu/path_compute.wgsl:71,74`): core.
- **Compute shaders** in path passes and chunk kinds (`chunk/kinds/*.wgsl`): core.
- **Optional features** (`gpu/mod.rs:1068-1075`): `DUAL_SOURCE_BLENDING` (browser feature `dual-source-blending`)
  and `TIMESTAMP_QUERY` (`timestamp-query`, coarsened by browsers).
- **Limits:** `required_limits: adapter.limits()` (`gpu/mod.rs:1076`). That asks for exactly what the browser
  offers, which is valid.
- **Immediates/push constants:** `immediate_size: 0` (`gpu/mod.rs:1105`), so none are needed.
- **Formats** are Bgra8/Rgba8Unorm, R8Unorm and `sample_count: 1` (`gpu/mod.rs:819,1225,1297`). All are on the web.

Two things to change:

- **Readback** cannot wait (above).
- **Surface configure:** acquire and present become rAF-driven. The canvas presents when the rAF task returns, and
  `get_current_texture` cannot block.

HDR is a later step. Today we configure `SurfaceColorSpace::Auto` (`gpu/mod.rs:839,875`). On the web, HDR means an
`rgba16float` canvas plus `ExtendedSrgb`/`ExtendedDisplayP3` (wgpu `webgpu.rs:4595-4618`).

## Threads: two options

**A. Single-thread web mode.** Platform, UI and render steps run on the main thread from one rAF/event pump. Layout
islands run serially, and `gui::spawn` runs after the frame.

- **Cost.** Split `ui_loop` and `RenderThread::run` into step functions, which also helps native tests. Add a
  `cfg(web)` serial path in `layout/engine`. Keep one queue order: platform → render → UI, as the channels carry
  today (ADR-0033).
- **Latency.** No hops between threads. An input handled in the next rAF reaches the screen on the frame after.
  That matches gpui-kit, and is likely better than our three-thread path for a light demo.
- **What it keeps.** Determinism, replay, cold checks, ADR-0014's one-pass layout and its cache, and ADR-0021.
- **What it loses.**
  - ADR-0015's core promise: a long UI frame (a 30 ms layout) stalls scrolling and compositor animation.
  - ADR-0014's parallel speedup.
  - Native presentation timing (rAF only).
- **Embedding.** It needs no COOP/COEP, so it embeds anywhere with stable Rust (except for the panic question).

**B. Wasm threads.** SharedArrayBuffer, COOP/COEP, nightly `-Zbuild-std` with `+atomics,+bulk-memory`. The main
thread holds platform, DOM a11y and IME. A UI worker and a render worker share memory, and the render worker draws
to an `OffscreenCanvas` transferred from the page canvas. WebGPU devices live per worker, which suits a render
thread that owns the GPU alone. Layout uses `wasm-bindgen-rayon` workers.

- **Cost.** Everything in A that the main thread touches still cannot block. Atomics.wait is banned there, and
  gpui_web spins for this reason (`dispatcher.rs:85-86`). Add:
  - a postMessage hop for every DOM input to the render worker;
  - cross-origin isolation for the site and for any page that embeds the gallery, since the parent needs COOP and
    COEP and the iframe needs `allow="cross-origin-isolated"`;
  - a nightly toolchain;
  - a larger build, with two wasm-bindgen glue paths.
- **What it keeps.** ADR-0015 (scroll and animation continue during a UI stall) and ADR-0014 parallelism.
- **Latency.** It adds one message hop on input, about a task turn. Each hop must be measured, as ADR-0033 does
  natively.
- **Fit with gpui-kit.** gpui-kit uses threads only for background work, and still renders on the main thread.

**Recommendation.** Build A first, as the spike and the gallery. Its step-function split is also the first half of
B. B is worth its cost only when a real web app (field data, D115) needs scrolling that survives a long frame, or
layout throughput at our list targets. Revisit B when browsers can do Atomics.wait-free shared-memory scheduling
without COOP/COEP, or if the gallery's long frames go over budget in measurement.

## gui-display web backend

There is no unsafe; it is web-sys calls only. It implements `Backend`:

- **Topology.** One output, "the screen this document is on". Ids are stable per page. `window.screen` gives size,
  and `getScreenDetails()` (permission-gated, Chromium) is optional.
- **Refresh.** Estimated from rAF intervals. The browser does not report refresh, and rAF runs at the display rate
  in Chromium and Safari, though Safari caps at 60 Hz unless a flag is set. Mark the `Refresh` as fitted.
- **Ticks.** The rAF callback's `DOMHighResTimeStamp` is the frame's begin time, aligned to vsync. It is not a
  presentation time, and wgpu has none (`webgpu.rs:1900-1902`). The architect decides which `Stamp` it maps to
  (open question 4). Ticks are pushed from the rAF task, and nobody waits. A tab in the background gets no rAF;
  that is our "idle", with no frames and no wakes.
- **Scale.** Use `devicePixelRatio` and the ResizeObserver's `devicePixelContentBoxSize`. Apply the Firefox check
  that gpui-kit patches in JS (`main.js:96-131`). Use the Safari fallback from the content box × DPR. Watch DPR with
  a re-armed `matchMedia(resolution)` (gpui_web `window.rs:499-523`).
- **Colour and headroom.**
  - `matchMedia('(color-gamut: p3)')` and `('(dynamic-range: high)')` give only booleans. No browser API gives a
    headroom number, so `Headroom` is "unknown, HDR capable" and the tone curve uses a fixed assumption.
  - Output goes through `toneMapping: extended` on an `rgba16float` canvas.
  - Record this as a deliberate gap from native (ADR-0029 Open).

## Fonts

- **Today.** 1.05 MB of embedded fonts: Inter (875 KB, full variable) and Geist Mono (171 KB) in `gui/assets`.
- **No system fonts and no emoji.** Our COLR emoji path (`vello_cpu`) needs an emoji font to draw. Noto Color Emoji
  COLRv1 costs megabytes.
- **Choice: fetch, do not embed more.**
  - Keep Inter and Geist Mono embedded, or fetch them as WOFF2, which is about 3× smaller. Parley takes the bytes
    either way.
  - Fetch fallback faces on demand by Unicode range, as browsers fetch `unicode-range` subsets: emoji, CJK, and
    the other scripts a page shows.
  - Re-shape when a fetch lands. The reactive graph already invalidates text on a font-set change; check that the
    phase involved is only layout and paint of the affected text.
- **gpui-kit's Canvas 2D fallback.** It draws in the visitor's fonts, so it is not deterministic, and replay and
  verdict cannot reproduce it. Use it only as a last resort behind a flag.
- **Embedding subsets** (gpui-kit) fits a fixed gallery only. It breaks the moment a visitor types into an input,
  and gpui-kit then needs the Canvas fallback for exactly that.

## Input, IME, clipboard

- **Keyboard and IME.** One hidden editable element. Use Makepad's model: when the a11y mirror is on, the focused
  mirror input is the IME target. Keep gpui_web's coalesced write discipline (`ime_mirror.rs:9-15`).
- **Focus.** In an iframe, do not take focus on load, and do not raise the soft keyboard on a touch device unless a
  text field is focused. gpui-kit learned both the hard way (`main.js:3-33`).
- **Events.** Pointer, wheel and key events are stamped on arrival with the same clock and go into the same input
  log (ADR-0033, D243 key-up pairing). Use `KeyboardEvent.code` for physical identity and `.repeat` for repeats.
  Wheel `deltaMode` lines map to our line units.
- **Clipboard.** As in the table: paste from the DOM event, which replays as today, and an async write answered
  later.

## Accessibility: where we can beat gpui-kit

- **The mirror.** A `gui-web` AccessKit adapter in Rust, not hand-written JS like Makepad's. It applies each
  `TreeUpdate` (ADR-0021 deltas) to a hidden, absolutely positioned DOM layer over the canvas:
  - one element per node, with `role`, `aria-*` and bounds;
  - live regions for announcements;
  - DOM focus kept equal to `gui` focus;
  - DOM actions (click, focus, `setValue`) sent back as `ActionRequest`s, which the input log replays already
    (`window.rs:2156-2157`).
- **Cost.** Per frame, it touches only nodes that changed, which is the ADR-0021 property, and a virtual list
  exposes only its window. Geometry sync on scroll is the per-frame cost to measure.
- **Contribute upstream.** AccessKit has the web adapter as planned but unbuilt (`README.md:45-47`). We could
  contribute ours. The architect weighs this against owning it.
- **Test.** The existing `accesskit_consumer` equality check (ADR-0021) also runs against the DOM, read back with a
  headless Chrome, as verdict already drives Chrome.

## Determinism and replay

- **Clock.** `gui::clock` on `performance.now()`. Its resolution is coarsened (100 µs, or 5 µs when cross-origin
  isolated), which is sub-visible and a NIT by the principles. Scripted clocks and replay do not read it, so
  replays stay bit-exact.
- **Recorded logs** carry arrival times as today. A log from the web replays natively, and the other way round,
  since the input vocabulary is the same.
- **Cold checks** (`GUI_COLD_CHECK`) run unchanged in A. They are opt-in on web because of their cost.
- **What differs is the referee.** Verdict's pixels for the web come from Chrome's WebGPU (Dawn), not Metal or
  Vulkan. Expect small raster differences in compute coverage; treat them as a per-backend baseline.

## Packaging and size

- **Build.** `cargo build --target wasm32-unknown-unknown -p <web crate> --release`, then
  `wasm-bindgen --target web`, then `wasm-opt -Oz`. There is no Vite: `site/build.mjs` already copies files into
  `dist/` and the site is Cloudflare static assets (`site/wrangler.jsonc`). The gallery lives at
  `dist/gallery/index.html?demo=<page>/<Demo>`. Pages that today embed motion WebPs
  (`site/build.mjs:135-160`) get an "interactive" iframe that loads on demand, with the WebP as the poster.
- **No COOP/COEP for option A.** Option B adds a `_headers` file.
- **Size contributors known now** (not measured):
  - fonts: 1.05 MB;
  - irosashi grammars: 1.1 MB (`shadcn/assets/irosashi`);
  - ICU compiled data in primitives (collator, normalizer, decimal, plurals, `icu_experimental`);
  - the jiff tzdb bundle;
  - wgpu's WebGPU glue;
  - every shadcn demo, if the docs example is the entry.

  Budget proposal for the performance-dx-lead: at most 4 MB brotli for one-demo pages and 10 MB for the whole
  gallery, first frame under 1.5 s on a cached load. A demo-per-crate split is the lever if the size goes over.

## Staged plan

1. **SPIKE-WEB (engine lane, cap 3; architect owns the design, an engineer builds).**
   - Do: get `gui` to compile for `wasm32-unknown-unknown` with option A, and run one shadcn demo (Button, then
     Select for overlays and keys) in an iframe under `site/dist/gallery/` on Chrome WebGPU.
   - Acceptance:
     - the demo renders and the verdict diff against the native baseline is within NIT;
     - keyboard, pointer and wheel work;
     - replay of a recorded web input log matches natively;
     - `GUI_COLD_CHECK=1` passes on the demo's scenario;
     - wasm size (raw and brotli) is recorded;
     - input-to-rAF latency (event `timeStamp` to rAF that consumed it) and frame time are recorded in a
       `docs/m10/` note;
     - nothing changes on native: `tools/check.sh` is clean and measures do not rise.
   - First steps, before any port:
     - open questions 1–3;
     - steps split behind `cfg`;
     - the clock type;
     - the WebGPU instance;
     - the layout serial path.
2. **WEB-A11Y (engine lane).** The DOM mirror adapter, with the consumer-equality test read back from Chrome.
   Acceptance: VoiceOver or NVDA read the Select demo's roles, names and states, and focus follows.
3. **WEB-GALLERY (port lane, cap 2).** Every docs page is interactive on the site. Add fallback font fetch and a
   theme sync with the host page (as gpui-kit's `set_theme`). Size is within budget. A static WebP is the fallback
   when there is no WebGPU.
4. **WEB-THREADS (optional; architect gate on evidence).** Option B only if field data or the gallery's measured
   long frames demand it.

## ADRs and owners

- **New ADR "gui runs in a browser"** (architect).
  - Supersedes ADR-0015 on web (one-thread schedule, rAF ticks, and what a UI stall costs).
  - Amends ADR-0014: serial islands on web.
  - Amends ADR-0016: WebGPU backend, still no GL.
  - Amends ADR-0019: no system fonts, fetched fallback.
  - Amends ADR-0029: web backend, no unsafe, and possibly hosts the `wasm_bindgen` exports.
  - Amends ADR-0023: no thread CPU time or heap counts on web.
  - Amends ADR-0040: field storage.
- **Panic strategy on web** (architect): `panic=unwind` on nightly, or a documented exception to the failure-class
  invariant. It cannot be decided by default.
- **Toolchain** (architect, with the performance-dx-lead): whether a second toolchain or nightly is allowed beside
  `shadcn-forge` (D236/D237).
- **Accessibility adapter: own it or contribute it to AccessKit** (architect).
- **Scope** (product-manager): parked until after RELEASE, and in which wave the gallery lands. Whether "showcase
  only" (gpui-kit's label) or "apps on the web" is the goal, since the second makes B and a11y release-grade.
- **Size, latency and first-frame budgets** (performance-dx-lead).
- **File as decisions** when the work is unparked; each owning role records its own row in `docs/decisions.tsv`.

## Open questions, and what would change the plan

1. **The toolchain.** Does `shadcn-forge` build `wasm32-unknown-unknown`, and does it allow `-Zbuild-std` with
   `panic=unwind`? If not, the web build is a second toolchain or ships with abort-on-panic. Either is a principle
   change for the architect.
2. **`forbid(unsafe_code)`.** Does it reject `#[wasm_bindgen]` expansions in our crates? That decides where the
   exports live.
3. **Crate compiles.** Do `arboard`, `gdt-cpus`, `cpu-time`, `memory-stats` and `smelt-perf` compile for wasm32
   unchanged, or only behind `cfg`?
4. **rAF as a stamp.** rAF time is the frame's begin, not its presentation. Is it `Predicted` (+1 interval) or
   `Synthesized`? This changes motion phase fitting.
5. **Wasm stack.** The real stack depth of the deepest docs page. If it needs 64 MiB, the linear-memory reservation
   has to be measured, or layout recursion made iterative.
6. **Browser coverage.** WebGPU support in Firefox and Safari on the visitor mix. A low share keeps the WebP
   fallback central. A WebGL2 renderer without compute would be a second renderer, which the "simplest mechanism"
   principle rejects unless the PM names the audience it buys.
7. **Evidence for option B.** A field-data web app with long UI frames during scroll, or gallery frames over budget
   in the spike's measurement.
