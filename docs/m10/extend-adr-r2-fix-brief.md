# EXTEND-ADR fix round (before review r2), 2026-12-12

Task: EXTEND-ADR (engine lane, cap 3; started by the engineering-manager with --force, D404). Docs only: no source edits, no cargo, no git writes. Claimed paths: docs/adr/0052-layout-is-one-public-protocol.md, docs/adr/0053-a-node-has-one-shape-and-any-fill.md, docs/research-2026-12-12-layout-protocol.md, docs/research-2026-12-12-shape-paint.md. Do not edit docs/adr/0027 (L2F-GATES owns it) or docs/failure-classes.md (classes are added when the ADR is accepted).

Review r1: both reviewers FAIL. Reports: docs/m10/review-adr-0052-0053-r1-codex.md and docs/m10/review-adr-0052-0053-r1-claude.md (the Claude file opens with the merge table). Issues: `python3 .claude/guard/guard.py issues EXTEND-ADR` (#1044-#1061, #1064-#1074); each has Gherkin criteria the revised ADR must answer.

## Split

- Layout architect (ADR-0052 + layout research note): 1044, 1045, 1046, 1047, 1048, 1055, 1056, 1060, 1061, 1064, 1065, 1073, and the 0052 parts of 1059, 1070, 1071, 1072, 1074.
- Shape architect (ADR-0053 + shape-paint research note): 1049, 1050, 1051, 1052, 1053, 1054, 1057, 1058, 1066, 1067, 1068, 1069, and the 0053 parts of 1059, 1070, 1071, 1072, 1074.

## Decisions from the orchestrator (binding for this round)

1. **Failure-class numbers (1059).** The register ends at 47. ADR-0052 uses 48-52, ADR-0053 uses 53-55 (more only after 55, and say so in both). Update every internal reference, research notes included.
2. **Transform ownership (1070).** A layout's placement and a node's style transform are two separate nodes of the transform tree: world = parent · placement · style. ADR-0052 defines what a placement may carry (translate always; say whether rotation and scale are allowed, and whether scale is uniform); ADR-0053 consumes any affine from the chain and says how shape, hit, clip, shadow, focus ring and a11y map through it. Both ADRs state the same composition order in the same words.
3. **Cold equality over history (1047, Claude I2).** A faulted user layout or shader answers by a deterministic rule that a cold rebuild also produces (no "last good answer"). Commit is all-or-nothing per node run: a run that faults publishes none of its child placements.
4. **Slow user code (1072).** Both ADRs name the fault for a user layout or shader that exceeds its budget, the frame result it yields, and how replay stays deterministic (the fault decision must be a logged input, not a wall-clock read during replay).
5. **No unsafe, no per-read dyn (1064).** Slots stay typed inside the erased layout (`Vec<L::Slot>` behind one dyn per user-code call).
6. **Honest targets (1055, 1058, 1059).** A multiplier over a peer is claimed only with a measurement plan on the identical fixture; until measured, state the absolute target and the peer's behaviour as read from its source, with file:line.

Where the root cause is architectural (1044, 1045, 1046, 1049, 1051), redesign the rule rather than patching the sentence, and say in a short "r1 → r2" section at the end of the ADR, per issue number, what changed and why. If a finding is wrong, say so with the evidence (file:line) instead of changing the design.

Report back in under 300 words: per issue number one line (changed / disputed with evidence), anything you could not resolve, and the cross-ADR points you assumed from the other architect.
