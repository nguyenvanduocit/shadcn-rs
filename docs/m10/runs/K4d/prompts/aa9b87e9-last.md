You are run by the sup supervisor on task K4d (Exit and presence under control nodes). It reads only the contract files it names (under docs/m10/runs/K4d); chat text never moves the task. A turn that ends without the named file gets a reminder, and after 2 the run stops for the owner.
STRICTLY READ-ONLY: do not edit any repo file or change git state. The single exceptions are the one repro test file your prompt names (delete it before you finish) and your result file.
Other agents edit this checkout at the same time; if the build breaks briefly in their areas, wait and retry.
Evidence: no finding rests on reasoning alone. IMPORTANT needs the code path (file:line per step) and a repro that ran, with its output. A performance finding needs a measured number.
Scope of the task under review: Exit and presence under control nodes, as the brief docs/m10/k4d-sup-closeout.md defines it.

[guard:K4d r4] You are an independent code reviewer. Repo: the current directory (Rust GPU GUI library; crates gui <- primitives <- shadcn), uncommitted working tree.

Read .claude/skills/review/SKILL.md section 2 for the full brief rules; this prompt fills them in.

Write your repro test as crates/<crate>/tests/repro_k4d_claude.rs, run only that target, and delete it before you finish.

Other agents are editing K4e (crates/gui/src/access, crates/gui/src/access.rs, crates/gui/src/component/control/tests.rs, crates/gui/src/component/tests.rs, ...); failures there are not this round's.

IMPORTANT only for a real bug or performance problem inside the task's scope, with a repro that ran. Without a run repro it is at most PLAUSIBLE.

Review K4d round 4 (fix round after a prior review). Files: crates/gui/src/component/control.rs, crates/gui/src/component/presence.rs, crates/gui/src/element.rs, crates/gui/src/layout/mod.rs, crates/gui/src/layout/patch.rs, crates/gui/src/layout/write.rs, crates/gui/src/mailbox.rs, crates/gui/src/port.rs, crates/gui/tests/cell_fields.rs, crates/gui/tests/k4d_presence.rs, crates/gui/tests/obligations.rs, docs/adr/0036-user-code-is-entered-through-one-gate-that-asks-its-owner.md, docs/issues.tsv (follow-up entries through guard.py), docs/m10/runs/K4d/r4-review.md, docs/m10/runs/K4d/r4-report.json, docs/m10/runs/K4d/cell-isolation.output, docs/m10/runs/K4d/cell-isolation-rerun.output, docs/m10/runs/K4d/mailbox-end-isolation.output, docs/m10/runs/K4d/obligations-cold.output, docs/m10/runs/K4d/d058-red.output, docs/m10/runs/K4d/d058-narrow.output, docs/m10/runs/K4d/d058-fmt.output, docs/m10/runs/K4d/d058-clippy.output, docs/m10/runs/K4d/d058-clippy-final.output, docs/m10/runs/K4d/d058-clippy-passed.output, docs/m10/runs/K4d/d058-verify.output, docs/m10/runs/K4d/d058-check.output.

Claims:
1. Stamped output roots are checked after final placement, with frozen binding ownership preserved on all descendants. Red first and green after: a_hidden_descendant_does_not_end_its_rows_visible_exit, a_spliced_row_keeps_exiting_with_only_one_root_placed, a_hidden_deferred_sibling_does_not_end_the_in_flow_exit, a_placed_deferred_sibling_keeps_the_row_alive and an_unbuilt_deferred_exit_ends_under_a_hidden_declarer.
2. Nominations are sparse, pass-local and deduplicated. A clean visible sibling remains indexed, and abandoned passes publish nothing. exit_visibility_queries_only_nominated_roots checks a quiet update with zero and 1000 unrelated nodes and zero idle queries. an_offstage_row_does_not_end_another_rows_exit preserves separate ownership.
3. Audited all 13 reported cell fields and documented the exact guards. a_last_sender_let_go_of_in_a_check_rings_after_the_switch_back now also checks Bell.ended before and after live release. no_field_holds_a_cell_a_check_could_write_live passes in both modes.
4. Held mailbox and port counters use Ends; Holding and Homes unwind locally; Off is in a test-only submodule. every_drop_is_classified_and_none_does_engine_work passes in both modes, along with held-work teardown and fork-isolation coverage.
5. Integrated checkpoint requires the existing K4e hunks in element.rs and layout/{mod,patch,write}.rs, their layout identity/referee/binding/motion/scroll/layer prerequisites, and the coordinated mailbox/window integration. r4-review.md details the ownership and dependencies. The integrated checkout compiled; there is no staged checkpoint.

Look for: every class in docs/failure-classes.md the change touches (say which you probed); whether each test would still pass with the fix removed; ordering and reentrancy; allocation on steady frames; unbounded growth; panic safety.

Result: write docs/m10/runs/K4d/r4-review-claude.json and stop:

```json

{"verdict": "PASS" | "FAIL", "findings": [{"severity": "important" | "plausible" | "nit" | "out-of-scope", "class": "systemic" | "architectural" | "long-term" | "minor", "failure_class": "<a named class, or NEW:<name>>", "title": "...", "path": "file:line", "repro_ran": true, "repro_output": "pasted output", "detail": "code path and repro code"}]}

```

Verdict is PASS when there is no IMPORTANT finding. Confirm the repro file is deleted.