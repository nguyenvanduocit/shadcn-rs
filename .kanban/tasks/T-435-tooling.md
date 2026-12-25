# T-435: TOOLING
> The build tools stop waiting on each other.

- **priority**: low
- **effort**: M

## Criteria
- [ ] The build tools stop waiting on each other.

## Notes

- lane: normal
- status: parked
- round: 0
- note: The BUILD-SPEED plan is parked (D363).
- note: GPU-QUICK (dfb8bf7d) also filed #1005 and #1006 as failures older than itself. Their texts are lost.

### Open issues

- #972 (open, long-term) · 2026-12-11 · triage · from BUILD-SPEED · owner TOOLING: gui dev-depends on itself (crates/gui/Cargo.toml:117), so every lib test waits for a second gui rlib. D363 names the fix: drop it and dev-depend on gui-display with testing. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; read in the code at a96aefa3, still there
- #973 (open, long-term) · 2026-12-11 · triage · from BUILD-SPEED · owner TOOLING: Measure what Forge saves (plan item B5; docs/m10/build-speed-plan-2026-12-11.md). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; designed or proposed, nothing built at a96aefa3
- #974 (open, long-term) · 2026-12-11 · triage · from BUILD-SPEED · owner TOOLING: Split gui into crates, only if the build target G1 is still missed (plan item B7). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; designed or proposed, nothing built at a96aefa3
- #1115 (open, minor) · 2026-12-13 · triage · from SCROLL-OUTPUTS · owner TOOLING: tools/check.sh and a measure harness that share one task's build locks both stall. Run them one after the other. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #626 (open, systemic) · 2026-12-07 · orchestrator · from ORCH · owner TOOLING: Two cargo runs from subagents of one Claude session (same tools/bin/target-dir key: CLAUDE_CODE_SESSION_ID) deadlocked on the fine-grained build-dir locks: 'cargo check -p gui --lib --tests' held build/debug/.cargo-build-lock + debug/.cargo-lock + per-unit locks, 'cargo test -p gui --lib access::set' held the same plus debug/.cargo-artifact-lock; both at 0% CPU for 25 min until one was killed (2026-12-07). target-dir's comment says subagents share the dir safely; they do not. Fix: key per subagent (SHADCN_RS_AGENT set per task by the launcher), or serialize. Workaround in use: launch prompts prefix cargo with SHADCN_RS_AGENT=<TASK>. | 2026-12-26 triage: re-homed FORGE->TOOLING; read in the code at a96aefa3, still there. tools/bin/target-dir still says subagents of one agent share its directory
- #674 (open, minor) · 2026-12-07 · orchestrator · from CHATCN-B37 · owner TOOLING: tools/score.py LEGACY regex \bRendered\b matches string literals (chatcn image_studio/realtime_canvas.rs:285 "Rendered image", gallery/video/render_filmstrip.rs:13) and raises legacy_total 0->2, failing check.sh for every task; strip string literals before matching or reword the two strings | 2026-12-26 triage: re-homed POST-RELEASE->TOOLING; read in the code at a96aefa3, still there. scan() in score.py strips comments, not string literals
