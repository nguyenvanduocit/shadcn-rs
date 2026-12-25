# T-418: FLEX-ORACLES
> The seeded flex tests agree with the oracle on every release seed.

- **priority**: medium
- **effort**: M

## Criteria
- [ ] The seeded flex tests agree with the oracle on every release seed.

## Notes

- lane: normal
- status: parked
- round: 0
- note: Numbers 1146, 1157, 1166 and 1200 overlap: they name some of the same seeds.

### Open issues

- #1131 (open, minor) · 2026-12-13 · triage · from IMA-INTRINSIC · owner FLEX-ORACLES: The oracle's inflexible-basis rule is checked against one Chrome sample only. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1146 (open, minor) · 2026-12-13 · triage · from IMA-EDGE · owner FLEX-ORACLES: flex_wrap in release differs from the oracle on 12 seeds, 197 among them. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1157 (open, minor) · 2026-12-13 · triage · from IMA-EDGE · owner FLEX-ORACLES: flex_wrap seed 92: a stretch decision with a percentage width that cannot resolve. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1166 (open, minor) · 2026-12-13 · triage · from IMA-EXTENT · owner FLEX-ORACLES: flex_rows seeds 388, 479 and 948 differ from the oracle in release. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1200 (open, minor) · 2026-12-20 · orchestrator · from FIX-FAILING · owner FLEX-ORACLES: Seeded flex oracles fail on seeds only the release seed count reaches (debug: flex_rows 160, flex_wrap 120 seeds, all green; release: 600/500). First the tests need a seed-range variable so these seeds can be run in debug. Open seeds, first bad commit where bisected: flex_wrap 404 (unknown; /0/0/2/3 width:fit-content text in a wrapping column at MinContent x MinContent: ours 66 = 3 lines at used 57 px, oracle 106 = 5 lines at min-content; a Chrome probe supports ours; open: why the oracle's leaf re-measure does not apply); flex_wrap 197 (b622107f; positions differ 32-76 px, overflow rect); flex_wrap 244 (b622107f; /0/1 100 tall at y 36 vs oracle 110 at y 26); flex_rows 479, 948 (e1d9451f); flex_rows 388 (e3f8bfea); flex_wrap 246 (root height 432.5 vs 452.5), 254 (step 9 root 520 wide vs 462), 322 (/2/6/2 88 vs 108 at MinContent x MaxContent), 365 (root height 910.5 vs 891.5), flex_rows 221, 384: not bisected. Release results predate the flex_columns seed-40 fix (flex.rs base_probes keyword space bounded by max cross; oracle max-content+px max-width rule). Method: bisect with git archive into one reused dir (rsync --checksum), reduce the seed to a hand tree, prove it with a chrome_layout fixture measured by crates/shadcn/verdict/layout.mjs, then fix the engine or add a Chrome-backed oracle rule (tests/common/oracle.rs). | 2026-12-26 triage: re-homed layout->FLEX-ORACLES; kept open, needs a run or a closer read to confirm. It was #966 in docs/issues.tsv, a number the lost board also gave to another issue
