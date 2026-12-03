# STY-SHAPE review brief (port lane: one Codex review, IMPORTANT findings only, cap 2)

**Task.** Read `docs/m10/sty-shape-brief.md` (with the engineer's results), its spec `docs/m10/design-shape-review.md`,
D186 in `docs/decisions.tsv`, and `docs/m10/styles-fields.md`.

**The claim.** `Design` now holds scales (a `Space` ladder, spacing and density steps), structural switches, and a
registered residual of part fields (`crates/shadcn/src/design/residual.tsv`, checked by `design::tests::shape`).
Class D fields are gone (`Corner::down`, `Corner::inset(px, theme)`, `Leading::Normal`), and twelve unread fields were
removed (inventory filed as issues 356–358). design-leaves went from 477 to 456; there are 201 residual rows and 0
unread. Pixels are unchanged: 1,056 native fixtures and 754 vega script PNGs are byte-identical to the pre-task
renderer. Measure exits 0. A style switch does 0 setups and 0 unmounts.

**Orchestrator rulings already made (do not re-open).** A typed value (TextRole, Tone, Corner, structural enums) is one
atomic leaf for Shape, Shared, Duplicate and the registry. Vue-fallback provenance applies to Number field. Shared role
names are on an explicit allowlist. Residual rows record upstream values even where vega's committed preset drifts
(issue 356). Unread fields are dropped, not wired. Lower browser rows that reproduce on the pre-task renderer keep
their floors and are filed as issue 359.

**Scope.** The uncommitted changes under `crates/shadcn/src`, `crates/shadcn/tests`, `crates/shadcn/examples/docs`,
`docs/api/shadcn.txt`, `tools/check.sh`, `tools/score.py`, `docs/m10/styles-*.md` and the brief. Out of scope:
`crates/chatcn` (another session), `crates/gui`.

**Rules.** Read-only. Repros go in a new `crates/shadcn/tests/repro_shape_<tag>.rs`, deleted before you report. No
stash, restore, reset, clean, `checkout --`, branches, worktrees, /tmp or another target dir. Narrow tests, plain and
with `GUI_COLD_CHECK=1`. Don't run `score.py --measure` or a full verdict; rerun only one or two vega pages to
confirm byte identity, with `VERDICT_PORT=5720`.

**Report IMPORTANT findings only** (it breaks app behaviour or data, or a D186 rule), each with a code path and a repro
you ran. Probe:
1. **Does the gate hold?** Does `design::tests::shape` actually fail when you add an unregistered `parts.*` field,
   a field with fewer than eight upstream values, an Option or a nested array, or a component-named field outside the
   allowlist? Is `parts-unread` really 0, or does a field have only a test or Debug reader?
2. **Registry truth.** Sample about 10 rows of `residual.tsv` against the pinned sheets
   (`crates/shadcn/verdict/react/.shadcn-ui/apps/v4/registry/styles/style-*.css`). Are the values right, and is each row
   really outside the ladder or role it claims to have been tested against?
3. **Same values.** Each moved leaf (class B/C onto `Space`, spacing and density steps) resolves to the same pixel
   value in all four built presets. Byte identity covers vega; check nova, maia and lyra values directly.
4. **Switch.** A run-time switch across the four presets: 0 renders, setups and unmounts, plain and cold.
5. **API.** The `docs/api/shadcn.txt` snapshot matches the code, has no backward-compat shims, and updates its callers.

**Verdict:** PASS, or findings. Write `docs/m10/sty-shape-review-codex.md`.
