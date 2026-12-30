# WebGPU in the browser

Use `gui::web::mount` (also exported as `shadcn::web::mount`) on
`wasm32-unknown-unknown`. A component returns the same elements and owns the same
signals as a native window. See [the browser check](../crates/shadcn/examples/web.rs).
Build from the workspace root so Cargo picks up the workspace's wgpu patches.

## Run locally

Install the target with `rustup target add wasm32-unknown-unknown` and use
`wasm-bindgen-cli` matching Cargo.lock (0.2.130 at the time of the port).
Use a browser with WebGPU enabled on localhost or HTTPS.

```sh
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --release -p shadcn --example web --target wasm32-unknown-unknown
out="$CARGO_TARGET_DIR/browser-check"
wasm-bindgen --target web --out-dir "$out" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/examples/web.wasm"
cp crates/gui/web/{check.html,host.js} "$out/"
python3 -m http.server 8040 --bind 127.0.0.1 --directory "$out"
```

Open http://127.0.0.1:8040/check.html and enter a name. Click Count twice, resize the
window and check that the name and count survive. Tab into the button and press
Space. Check the developer console for WebGPU validation errors.

## Host contract

- Initialize the generated WASM module first. Fetch custom font bytes and call
  `gui::text::register_font` before mounting. The browser lends the program
  none of the system's fonts: register one with emoji, and others with the scripts the
  app shows, with `gui::text::register_fallback_font`. Resolve images asynchronously and
  post them to a mailbox created by the owner of the cache. Creating the mailbox
  in a redraw that the first response retires can drop the remaining replies.
- Pass a canvas with a CSS size independent of its drawing buffer to `mount`.
  Give the returned Browser, canvas and a `<textarea wrap="off">` to
  [connect](../crates/gui/web/host.js). The returned function removes listeners and
  releases the window. Use one connection per canvas. The host is responsible for
  load and device errors.
- The browser edits the textarea, which holds a copy of the focused input's text
  (ADR-0060). It must not be an `<input>`: that drops line breaks. So composition,
  Telex, corrections, dictation, a held delete and moves by words are the browser's
  own. What the text became goes to the app as typed, and the app's text corrects
  the copy. Return reaches the app after the browser's correction of the last word.
- The app's shortcuts come before the browser's: a key with Command or Control goes to
  the app, and to the browser when the app did nothing with it (D588). On Apple's systems
  Command is given as Control, as `Modifiers::primary` reads it. A browser keeps a few
  for itself, such as a new tab.
- A right click, and one with Control on a Mac, opens the app's menu; the browser's own
  does not come over the canvas.
- Rust owns hit testing, layout, text shaping, glyphs, scene composition, shaders
  and presentation. Pointer coordinates are CSS pixels. The drawing buffer is
  in physical pixels, resized on a frame boundary with the current pixel ratio.
  Do not also obtain a 2D context on the canvas.
- The UI and GPU run on the browser event loop. Browser jobs posted with
  `gui::spawn` run as microtasks. CPU-heavy work still blocks the page. Use a
  worker or a server for that work. For async fetch use `spawn_local` and
  `gui::mailbox`. The browser path has no native display timing,
  native telemetry or OS font discovery.
- Files the reader chooses, drops or pastes are read into the page (each up to
  64 MB) and held under paths of its own. Use `gui::pick::len`, `read` and
  `write` for them on every system, not `std::fs`; what `write` writes in a
  browser is a download (D587). A chooser opens only while the page answers a
  press. Browser permission and activation rules apply. Native capture and the
  synchronous adapter self-test require blocking readback and are not used here.
  A missing adapter is a startup error.
- Rust gives a browser program a stack of 1 MB. An app with deep views stops with
  "memory access out of bounds" in its layout: link it with
  `-C link-arg=-zstack-size=8388608`, what a Mac gives its main thread.
- `web/host.js` tells the app its window size, touch, reduced motion, dark mode
  and visibility as the page's media queries say (`gui::environment`).

## Implementation evidence

The window must continue processing input while the adapter and device promises
resolve. The pinned wgpu fork at `900344f936c9f9c1800d7b5c226d2f97e84489e0`,
`wgpu/src/backend/webgpu.rs` lines 1675–1686 and 4562–4576, tests the browser
backend bit and sets canvas buffer dimensions from the surface configuration.
A native-only mask makes adapter selection fail. Configuring every frame can
clear a presented drawing buffer. The web host awaits both requests and configures
only when the physical size changes.

Winit at `e9809ef54b18499bb4f2cac945719ecc2a61061b`,
`src/platform_impl/web/web_sys/animation_frame.rs` lines 27–60, keeps one
animation-frame handle and cancels it on disposal. WebKit at
`442a3f70eacf5ca178a5671c9fbde7c3605f598a`, `Source/WebCore/page/Page.cpp`
lines 3233–3241, tracks GPU canvas pacing per page. A desktop thread waiting for
vsync cannot advance a browser promise. The host uses the browser clock and a
single cancellable frame callback. Browser input goes through the same presented
frame used by the compositor. Device replacement retains the pipeline and its
component owners.
