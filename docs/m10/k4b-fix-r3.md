# [guard:K4b r3] K4b fix, round 3 (last round under cap 3)

Results of round 2:
- Kept Opus: PASS. All of its round-1 findings are FIXED.
- Kept Codex: 2 FIXED, 2 CHANGED (/tmp/m10/k4b-codex-r2.md).
- Fresh Codex: FAIL (/tmp/m10/k4b-codexh-r2.md).
- Fresh Opus: FAIL. Its findings are quoted below.

The saved Codex probes are listed in those reports.

FIRST STEP: add every repro below to access/bound.rs as a permanent test (or to the matching layout test), and show that it fails.

## A. Attribute bindings run before the node's interaction is bound (Opus hunt 1, architectural, breaks cold parity)
- In `resolve_own` (patch.rs:478-491), the AttrBinding runs first. `self.resolve` (patch.rs:500) binds the handle and writes its flags only after that (1096-1115).
- An attribute closure that reads `i.disabled()` / `i.focused()` therefore subscribes to the early-read BIND signal (interact.rs:384-411). In the cold frame, binding then bumps the live BIND (interact.rs:502-504), and the cold check fails with "a cold frame wrote live state ... signal made at interact.rs:406".
- The rule at patch.rs:1087-1090 says flags are written before the bindings read them. Style bindings follow it.
- Fix: define one order and enforce it:
  1. bind the handle and write the flags that do not come from attributes;
  2. run the attribute phase;
  3. write the flags that come from attributes, such as `disabled`;
  4. run the style phase.
  The aim is that no binding ever reads an unbound handle. Record the order in a comment at the one place it lives.
- Repros:
  - `.interaction(i).disabled(true).role(Button).aria_label(move || format!("d{}", i.disabled()))` with cold check on. Expected: label "dtrue", no fault.
  - The same shape with `.focusable().aria_selected(move || i.focused())` and a Tab press.
  - Control: the same read from a `.background(..)` style binding.

## B. A panicked binding reruns on every unrelated resolve (fresh Codex 1 + Opus OOS 4, systemic: also text_bound)
- binding.rs:57-63: after a first run panics (no memo yet), or after a new closure panics, `Tracked` reruns it at every resolve of its node. Changing `aria_expanded` reruns a panicked `aria_selected` closure, which panics again.
- Fix it once in `Tracked`, so every binding kind (attribute, text, style, draw) is covered:
  - a run that panicked keeps the reads it made before panicking;
  - it reruns only when one of those reads changes, or when its closure is replaced, as the doc promises.
- Repros:
  - Opus `first_run_panic_does_not_rerun_on_unrelated_resolve`, plus the same for text_bound.
  - Codex's aria_expanded / aria_selected case.

## C. The virtual row index reads the role by calling the role closure a second time (kept Codex CHANGED, fresh Codex 2, Opus 2)
Three symptoms:
- After a role closure panics once, AccessKit reports a heading with row index 0.
- A row whose fixed role is Row but whose bound role panics loses its index.
- A bound non-row role overwrites the row's own fixed `aria_row_index(7)` with None.

Root cause: `row_wrapper` (virtual_list.rs:2399-2412) derives the index by re-running `role()`, instead of using the role the node actually resolved to.

Fix:
- The index decision uses the node's RESOLVED role. That is the value the attribute phase settled on, including the value held after a panic.
- The list's index never replaces an index the row itself set.
- One option: the attribute phase gets a derived attribute, "row index if the resolved role is a row role". It reads the resolved role value inside the resolve and never calls the closure again. Any shape is fine provided the role closure runs once per change.

Repros:
- Codex's transient-panic heading case.
- Fresh Codex's fixed Row plus panicking bound role.
- Opus `virtual_row_bound_nonrow_role_keeps_own_index`, which expects Some(7) for both fixed and bound.

## D. The relation rule (kept Codex CHANGED + Opus nit)
Today `controls(A).controls(|| vec![B]).controls(C)` gives [A, C]. The closure is dropped and A survives, which matches neither reading of the doc.

Decision: the list is built in call order.
- A fixed call appends.
- A closure replaces everything before it with its output.
- Fixed calls after a closure append to the closure's output.

So the example gives [B, C]. Implement this, fix the doc at element.rs:1852-1855, and add a test for each of the four relation setters, or one shared test.

## Paths and limits
- K4c now holds crates/gui/src/list, but EM D015/D018 let you edit virtual_list.rs::row_wrapper. Keep that edit minimal, and tell me if you need more of list/.
- layout/binding.rs is yours for B.
- Never run cargo while another cargo is running; K4c builds too.
- This is the LAST round. If A needs a redesign of the interaction ordering beyond patch.rs/interact.rs, stop and report the evidence.

## Checks
- fmt;
- clippy --workspace --all-targets -D warnings;
- gui lib access:: layout:: list:: element:: motion::, plain and with GUI_COLD_CHECK=1;
- kept_closures and process_state;
- primitives and the shadcn lib;
- revert proofs for A, B and C.
