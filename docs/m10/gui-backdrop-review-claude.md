# GUI-BACKDROP round 1 Claude review

**Verdict: PASS.** No IMPORTANT findings. (Saved by the orchestrator from the reviewer's report; its repro file
`crates/gui/tests/repro_backdrop.rs` was deleted.)

## Ran
- The three new tests and `--test presence_exit` (20/20), plain and `GUI_COLD_CHECK=1`.
- `cargo clippy -p gui --all-targets -D warnings`: clean.
- Verdict vega on dialog, sheet, dropdown-menu, card (port 5330): equal to `baseline/vega.tsv`. Those demos shoot closed
  triggers only.

## Probes (run, then deleted)
1. A 64 ms backdrop scrim beside a 200 ms sibling; compositor-only frames at +0…250 ms including exactly 64 ms, checked
   against an independent linear fade: plain close, re-open mid-exit, two stacked modals 20 ms apart, resize mid-exit,
   inline and inside `deferred`. No ghost, plain and cold.
2. Retained renderer (`Compositor::draw`, partial redraw) over a blurred half-black scrim on stripes: 0 differing bytes
   against a whole capture; fade monotonic both ways; blur fades with the dim.
3. Fused draw at group opacity: equal to the old two draws at α = 1; α·(tint over filtered) + (1−α)·page at α, which is
   Chrome's backdrop-filter-inside-opacity result; skipped at 0. `dialog_overlay` (`crates/shadcn/src/dialog.rs:422`) is
   the only backdrop user and fits the fused shape. The limit is stated honestly in the note and the issue.
4. Motion seed 5 (`a=1.0` vs `1.0588634`) predates the change and does not involve the changed code.
5. Class 28 by code reading only: the old `progress` returned `None` at the deadline, so the red tests would fail.

## NITs
- `seeded_backdrop_frames_…` passes `Changed::all()` every frame, so partial redraw is not generated (probe 2 covered it).
- `run_sequences` composes on the live compositor at future times (harmless today, class 12).
- Fusion needs the same-shape fill right after the backdrop; anything between falls back (covered by the filed issue).
