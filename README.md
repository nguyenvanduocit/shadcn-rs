# shadcn-rs

[shadcn/ui](https://ui.shadcn.com) as a native desktop GUI in Rust, on a small GUI framework of its own.

- **`crates/gui`**: the framework. A component's setup runs once. A signal read while building, laying out,
  painting or compositing a node invalidates only that phase of that node. `row`, `column` and `stack` lay out in one
  pass through typed `Lay` slots. CSS layout through [Taffy](https://github.com/DioxusLabs/taffy) is used only where an
  item needs it. Text is shaped by
  [Parley](https://github.com/linebender/parley) and rasterized by its own code (skrifa outlines, Chrome's hinting and
  gamma) to match Chrome's, recorded as a scene of primitives and drawn
  on the GPU by [wgpu](https://github.com/gfx-rs/wgpu) (as GPUI draws: signed-distance quads, analytic shadows, glyph
  atlases) into a [winit](https://github.com/rust-windowing/winit) window, or headless and read back. There is no
  CPU renderer.
  CSS transitions and keyframes, gradients, masks and filters, right-to-left text, Lucide icons, and a headless
  `Scenario` that drives an app by script and writes each frame as a PNG and a report.
- **`crates/primitives`**: behaviour without styling: keyboard, focus, layers, and controlled or uncontrolled state.
- **`crates/shadcn`**: every shadcn/ui component ported to `gui` in the vega style (shadcn/ui's default), with the
  same look and behaviour as shadcn-vue's Reka base under `style-vega`, and its docs as a desktop app. The look is a
  typed `Design` that the components read, and `Design` holds every value the eight shadcn styles need.
- **`crates/gui-display`**: the one crate allowed to hold unsafe code, at the OS display boundary. Every other crate
  forbids it.

Dependencies go one way: `shadcn` → `primitives` → `gui`. The list window mounts only the rows in view, so a million-row
list costs what a screenful does. A steady frame runs no bindings. Time and randomness go through `gui::clock` and
`gui::random`, so a recorded session (`GUI_FIELD`) replays exactly (`GUI_REPLAY`). Release notes:
[0.2](docs/release-notes-0.2.md).

## Building it

A clone builds with the Rust 1.100.1 that [rustup](https://rustup.rs) installs:

```sh
git clone https://github.com/nguyenvanduocit/shadcn-rs && cd shadcn-rs
rustup toolchain install 1.100.1 --component clippy --component rustfmt
export RUSTUP_TOOLCHAIN=1.100.1                  # for this shell; or write cargo +1.100.1 each time
cargo run --release -p shadcn --example docs     # the docs and every component, in a window
```

Without the `export` cargo stops at `shadcn-forge`, the toolchain `rust-toolchain.toml` names. That is the same compiler
with a `cargo` that builds through [Forge](https://github.com/0xtlt/forge), a build cache for several agents working in
one checkout. To work that way, on a Mac with Apple silicon, run `tools/setup-toolchain.sh` once. It writes to
`/Volumes/Build/shadcn-rs`; set `SHADCN_RS_TOOLCHAIN_DIR` and `SHADCN_RS_AGENT_ROOT` to use other directories. Forge is
installed separately, and without it that `cargo` builds as usual.

`--record` plays a tour of the docs without a window and writes its frames, which ffmpeg turns into a video:

```sh
cargo run --release -p shadcn --example docs -- --record | ffmpeg -f rawvideo -pixel_format rgba -video_size 1920x1200 -framerate 30 -i - -c:v libx264 -pix_fmt yuv420p docs.mp4
```

## Proving it

Each port is judged against its mapped shadcn React example or Vue fallback rendered in Chrome, and each page is timed headless:

```sh
crates/shadcn/verdict/run.sh button              # a score from 0 to 100 per demo (Node, agent-browser)
crates/shadcn/bench.sh button card               # steady frame times and instructions, memory held, leaks; compared with the last run
cargo run --release -p shadcn --example stress -- --run   # stress scenes, each within its allocation budget per frame
SEED=7 ITERATIONS=1 cargo test -p gui --test seeded       # a seeded run repeated by its seed
GUI_COLD_CHECK=1 cargo test -p shadcn --test slice        # every scenario step compared with a full rebuild
python3 tools/score.py --release                          # the release standard's criteria R1–R8, as ratchets
```

The release standard (`docs/release-standard.md`) lists what a release must hold. Each criterion has a machine
check: no legacy call sites, a test count that never goes down, flows that pass live and cold, and visuals at or
above their floor. The per-interaction counts of `setups`, `unmounts` and `bindings` must never rise.

And debugged from the command line, headless or attached to the running app, by a person or an agent:

```sh
cargo run -p shadcn --example docs -- --inspect dialog -e 'click "Open Dialog"' -e a11y -e perf
```

`crates/shadcn/README.md` explains how a component is ported, judged, measured and debugged. `docs/adr/` records why `gui`
works as it does.

## Using it

For phone apps, see [Mobile layout](docs/mobile-layout.md) for safe areas, compact
spacing and checks for excess space on all four edges.

The crates are not on crates.io yet. Depend on them from Git, pinned to a release tag:

```toml
[dependencies]
gui = { git = "https://github.com/nguyenvanduocit/shadcn-rs", tag = "v0.2.1" }
shadcn = { git = "https://github.com/nguyenvanduocit/shadcn-rs", tag = "v0.2.1" }
```

v0.2.1 builds with Rust 1.99.1 and needs nothing else. To follow `master`, pin a commit with `rev = "…"`, build with
Rust 1.100.1, and copy the whole `[patch.crates-io]` table from this repository's `Cargo.toml` at that commit into your
own workspace's root `Cargo.toml`. `master` needs a patched wgpu, and Cargo ignores the patches of a dependency.

Built and judged on macOS (Metal); Linux (Vulkan or GL) and Windows
(DX12) build through winit and wgpu. Windows and headless scenarios (`docs --shots`, `--verdict`, `--bench`) paint on
the GPU; there is no CPU renderer. Without a GPU (CI), install a software Vulkan driver such as Mesa's lavapipe.

## Checking it

Before a commit, check the files and crates you changed, and run the tests that cover the change:

```sh
rustfmt --edition 2024 --check <changed .rs files>
cargo clippy -p <touched crate> --all-targets --locked -- -D warnings
cargo test -p <touched crate> --test <file> <filter>
```

A release runs every check on every crate: the workspace build, format, clippy, the public API snapshots in `docs/api/`,
doctests, the motion referee, the dependency bans (`deny.toml`) and the scoreboard ratchets. Local runs decide; the CI
workflow (`.github/workflows/ci.yml`) lists its own commands:

```sh
tools/release-check.sh                           # every check
tools/release-check.sh --flows                   # also the cross-component flows, plain and cold
tools/release-check.sh --flows --measure         # also the measure harnesses, for a major version
cargo deny check                                 # advisories, licences, bans, sources (deny.toml)
```

The workspace lints (root `Cargo.toml`) deny, outside tests, whatever can panic or silently change a value: `unwrap`,
`expect`, indexing, unchecked arithmetic, `as` casts, ignored results, and `unsafe` code. A finding that is right where it
stands is kept with `#[expect(lint, reason = "…")]` at its line. A decision about how `gui` works gets an ADR in
`docs/adr/`.

## Licence

MIT (`LICENSE`). The fonts, icons and the design it ports keep their own licences: `THIRD_PARTY.md`.

## Browser

See [WebGPU and WASM](docs/webgpu.md) for the browser entry point, example and platform limits.
