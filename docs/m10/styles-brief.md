# STYLES: the seven remaining styles (plan S11; the user, 2026-12-02)

**Goal.** shadcn-rs ships all eight upstream styles, not only vega: nova, maia, lyra, mira, luma, rhea and sera, each
a `Design` const next to `VEGA` (ADR-0022). An app switches style at run time with 0 renders. Each style is judged
against its mapped shadcn React Radix example or Vue fallback in Chrome with `crates/shadcn/verdict/run.sh --style <name>` and reaches ≥ 99/100 over the same
demos vega does (plan `docs/plan-2026-11-21.md` §M10 S11, target table).

Sources:
- `docs/research-2026-11-21-style.md`: §3.4 and §3.8 list where the eight styles differ by role and by hook;
  §7.4 lists the `Design` fields.
- ADR-0022: no const is built from another, and a shared value gets a name.
- Read native design values from the React style sheets at 45bbf9ba. The verdict fetch script
  installs these in `react/.shadcn-ui` and the sheets for Vue fallback captures in `.shadcn-vue` (d1bf1b3a).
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

Under D186, check every prospective field against the eight pinned React sheets and the existing scale and role in all eight. Put the component's space key in its implementation. A residual needs an architecture decision and a row in `crates/shadcn/src/design/residual.tsv` before it can enter a preset. The shape test checks registry coverage for every built style.

## Stage 2: STY-<NAME> (one engineer per style, at most three at once)

Each style adds `crates/shadcn/src/design/<name>.rs` with its const, filled from the upstream sheet and the stage 1
checklist, and exports it. A field that turns out to be missing is added for all eight in a minimal hunk; tell the
orchestrator first, because three agents share `design.rs` and `design/parts.rs`. Then:
- run `run.sh --style <name>` over every page, light, then fix the largest gaps first;
- write `crates/shadcn/verdict/baseline/<name>.tsv` and the style's line in `floor.tsv` at the score reached;
- record deliberate deviations in `better.tsv`;
- target ≥ 99. At the round cap, a demo still below 99 gets an issue with its score and the cause.

The style must not move vega or another finished style: run the vega verdict on any demo whose component you touched.

## Update 2026-12-03 (D185, D186), which supersedes the Vue references above

- **Reference.** Verdict compares with shadcn React (D185). Read style values from the React sheets in
  `references/shadcn-ui/apps/v4/registry/styles/style-*.css` (pin 45bbf9ba), not from `.shadcn-vue`. Vue stays the
  fallback only for components React lacks. Demos whose content or frame differs from the React example are a
  separate docs migration (`crates/shadcn/verdict/react/demo-diff.tsv`), not a style gap.
- **Design shape (D186, `docs/m10/design-shape-review.md`).** Until STY-SHAPE lands:
  1. Read the cell in all eight React sheets before adding a field.
  2. If the eight values equal an existing role (`spacing.*`, `density.menu.item`, `corners.*`, `text.*`, `size`) or
     a derivation, read that instead.
  3. A compact-tier value (vega, maia, luma, rhea, sera against nova, lyra, mira) may still become a field. Put it
     in the component's own struct, never in `Density`, `Spacing`, `Elevation`, `Field` or `TextRoles`, and never
     flat on `Parts`. Start its doc comment with `Ladder: space s<vega step>.`
  4. Use typed values only: no `Option` and no nested arrays.
  5. In your hand-off, list each new field with its eight values.

  A new field still needs the orchestrator's OK. STY-SHAPE consolidates after the nova, maia and lyra baselines and
  before mira, luma, rhea and sera start.

## Shared component edits (orchestrator, 2026-12-02)

Nova's first run (79/100, 162 demos below 99) showed that many components still hardcode a vega value instead of
reading `Design`. The fix is the same for every style, so:
- **A component file has one owner at a time.** Ask the orchestrator to claim it for your task; first come first
  served. While you hold it, you fix that component for all styles, not only yours: replace each hardcoded value
  with a `Design` field (vega's value unchanged), and set the field in every existing style const from its upstream
  sheet. That is a minimal hunk in another style's file; tell the orchestrator, who relays it to that style's owner.
- **Shared files** (`design.rs`, `design/parts.rs`, other styles' consts, `floor.tsv`, `better.tsv`, the docs STYLES
  table): small Edit hunks only, re-read just before editing, never rewrite.
- Another style hitting a component you hold sends its gap to you through the orchestrator.
- Release the claim (tell the orchestrator) once the component reads `Design` and vega is unchanged on its demos.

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
