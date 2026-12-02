# MOTION-CHECK r1 review brief (engine lane: Codex + Claude, independent; round 1 hunts)

**Task.** `docs/m10/motion-check-brief.md` (read its audit section at the end). A referee that checks every UI frame
and compositor-only frame of seeded interactions on the docs app's motion pages: rest equals cold, no A→B→A flash, no
pop against declared motion, a compositor frame equals the UI frame at the same clock. It must catch the known
glitches with their fixes reverted (GUI-BACKDROP ghost, blur pop, 150 ms menu flash, Sonner hover).

**Scope.** The uncommitted MOTION-CHECK work:
- `crates/gui/src` and `crates/gui/tests` changes since commit 28ebf614 (the referee, the generator extension);
- `crates/shadcn/examples/docs/motion_check.rs` and its one `mod` line in `examples/docs/main.rs`;
- `tools/check.sh` (`--motion`);
- `docs/research-2026-12-02-motion-check.md`, `docs/m10/motion-check-brief.md`;
- its rows in `docs/issues.tsv` (282–287).

Out of scope: `crates/shadcn/src` (STY-FRAME, SONNER-HOVER), the rest of `crates/shadcn/examples/docs` (APP-DOCS),
`crates/chatcn` (another session). A gate that fails on those paths is not a finding.

**Rules.** Read-only. No shell rewrites; no stash, restore, reset, clean, branch, worktree, /tmp or other target dir.
Repro tests go in a new file `crates/gui/tests/repro_<tag>.rs` (or a temporary `#[cfg(test)]` file you add and remove
under `examples/docs`), deleted before you report. Narrow tests only, plain and `GUI_COLD_CHECK=1`.

**Report IMPORTANT findings only**, each with a code path and a repro you ran; otherwise PLAUSIBLE. Probe:

1. **Independence (class 11).** Does each invariant compute its expected answer independently of the live path? Is the
   cold rebuild truly cold? Does the "declared pose" reference come from the motion records, or from the same sampler
   it judges (then a shared bug passes both)?
2. **Catches (class 28).** With each historical fix reverted as a local toggle, does the referee go red: backdrop
   ghost, blur pop, 150 ms menu flash, Sonner hover at 450 ms? Break one invariant on purpose (e.g. skip a compositor
   frame, freeze an opacity) and check it reports.
3. **The five compositor≠UI reds** (alert-dialog 200 ms, dialog 200 ms, drawer 16.7 ms, sheet exit 833 ms, sonner
   850 ms; strips in `target/motion-check/*previous-commit-ui.png`). Is invariant 4 stated correctly? A compositor
   frame draws the previous commit at a new clock; it should equal the UI frame only when no input or layout changed
   between them. For each red, is it a real one-frame glitch a user would see, or a referee model error? Name the
   engine cause if real, and whether the five share one cause.
4. **False negatives.** The moving-edge "flash" false positives were removed by comparing against a reference frame.
   Did that loosen the referee so a real one-frame flash on a moving element now passes? Show one case either way.
5. **Bounds and determinism.** Is the run bounded in time and memory (85 pages, both modes)? Is it seeded and
   repeatable (same seed → same verdict)? Do checks touch live compositor state (class 12)?
6. **Gate.** Is `tools/check.sh --motion` a sensible bounded gate, and is the path to default-on clear?

**Verdict:** PASS, or a list of findings. Codex writes `docs/m10/motion-check-review-codex.md`; Claude reports in its
final message (the orchestrator saves it to `docs/m10/motion-check-review-claude.md`).
