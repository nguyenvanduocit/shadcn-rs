# [guard:K4b r2] K4b fix, round 2 (cap 3)

Both reviews FAILED and agree on three findings. Sources: /tmp/m10/k4b-codex-r1.md (probes in /tmp/m10/k4b-codex-runtime.rs and k4b-codex-api.rs). The Opus report is quoted below.

FIRST STEP: make every repro below a permanent test in crates/gui/src/access/bound.rs, and show it failing.

## A. hide() drops the attribute binding's subscription (Codex 1 = Opus I1, systemic)
- Code: patch.rs:322-330 `hide()` hands the parent only the resolve tracker's reads and `style_binding`, then releases the node's extra data (line 384). The trackers in `attr_binding` are not handed over, so a node hidden by its own bound `disabled` never returns.
- Root cause: hide enumerates per-node binding kinds. The next binding kind would break it again.
- Fix: hide hands over every tracker the node owns through ONE list or method, for example "all trackers of a node". Any new binding kind must be covered without editing hide. Prove it with a test that hides through each binding kind: style, attribute, text, and draw if it applies.
- Repros: Opus `r9_hidden_by_own_bound_disabled_comes_back` (shape: `.interaction(i).disabled(off).display(move || if i.disabled() { None } else { Flex })`, then disable and enable; compare fixed with bound). Codex `disabled_child_that_hides_can_return`.

## B. A run is reused across different attributes (Codex 3 = Opus I2, systemic)
- Code: attrs.rs:88-101 `Run::rebind` pairs runs by position, and accepts the match when the value type is equal (line 94). It does not check `AttrOp.name`. On a panic, line 110 then writes the old attribute's held value through the new attribute's writer.
- Fix: a run's identity is the attribute, not its position. When the attribute differs, the run starts with no memo, and the panic path uses the new definition's fixed fallback or nothing.
- Repros: Opus `r5_a_panicking_new_binding_does_not_inherit_another_attributes_value` (render switches `.aria_selected(|| true)` to `.aria_expanded(|| -> bool { panic!() })`, expects None). Codex `panicking_new_property_cannot_borrow_previous_property_value` (with a fixed `aria_expanded(false)` fallback, expects Some(false)).

## C. Build-time readers of fixed attributes miss bound values (Codex 2 = Opus I3, systemic)
- Code: virtual_list.rs:2399-2410 `row_wrapper` reads `c.attrs.semantics.role`, which holds only fixed values. A row whose role is bound gets wrapped, and its index lands on the wrapper.
- Fix:
  - Decide which node carries the row index from the RESOLVED role, so it follows role changes. Alternatively, drop the wrapper decision entirely in favour of a rule that needs no role at build time.
  - Then make the class unreachable. Fixed attributes are not readable from outside the node's resolve: make `attrs` private to element/layout, or add a lint test listing the allowed readers. Sweep gui, primitives and shadcn for other readers.
- Repros: Opus `r8_virtual_row_with_bound_role_is_the_row` (20 rows, fixed role vs bound role; expects `(Some(0), 20)` both ways). Codex `bound_virtual_row_role_carries_index`.

## D. Setters that still reject closures (Codex 4)
- `aria_hidden` (element.rs:1424) takes no value. `labelled_by`, `described_by`, `controls` and `owns` (lines 1791-1812) take only a fixed NodeRef.
- Fix:
  - Make them consistent with the "every aria setter" doc at element.rs:1263. For example, aria_hidden(impl IntoValue<bool>).
  - Relations take a value or closure giving the list of targets, in order. Keep the existing append semantics for fixed calls, or define a replace semantics and document it.
- Also add a compile test: every public attribute setter accepts a closure. Use a list test, or a doctest that the lint keeps in sync.

## Nit
- `aria_pos_in_set` with a bound position that panics on its first run reports 0 (element.rs:1313-1323 `get_or_insert((0, 0))`). Report nothing until a valid value exists.

## Paths
- The four F1b-held files (layout/mod.rs, binding.rs, patch.rs, list/virtual_list.rs) are allowed for K4b by EM D015. Keep your edits minimal there.
- F1b is in round 4 in engine/reactive. Do not touch its areas.
- Note "As built" items for ADR-0026 in your report. The orchestrator writes them.

## Checks
- fmt; clippy --workspace --all-targets -D warnings;
- gui lib access:: layout:: list:: element:: motion::, plain and with GUI_COLD_CHECK=1;
- primitives; shadcn lib;
- the new tests, with revert proof for A, B and C.

Report: what changed (file:line), tests going from failing to passing, revert proofs, checks.
