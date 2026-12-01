# Legacy tests to remove with K8

## crates/gui/tests/components.rs

- `a_parent_restyles_a_components_root_through_every_render` requires the child render to replace its output before checking the parent override.
- `a_panic_as_props_are_passed_leaves_the_childs_props_in_place` tests the legacy prop comparison transaction.

## crates/gui/tests/dispatch_turn.rs

- `a_props_comparison_that_panics_leaves_the_child_as_it_was` checks instance and output retention across a panic in legacy props equality.
