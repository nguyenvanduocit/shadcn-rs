# STYLES: the seven remaining styles (plan S11; the user, 2026-12-02)

**Goal.** shadcn-rs ships all eight upstream styles, not only vega: nova, maia, lyra, mira, luma, rhea and sera, each
a `Design` const next to `VEGA` (ADR-0022). An app switches style at run time with 0 renders. Each style is judged
against shadcn-vue in Chrome with `crates/shadcn/verdict/run.sh --style <name>` and reaches ≥ 99/100 over the same
demos vega does (plan `docs/plan-2026-11-21.md` §M10 S11, target table).

Sources:
- `docs/research-2026-11-21-style.md`: §3.4 and §3.8 list where the eight styles differ by role and by hook;
  §7.4 lists the `Design` fields.
- ADR-0022: no const is built from another, and a shared value gets a name.
- The upstream style sheets are in the pinned shadcn-vue checkout that `crates/shadcn/verdict/fetch.sh` makes
  (`.shadcn-vue`, pin d1bf1b3). Read a style's values from it once, as you would any reference; no tool of ours
  reads CSS (research §9).
- `docs --styles` lists which consts are built.

**Lane.** This is shadcn's own contract: `Design` fields and the components that read them, not a gui contract.
It runs as a port lane with a style verdict as its gate. A gui change a style needs (a shape, a decoration) is
filed with `guard.py issue <TASK> POST-RELEASE` or sent to the orchestrator, not patched on the side.

## Stage 1: STY-FIELDS (one engineer)

Add to `Design` and its parts every field that any of the eight styles needs and `Design` lacks (research §3.8,
checked against the upstream sheets). Each field carries VEGA's value, so vega renders the same:
- the vega verdict on the touched demos stays at or above `crates/shadcn/verdict/baseline/vega.tsv`;
- `score.py --measure` shows no REGRESS.

Components read the new fields through their defaults; no component writes a value a style changes. Also check the
theme half (plan T1): 7 base colours × 17 accents, radius, fonts, menu and icon libraries. Report what is missing.

Deliver:
- `docs/m10/styles-fields.md`: each style and the fields it sets differently from vega, as a checklist the stage 2
  agents fill in;
- a unit test that every style const (once they exist) sets every field. A const missing a field does not compile.

## Stage 2: STY-<NAME> (one engineer per style, at most three at once)

Each style adds `crates/shadcn/src/design/<name>.rs` with its const, filled from the upstream sheet and the stage 1
checklist, and exports it. A field that turns out to be missing is added for all eight in a minimal hunk; tell the
orchestrator first, because three agents share `design.rs` and `design/parts.rs`. Then:
- run `run.sh --style <name>` over every page, light, then fix the largest gaps first;
- write `crates/shadcn/verdict/baseline/<name>.tsv` and the style's line in `floor.tsv` at the score reached;
- record deliberate deviations in `better.tsv`;
- target ≥ 99. At the round cap, a demo still below 99 gets an issue with its score and the cause.

The style must not move vega or another finished style: run the vega verdict on any demo whose component you touched.

## Every task

- Tests of the components you touch pass plain and with `GUI_COLD_CHECK=1`.
- Switching style at run time does 0 renders. Add or extend a scenario that switches from vega to the style.
- `python3 tools/score.py --measure` exits 0, and `tools/check.sh` passes.
- Disk: `/Volumes/Build` has about 7 GiB free, and one style's full verdict writes about 600 MB. Check
  `df -h /Volumes/Build` before each full run. Once its scores are recorded, delete your own style's PNG output
  under `target/shadcn-verdict/<name>/`, keeping only the report. Stop and tell the orchestrator if free space
  falls below 3 GiB.
- Quiet machine rules apply to the bench, not to the verdict.
- Don't commit; the orchestrator commits after review.
