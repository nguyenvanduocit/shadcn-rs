---
name: metal-simd
description: Develop and diagnose shadcn-rs GPU work on macOS, including WGSL subgroup scans, Metal tile shaders, indirect draws, shared buffers, GPU captures and Metal validation.
---

# Metal and SIMD

Read [the renderer workflow](../../../docs/metal-simd.md) from the checkout. Run commands at its root.

Use the [pinned peer inventory](../../../docs/peer-research.md) for GPU contracts.
Start with `python3 tools/peers.py research metal "texture storage"`, choosing
`simd`, `presentation`, `render_graph` or `provenance` for the relevant stage.
Use [frame evidence](../../../docs/frame-evidence.md) to isolate a real draw
before capturing. Check the replay baseline and the number of omitted items.
Use [prefix replay](../../../docs/incidents.md) to see covered draws, then
inspect the isolated quad probe channels. Do not infer a fragment trace for
unsupported paths or infer a display color from a headless RGBA8 sample.
Report unsupported callbacks, missing owners and unexamined items explicitly.

Before changing a contract, read the closest production implementations, their
regressions and the local caller. Record the source lines, the failure and the
rule we adopt. Start with [the renderer research](../../../docs/research-2026-12-29-render.md).
For a presentation change, save a synthetic report in the final smoke run.
Use `compare` for exact pixels across paths and `regression` for identical
path and counts. Replay launches another test, so respect a one-run request.

1. Start with `python3 tools/metal.py doctor`. Identify the actual adapter, the failing pass and the output that should stay identical. Read the pinned wgpu-hal implementation before assuming a feature bit implies native execution.
2. Trace one input through upload, dispatch, resource bindings, draw and presentation. For scans, write down the last partial run, zero-count blocks and the producer of every indirect offset. For tiles, check a partial last tile and a surface both wider and shorter than its canvas.
3. Keep portable WGSL available. Put Metal interop only in gui-display. Review ADR-0029 and its site inventory before adding a raw call. Keep app-level changes outside the renderer.
4. Finish the batch before verification. For MSL use `python3 tools/metal.py build`. Select the smallest relevant `smoke --case` from the workflow. Use `--require-tile` for native presentation on Apple silicon. Preserve the user's test budget.
5. For a capture, choose a fresh name and a synthetic fixture. Inspect the actual resource or lane in Xcode. Report the check, device, path observed and remaining uncertainty. A trace may contain user pixels and data. Keep it local.

Use Metal System Trace and counters only when performance work is in scope. Never claim a speedup from a shorter shader, a validator run or a feature bit.
