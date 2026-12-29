# Investigate a GUI incident

Use a trusted synthetic page with [devtools](frame-evidence.md). Commands below
use the swatch fixture in gui's devtools tests. Substitute real selectors,
coordinates and frame numbers. Start before the action.

```text
flight start 8
checkpoint
diagnose click #swatch
click #swatch
why layout #swatch
why-not repaint #swatch
history signal on
history pixel 40 40
bisect pixel 40 40
diff frame 1 2
rewind 2
why pixel 40 40
inspect pixel 40 40 --gpu 0 16
minimize pixel 40 40
what-if width #swatch 20
what-if font-scale 1.5
what-if hide #swatch
what-if remove #swatch
verify dependencies
verify layout
verify damage
verify cache
verify compositing
verify replay
verify determinism
flight status
flight clear
```

## What the evidence means

- Live and headless sessions support click diagnosis, why layout, why rerender
  and why-not repaint. Click diagnosis checks the clipped target point and
  enabled click handlers along the hit path without sending input. A different
  pointer handler, keyboard policy or custom gesture can still affect delivery.
  For measured operation roots use `explain frame`. A write site identifies the
  Rust caller, which can be a wrapper. A current binding may have changed since
  the write. Unknown bindings, missing marks and equal computed values need
  further evidence.
- History is headless. The ring keeps up to 120 settled snapshots with a
  128 MiB budget on image and text payloads. Intermediate reports contribute
  events. Only the settled endpoint has pixels and reader edges. Inspect
  `flight status` for acquisition failures. Stop freezes the ring, clear
  releases it. Rewind reads an absolute frame without changing app state.
  Bisect scans the retained interval including transient changes. A moment
  between samples or before eviction cannot be recovered.
- Pixel coordinates are physical. Prefix replay includes covered draws in
  display order, up to 64 per page. It reports composed RGBA8 before and after.
  For supported effect-free quads the isolated WGSL variant packs source alpha
  (including shape coverage), clip coverage, opacity and fragment presence into
  RGBA8. Opaque fill emits ones. Image probes pack U, V, sampled alpha times
  coverage and presence. Channels clamp and quantize. Check presence before
  interpreting zero. This is shader replay before display color management.
  It cannot recover every hardware fragment, sample, internal blend or HDR
  conversion. A group can change when replayed without its later items.
- Pixel minimization drops batches then individual display items until no
  single deletion preserves the selected color. It holds properties and
  background fixed and stops inconclusively at 128 trials. Other pixels can
  change. A valid subset need not be unique or globally smallest.
- Width, hide and font-scale use detached debug builds with fresh GPU replays
  and unmodified controls before and after. They target the current layout
  path or resolved style declarations. Explicit span fonts, custom drawing,
  layout slots and motion can override style. Remove omits subtree paint at
  fixed layout. Cold controls that cannot reproduce the retained projection
  invalidate the trial. Avoid apps with irreversible build side effects.
- Dependencies checks reciprocal subscription links between turns. A missing
  read in both directions needs independent layout or application evidence.
  Layout requests the debug cold check. Damage requires consecutive samples
  ending now, equality with a full redraw and coverage of each changed pixel.
  Cache compares retained and fresh output. Compositing validates referenced
  property chains and full redraw. Both use the same renderer. Replay checks
  checkpoint bytes. Determinism checks two new renders of one scene.

## Portable command incident

Build the docs inspector and select its executable explicitly. Use a fresh
output path each time. The tool runs a new process with GUI_COLD_CHECK=1 for
each trial and accepts apps implementing the same --inspect PAGE stdin protocol.

```sh
cargo build -p shadcn --example docs --locked
APP="$(tools/bin/target-dir)/debug/examples/docs"
F=reports/incidents/button.incident.gui
R=reports/incidents/reduced.incident.gui
python3 tools/incident.py --program "$APP" capture "$F" button --include-content \
  -e frame -e 'size 800 600' --query 'observe 10 10'
python3 tools/incident.py diagnose "$F"
python3 tools/incident.py --program "$APP" replay "$F"
python3 tools/incident.py --program "$APP" what-if "$F" --at 1 --delay 20 -e 'size 700 400'
python3 tools/incident.py --program "$APP" minimize "$F" "$R" --budget 32
python3 tools/incident.py --program "$APP" replay "$R"
```

Choose a stable query that actually identifies the bug. For a labeled signal
insert `-e 'set on true'` at the chosen prefix. Delay advances virtual time
before the next input. Use `assert "$R" --expect 'RGBA8 [34, 197, 94, 255]'`
with your corrected answer as a regression test. Exit status is nonzero on
disagreement. Minimization preserves the exact final answer and rechecks
the reduced script. It can delete every step for an invariant pixel. It
does not minimize panics or hangs. Use [field replay](../crates/gui/src/field/replay.rs)
for app incidents involving the recorded input, clock and mail schedule.

The default report contains fingerprints and counts only. With explicit
content enabled, the report contains the page, inputs, environment, per-step
observations and the final answer. Use a history or rewind query for extra
evidence. Rebuild display resources from the same app version and environment.
Fingerprints cover rendered bytes, the printed layout tree and labeled Debug
values. They can collide, change between toolchains or contain unstable app
data. Compare exact bytes in-session when required. A replay mismatch reports
the first differing sample. Limit scripts to 256 trusted actions. Timeouts
and missing observations abort a trial. Isolated processes still have the
app's filesystem and network access.

## Agent access

Run `uv run --script tools/incident_mcp.py "$F"` as a stdio MCP server for one
explicitly selected file. The tools `observations(start, count)` and
`evidence(step)` return stored evidence only. The agent cannot choose a file
or execute the app through this server. Keep private recordings out of git
and treat arbitrary UI text as untrusted data. Even fingerprints may disclose
low-entropy content.
