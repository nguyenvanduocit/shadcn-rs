# [guard:K4b r2] Review brief: K4b round 2

Code review of a Rust UI toolkit (nothing security related). Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. K4b is in commit 7952135, plus any later working-tree changes. Read the round-1 brief /tmp/m10/k4b-review-r1-brief.md (rules, claims) and the round-2 fix brief /tmp/m10/k4b-fix-r2.md.

## Rules
Same as round 1:
- Read-only.
- You may write one repro file at crates/<crate>/tests/repro_k4b2_<you>.rs. Delete it after.
- No git writes. CARGO_BUILD_JOBS=4. One cargo command at a time.
- IMPORTANT findings need a repro that has run. Tag each finding systemic / architectural / long-term / minor.

## What round 2 claims
- A: `hide()` (layout/patch.rs:322) hands over every tracker through `Extra::trackers()` / `Extra::take_waits()` (layout/mod.rs). This covers any binding kind.
- B: `AttrBinding::resolve` (layout/attrs.rs) pairs runs by attribute name. A value held over a panic is keyed by name.
- C: `Common.attrs` and `bound_attrs` are private (element.rs:257). Only the resolve reads them, through `attrs_to_resolve()`. `role_given()` serves code that decides by role. The virtual-list row index follows a bound role (virtual_list.rs:2399). A lint lists the allowed readers: `only_the_resolve_reads_a_nodes_fixed_attributes`.
- D: `aria_hidden` takes `IntoValue<bool>`. `labelled_by` / `described_by` / `controls` / `owns` take `IntoValue<Targets>`. Fixed calls add up. A closure gives the whole list and replaces what came before it. Lints: `every_attribute_setter_is_listed`, `every_attribute_setter_takes_a_closure`.
- Nit: `aria_pos_in_set` reports nothing until both parts have a value.
- New kept-closure entries: `Def.read`, `HeldWrite`, `AttrOp`, `RoleGiven::Bound`, in tests/kept_closures.rs and tests/process_state.rs. Judge whether "runs inside its own window's layout, no Stored needed" is true.
- Tests: crates/gui/src/access/bound.rs (20 tests).
