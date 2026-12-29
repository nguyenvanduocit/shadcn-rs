# Metal and SIMD on macOS

Use the repository's pinned Rust toolchain and full Xcode. `tools/setup-toolchain.sh`
reports the Apple tools it finds. The standalone diagnostic leaves Xcode settings alone.

```sh
python3 tools/metal.py doctor
python3 tools/metal.py build
```

If Xcode is installed somewhere else, set `DEVELOPER_DIR` for the command.
If `xcrun --find metal` fails with full Xcode selected, install the Metal Toolchain
from Xcode Settings → Components or run `xcodebuild -downloadComponent MetalToolchain`.
The build compiles the native kernel with source information and publishes
`reports/metal/present.metallib` only after successful linking. The app compiles
the same bundled source at runtime. No generated library is needed for deployment.

## Pick one check

```sh
python3 tools/metal.py smoke --case canvas --require-tile
python3 tools/metal.py smoke --case scatter --validate
python3 tools/metal.py capture --case m4 --name columns
open reports/metal/columns.gputrace
```

| Case | Evidence |
| --- | --- |
| canvas | GPU readback against the retained canvas during grow, shrink and mixed resize. The window is simulated. Require the native tile path explicitly on Apple7 or newer. |
| overlay | WGSL fallback when overlay commands must follow the copy |
| damage | Sparse rectangles stay covered, disjoint and within the scissor limit |
| scatter | Compact indices retain series order and match the CPU near the view edges |
| m4 | One-ulp boundary changes and the two indirect instance counts |
| bars | A style-only change reuses reduction results |
| portable | Naga checks assembled portable M4 shader bindings for every supported gang size |
| boxes | The same small-object canvas drawn directly and through cached tiles |
| words | Signed chart coordinates, four lanes and a scalar tail |
| foreground, backdrop | Gaussian reference, mirrored edges and foreground transparency |
| retain, vblank | Damage against a whole redraw and unchanged virtual frames |

## Reproduce a presentation

Use Python 3.10 or later. Choose a fresh name. A single smoke run can
collect the report along with the selected checks.

```sh
python3 tools/metal.py smoke --case canvas --require-tile --report --name native
R=reports/metal/native.json
python3 tools/metal.py inspect "$R"
python3 tools/metal.py explain "$R"
python3 tools/metal.py bandwidth "$R"
python3 tools/metal.py disassemble
```

Each canvas-v1 report contains six synthetic RGBA8 readbacks, the selected
presentation path, damage, encoded work, draws and buffer uploads. The fixture
checks each window pixel against both the retained canvas and independent solid
fills. Bandwidth describes logical copy and upload bytes per frame. Physical
traffic, compression and elapsed time require separate measurements.
Disassembly prints compiler AIR for present.metal. Device instructions and
runtime WGSL translation require the captured pipeline in Xcode.

These are separate runs for investigating a mismatch. Replay regenerates the
versioned fixture. It cannot replay an arbitrary app or Xcode capture.

```sh
python3 tools/metal.py replay "$R" --portable
python3 tools/metal.py smoke --case canvas --portable --report --name fallback
python3 tools/metal.py compare "$R" reports/metal/fallback.json
python3 tools/metal.py regression "$R" reports/metal/another-native.json
```

Compare fails on any pixel change and prints the first differing coordinate.
Regression additionally requires identical counters and presentation path.
Use a second native report for that comparison. See the [design and sources](research-2026-12-29-render.md).

Omit `--case` for the small set above. `--validate` enables the Metal API and
shader validation layers for the child process. Check stderr for diagnostics.
Use `--capture-canvas --name NAME` on smoke to capture the first window submission
in the same run. A standalone capture supports canvas, scatter, m4 and bars.
The capture guard starts before encoding and ends after submission. A trace
records that interval, which may exclude earlier uploads. Existing files are
protected. Use a fresh name. Capture only synthetic or authorized workloads.
The ignored output folder can contain source, textures and raw buffer contents.

## Follow the data

- Start with the [Metal debugger](https://developer.apple.com/documentation/xcode/metal-debugger)
  and [shader debugging](https://developer.apple.com/documentation/xcode/debugging-the-shaders-within-a-draw-command-or-compute-dispatch).
  Find the pass by its label, inspect the bound buffer and select the invocation
  that wrote the first wrong value. In a scan compare the last lane of one
  SIMD group with lane zero of the next. Check partial runs and all-zero counts.
  GPU SIMD groups and CPU NEON instructions have different execution models.
- WGSL snippets under `crates/gui/src/chunk/kinds` share a prelude and bindings.
  Inspect the assembled module in `PipelineBuilder::compute` or `m4::pass_specs`.
  The pinned Naga validator and wgpu pipeline creation see that module. Standalone
  snippet parsing loses generated constants. Use Xcode to inspect generated MSL.
- For large scatter pages inspect the four u32 draw words per block. The last
  word is the first compact instance. The Metal backend decides whether to
  lower a multi-draw to ICB after its device probe. Look for
  `wgpu multi_draw_indirect ICB` in a large capture before claiming native ICB.
  The small scatter fixture checks the single-draw path.
- For presentation inspect `gui drawable background` then `gui Metal present`.
  UNORM8 canvas texels pass through half4. The final partial tile keeps pixels
  beyond the canvas at the clear color. Blur, shadows and overlays still use
  the portable renderer. A successful shader compile alone cannot verify pixels.
- See [Metal shader validation](https://developer.apple.com/documentation/xcode/validating-your-apps-metal-shader-usage)
  for memory diagnostics. Disable validation and capture for performance runs.

## At a major release

For an authorized app on a quiet machine, use
`python3 tools/metal.py trace PID --seconds 10 --name drag` and open
`reports/metal/drag.trace` in Instruments. Check queue gaps, render and compute
overlap, drawable waits and bandwidth. Use CPU Counters when the question concerns
CPU packing. Compare identical content, device, power state, resolution and build.
Measure the extra surface clear and raw submission together with the tile pass.
The existing wgpu pass timestamps do not include the native copy.
Keep shader changes only when output and latency, energy or memory evidence
support them. D475 governs timing and performance campaigns.
