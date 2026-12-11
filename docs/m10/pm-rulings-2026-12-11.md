# Product-manager rulings, 2026-12-11

Answers to section 2 of `issue-burn-2026-12-11.md`. Each is a row in `docs/decisions.tsv`.

| Item | Ruling | Decision |
|---|---|---|
| 664 WEB spike | Scheduled after tiers 1-4, before chatcn. Measure-only spike, docs-showcase goal only. No native budget may rise; hot-path edits need a performance-dx-lead ok. Issue stays open until the spike note lands. | D342 |
| 289 React examples | Out of scope for the first release. Closed as won't-do for now. Reopen on field data naming a variant. | D343 |
| 898 | Un-parked, small task after the tier-3 telemetry tasks (-29% App Data bytes at the 42 ns tick). Performance-dx-lead picks the quantum. | D344 |
| 915, 916, 924 | Closed as won't-do with reopen conditions (above 120 Hz data; a month of field data; convenience only). | D344 |
| BUILD-SPEED 966-974 | Stays parked: the user's explicit park outranks the general mandate. The orchestrator asks the user once to un-park 966-971. PM recommends yes. | D345 |
| Chatcn CC1-CC15 | Stays last. Ask the user before any chatcn task. CC15 scope is ruled when chatcn resumes. | D346 |
| Queue order | Engine before ports; LIST-HEAP-GROWTH (34) moves after TREE-GREEN-2; SHAPE6-FLOORS moves after tier 2; BUILD tasks 2-5 removed until un-parked. | D347 |
