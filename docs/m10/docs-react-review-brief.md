# DOCS-REACT r1 review brief (port lane: one Codex review, IMPORTANT findings only, cap 2)

**Scope.** DOCS-REACT's uncommitted work: the gallery fixtures follow their React examples (D185). The brief and
results are in `docs/m10/docs-react-brief.md`.
- `crates/shadcn/examples/docs/pages/` (fixture rewrites; Tabler SVGs in `pages/icons/` with `LICENSE-tabler.txt`),
  `showcase_tests.rs` and `showcase_tests/`.
- `crates/shadcn/verdict/react/{demo-diff.tsv,demos.tsv,map.test.mjs,mount.tsx,README.md,vega-drops.tsv,missing.tsv,style.css}`,
  `verdict/{fetch.sh,vite.config.ts,package.json,package-lock.json,main.ts}`.
- The capture-timing hunk in `crates/shadcn/examples/docs/verdict.rs` (~133–158; the comparator hunks there are
  STY-LYRA's, out of scope).
- DOCS-REACT's rows in `crates/shadcn/verdict/baseline/vega.tsv`.

Out of scope: `crates/shadcn/src`, `crates/gui`, the style tasks' presets and baselines (nova/maia/lyra),
the navigation-menu motion issue (GUI-MOTION-VIEWPORT).

**Rules.** Read-only. A PoC goes in a new `crates/shadcn/tests/poc_docs_<tag>.rs` and is deleted before you report. No
stash, restore, reset, clean, branch, worktree, /tmp or other target dir. Narrow tests, plain and with
`GUI_COLD_CHECK=1`. Use `VERDICT_PORT=5360` for any verdict run. Don't run the full 389-demo survey; sample.

**Probe**
1. **Fixtures state what React states.** Sample at least 10 migrated fixtures against their `.tsx` in
   `crates/shadcn/verdict/react/.shadcn-ui`. Any measured browser value (px widths, offsets, colours) written into a
   fixture that the React example does not state is IMPORTANT: it makes the score hide a component gap.
2. **Scores are honest.** For a sample of risen rows, rerun vega and confirm the new floor. Check that no floor in
   `baseline/vega.tsv` went down without an orchestrator-approved note (the approved ones cite D185 and an issue).
3. **Capture timing.** CarouselPlugin's first-slide capture in both backends: deterministic (same result on rerun),
   not dependent on machine speed, and it doesn't disable autoplay or change the shipped demo's behaviour.
4. **Scenario tests and motion labels.** The docs scenario tests that changed still test behaviour (not weakened to
   pass); `motion_check.rs` click labels match the new pages.
5. **Supply chain.** `package-lock.json` pins the form libraries to the versions in shadcn's `apps/v4/package.json`;
   `run.sh` installs with `npm ci`; the Tabler SVGs are verbatim with the licence.
6. **No per-row work.** No fixture adds per-row reactive reads (docs/navigate 388, sort 406, filter 1197 unchanged).

**Verdict:** PASS, or IMPORTANT findings, each with a code path and a repro you ran. Write it to
`docs/m10/docs-react-review-codex.md`.
