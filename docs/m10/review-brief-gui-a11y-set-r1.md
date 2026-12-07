You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn ← chatcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-A11Y-<your tag>`. RAM is tight: chatcn test builds are huge (~2 GB link); build chatcn tests at most once. Other agents edit right now: ENGINE-COMMIT (crates/gui/src/gpu, compositor, paint.rs, layout/*, motion.rs, chunk/), CHART-SIGNED (crates/shadcn/src/chart.rs), chatcn batches (app_builder, writing, safety). Failures there are not this round's.

EVIDENCE. Every IMPORTANT finding must carry: (1) the code path, file:line for each step; (2) a repro test given in full with inputs, expected and actual; (3) a run of it with output pasted. You may create ONE file `crates/gui/tests/repro_<tag>.rs` (or in shadcn/tests), run only that target, paste output, DELETE it before finishing. If it needs crate-private API, give it as a unit test and mark "repro not run: needs private API". Without a repro a finding is at most PLAUSIBLE. Performance findings need a measured number.

SCOPE. GUI-A11Y-SET (design: docs/m10/design-2026-12-07-gui-gaps.md GUI-A11Y-SET section; research docs/research-2026-12-07-a11y-set.md): setters on every node kind, value or closure, bound in the a11y phase: aria_busy, aria_sort (None removes in place), aria_keyshortcuts, lang (effective tag carried down the access walk and sent on every node and text run beneath, since AccessKit adapters do not inherit). A change re-sends only the changed node (lang: its subtree). shadcn Button forwards aria-controls and the new setters. Chatcn/shadcn callers adopt them. IMPORTANT = wrong accessibility tree (stale or missing attribute, wrong lang inheritance after moves/removal, attribute left after removal), a delta that re-sends too much or too little, a cold mismatch, a binding/allocation cost on nodes that do not use the setters, or a caller that now reports wrong semantics.

USER CODE threat model (AGENTS.md): ordinary wrong app code (panicking closures, re-entry, disposal mid-flight) in scope.
CLASS each finding: systemic / architectural / long-term / minor.

Review GUI-A11Y-SET round 1 (first review). Files: crates/gui/src/element.rs, access.rs, access/bound.rs, access/set.rs (new), crates/shadcn/src/button.rs, crates/shadcn/examples/docs/pages/table.rs, examples/docs/showcase/data.rs, docs/api/{gui,shadcn}.txt, and the chatcn callers + tests in the task's claimed paths (`python3 .claude/guard/guard.py status`).

Claims:
1. busy_sort_and_key_shortcuts_tell_their_node_alone: seven edits each run one binding and send one node, 0 mounts/unmounts/moves/layout/paint.
2. a_sort_cleared_is_removed_in_place.
3. seeded_attribute_edits_match_a_cold_build_and_the_model (moves rows between lang scopes); the_model_referee_catches_a_tag_not_carried_down shows the referee catches a broken variant.
4. values_and_unused_setters_bind_nothing: A11Y-SET-MEASURE mount_bindings=1 edit_bindings=1 setter_bindings=0.
5. gui access:: 70 passed plain and cold; 111 chatcn caller tests passed plain and cold.

Look for: lang inheritance when a subtree moves under a different lang scope, when the scope's lang changes, when a node with its own lang is removed, text runs created after the lang was set; aria_sort None then Some again; busy toggled rapidly within one turn; setters on nodes that are not focusable or are inside layers/portals; the delta size (does lang re-send more than its subtree?); whether each test would fail without the change; AccessKit mapping correctness (aria_sort values, keyshortcuts string pass-through); every class in docs/failure-classes.md touched (say which you probed).

You may run: `cargo test -p gui --lib -- access::` (plain and GUI_COLD_CHECK=1), your repro, and at most one filtered chatcn caller run (`cargo test -p chatcn --features gallery --test it <filter>`). Never a full suite.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope, each important with code path, repro code and output. Confirm your repro file is deleted. Be concise.
