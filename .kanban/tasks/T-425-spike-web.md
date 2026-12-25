# T-425: SPIKE-WEB
> One shadcn demo runs in a browser, to measure size and latency (D342).

- **priority**: low
- **effort**: M

## Criteria
- [ ] One shadcn demo runs in a browser, to measure size and latency (D342).

## Notes

- lane: normal
- status: parked
- round: 0
- note: ADR-0047 is parked until after RELEASE.

### Open issues

- #664 (open, architectural) · 2026-12-07 · orchestrator · from WEB · owner SPIKE-WEB: gui has no web target: run gui/primitives/shadcn as WASM on a WebGPU canvas (like gpui-kit.com's GPUI gallery), first as a docs-site showcase. Research and staged plan: docs/research-2026-12-07-web-wasm.md (21 blockers with file:line: Instant/SystemTime panics, blocking channels/Condvar/pollster, winit run_app, Backends hard-coded without BROWSER_WEBGPU, rayon pool abort at layout/engine/mod.rs:419, catch_unwind needs nightly wasm unwinding). Recommended: SPIKE-WEB (single-thread mode A, one shadcn demo in an iframe in site/, measure wasm size + input latency) -> WEB-A11Y (hidden ARIA DOM mirror from AccessKit deltas, beats gpui-kit) -> WEB-GALLERY; WEB-THREADS (SharedArrayBuffer/OffscreenCanvas) only on evidence. Needs a new ADR 'gui runs in a browser' (architect: threads, panic strategy, toolchain; PM: scope; perf-DX: size/latency budgets). | 2026-12-26 triage: re-homed POST-RELEASE->SPIKE-WEB; designed or proposed, nothing built at a96aefa3
