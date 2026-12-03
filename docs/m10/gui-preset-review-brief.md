# GUI-PRESET review brief (engine lane: Codex + Claude, independent, round 1 hunts)

**Task.** Read `docs/m10/gui-preset-brief.md` (with its "Round 1 engineering results") and the architect's spec
`docs/m10/design-binding-decision.md` (D187). Also read `docs/adr/0043-shared-style-presets.md` and
`docs/research-2026-12-03-gui-preset.md`.

**Scope.** The uncommitted changes in:
- `crates/gui/src/value.rs`, `crates/gui/src/value/source.rs`, `crates/gui/src/styled.rs`,
  `crates/gui/src/layout/binding.rs`, and the `Preset` re-export line in `crates/gui/src/lib.rs`;
- `crates/gui/tests/preset.rs`;
- the PRESET-MEASURE line in `tools/measures.txt`.

Out of scope:
- GUI-MOTION-END's gui files (paint, compositor, motion, layout/place);
- `crates/shadcn` (the select port against `Preset` is in progress there);
- `crates/chatcn`.

**Rules.**
- Read-only. Put repros in a new `crates/gui/tests/repro_preset_<tag>.rs` and delete it before you report.
- No stash, restore, reset, clean, `checkout --`, branches, worktrees, `/tmp`, or another target dir.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.

**Report IMPORTANT findings only.** Each needs a code path and a repro you ran; anything else is PLAUSIBLE. Probe:
1. **Accounting (class 28).** A mount costs 0 bindings, a switch costs k (the number of setters), and a per-row
   `Preset::new` still counts per row. Is there any path where real per-row work runs but is not counted?
2. **Wake and memo.** A woken user cannot be skipped by the style memo (`binding.rs` changed flag). Check:
   - a switch while a row is hidden or windowed out, then shown (class 9);
   - a preset mixed with fixed and bound writes of the same fields, in every order (class 6).
3. **Lifetime.**
   - The provider is disposed while rows hold the preset (3/19).
   - A leaving row stays frozen at its last version (15).
   - Waiters stay bounded by the mounted rows over a 10k scroll, and drop to zero (13).
   - A setter that panics, or writes a signal, leaves rows on the last version, and the next switch recovers (1, 2).
4. **Cold referee independence (11/12).** The cold build reads the preset afresh. A broken variant that skips the
   wake is caught (the engineer reports seed 187, frame 4); confirm it.
5. **Process gap.** The engineer states the reds were a compile failure, not a behavioural failure per class.
   For each class test in `preset.rs`, judge whether it would catch the bug it names. For any that cannot,
   that is an IMPORTANT finding only if you show a broken variant that passes it.

**Verdict:** PASS, or a list of findings. Codex writes `docs/m10/gui-preset-review-codex.md`. Claude reports in its
final message.
