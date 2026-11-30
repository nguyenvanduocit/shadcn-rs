You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn). The work is in the uncommitted working tree on master.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file. Do not change git state, run cargo clean, or create extra target dirs. Disk is tight, so build only what you need. Another pipeline (S9B) may touch shadcn style files: design/*.rs, input*.rs, field.rs, card.rs, carousel.rs, calendar.rs, number_field.rs, radio_group.rs, textarea.rs, native_select.rs. Their style values are not this round's. If the build breaks briefly, wait and retry.

TESTING LIMIT (D106, minimal testing). Run only narrow targets: the test files named below, your own repro target, and single test filters. Never run `cargo test --workspace`, the stress suite, the bench, or a full verdict.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, expected result and actual result.
3. A run of that repro, with the observed output pasted. To run it you may create ONE file, `crates/<crate>/tests/repro_<your-tag>.rs`, as an integration test on the public API. Run only that target (`cargo test -p <crate> --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro as a unit test (naming the module it belongs in) and mark it "not run: needs private API". It still needs the full code path.

A finding without a run repro is at most PLAUSIBLE, never IMPORTANT. Performance numbers are not evidence this round: the machine is loaded. If a repro does not reproduce, say so plainly and drop the finding.

SCOPE (MVP first, D104). This task is the vertical slice of the run-once model (ADR-0026, ADR-0037). It has three parts:
- tabs and select, run-once, through gui, primitives, shadcn, the docs demos, and tests;
- a virtual-list page;
- the engine pieces they need: `gui::component::once`, element/members changes, and layout attrs/write.

Rank a finding IMPORTANT only if it is a real bug inside that scope that an app would hit: wrong behaviour, a lost or corrupted value, a panic, a leak that grows, focus or keyboard broken, a wrong mount/dispose count, or a mismatch with the cold rebuild (GUI_COLD_CHECK=1). Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it panics, calls back into the engine, is disposed while running, or answers late. App code built to defeat the engine is not: mem::forget on an engine guard, interior mutability hidden in an immutable value, and the like. For those, check only that a fault names the cause.

TEMPORARY CODE (AGENTS.md "Bridge rule"). A defect that exists only on the legacy render path, or only where the legacy and run-once paths meet (the shared mount, Waiting, the exit ghost, PathSeg chains, motion::inert), is OUT-OF-SCOPE with the note "bridge, K8". The exceptions are a defect that blocks a migrated component (tabs, select), corrupts state the run-once path reads, or fails a local test.

ALREADY KNOWN, do not re-report (owner K8):
- the select list's open/close animation does not play, because the list sleeps instead of mounting;
- an item-aligned list re-places itself one layout pass late after its scroll-up button appears;
- a run-once body whose root is a control node is placed in an implicit box (issue 103 area);
- list::view::tests::a_sort_refused_after_a_splice_is_built_again is a pre-existing flake.
A sub-visible verdict difference (98 vs 99) is not a finding.

CLASS. Tag every finding with a class:
- systemic: the same kind of bug in many places;
- architectural: a design flaw whose fix is a redesign;
- long-term: grows with scale or time;
- minor.
For each systemic or architectural finding, name the root cause in one line.

Review SLICE round 1 (first review). Files: crates/gui/src/component.rs, crates/gui/src/component/once.rs, crates/gui/src/component/slice_tests.rs, crates/gui/src/element.rs, crates/gui/src/members.rs, crates/gui/src/layout/attrs.rs, crates/gui/src/layout/write.rs, crates/gui/src/lib.rs; crates/primitives/src/{tabs,select,listbox,roving,collection}.rs, crates/primitives/tests/{slice,structure,laid_out_alloc}.rs; crates/shadcn/src/{tabs,select,command,dropdown_menu}.rs, crates/shadcn/tests/{slice,slice_measure,initially_open,parts_need_roots}.rs; callers in crates/shadcn/examples/docs/pages/* and crates/shadcn/examples/stress/scenes.rs. Plan: docs/m10/slice-plan.md. Use `git diff HEAD -- <file>` to see the changes.

Claims:
1. `gui::component::once`: a run-once component body runs its setup once. Reads after setup re-run only the bound node/attribute, never the body.
2. Tabs (primitives + shadcn) are run-once. Panels keep or unmount per policy. Switching tabs re-runs no body; roving focus and arrows work.
3. shadcn select is `select(bind, |cx| [cx.value(..), cx.content(|c| [c.group, c.item(v,l), c.label, c.separator])])`, built once on the primitives parts. Single or multiple comes from the bind type (Option<String> / Vec<String>). The list is one layer that sleeps while closed. Highlight, the chosen check and the trigger value update in place. The item-aligned list lines up on a key per item.
4. Opening and closing a select three times (click and Escape) mounts 3 items once and disposes 0 (shadcn/tests/slice.rs `opening_and_closing_a_select_mounts_no_option`). Click picks and the trigger shows it. Keyboard Tab/ArrowDown/ArrowDown/Enter picks. A select inside a kept tab panel works.
5. Callers migrated. Calendar's list rebuilds from the locale signal. The button_group trigger reads the currency signal.
6. All named test files pass plain and with GUI_COLD_CHECK=1. Workspace build, fmt and clippy are clean.

Look for:
- The classes in docs/failure-classes.md this change touches. Probe at least: identity and keyed diffing (item keys, chosen item moves); presence and sleep/wake of the list layer; dispatch and focus (keyboard, Escape, focus return to the trigger, typeahead); reactive (a read that re-runs the whole body, a stale bind, a write during setup); disposal (select or tabs unmounted while open, a bind dropped while the list sleeps, a panicking callback in on_open_change or on_value_change).
- Multiple select: toggling, the trigger text, and the controlled `.open(..)` against user clicks.
- A bind changed from outside while the list is open or asleep: is the check/trigger correct on the next open?
- Steady state: does an idle open select or a tab switch allocate per frame or grow without bound? Use a counter in a repro, not timing.
- Whether each claimed test would still pass with its feature removed.

You may run, for example:
cargo test -p shadcn --test slice; cargo test -p shadcn --test initially_open; cargo test -p shadcn --test parts_need_roots; cargo test -p primitives --test slice; cargo test -p gui --lib component::slice_tests; cargo test -p gui --lib component::once; and each with GUI_COLD_CHECK=1. Single filters only.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. For each important finding give its class, the code path (file:line), the repro code, and the repro output (or "not run: needs private API"). Confirm your repro file is deleted. Be concise.
