# K1 review, round 2 of 3

Read /tmp/m10/k1-review-brief.md for the rules, which are unchanged. It is STRICTLY READ-ONLY. Other agents are editing gpu/, compositor/, window.rs, paint.rs, motion.rs, app.rs, primitives and shadcn, so the main-tree build may break in gpu/. If it does, review by reading, and run only tests that build.

Round 1 had two reviewers: Codex FAIL (3 important) and Opus PASS (minor items). The implementer then made these fixes, in crates/gui/src/{value.rs, layout/binding.rs, layout/patch.rs, layout/write.rs, layout/tests.rs}:
1. In patch.rs, a node whose last binding went releases `ex.style_binding`.
2. `unbind` clears the tracker when `mounted.take().is_some() || node.has_deps()`.
3. `StyleBinding::get` takes the memo out at the start and puts it back only on success.
4. `LayoutTree::layout` runs the pass under `catch_unwind`. On a panic, `forget()` empties the whole tree (root, layers, Extras, maps, frame, marks) and the panic resumes, so the next pass builds from scratch.
5. The equality-cutoff contract is documented on `Mounted::eval`.
6. `bind`/`is()` is skipped when `same_ops` holds and the mount is occupied.
7. `IntoValue::into_setting` now has a default implementation going through `into_value`. The built-in impls override it.
8. `Bindings::fixed` takes `&T`. `into_setting` has a `keep` argument: with no `Bindings`, the closure runs immediately.

New tests:
- `a_node_whose_last_binding_went_reads_nothing`
- `a_pass_that_panics_leaves_the_tree_as_a_fresh_one`
- `a_binding_or_restyle_that_panicked_runs_again_at_the_next_resolve`
- `a_binding_built_again_runs_its_new_closure`

## This round
1. Is each round-1 finding resolved correctly?
2. Did the fixes introduce new important problems? Look in particular at:
   - `catch_unwind` plus `forget()`: unwind safety, `AssertUnwindSafe` soundness, state outside the tree (compositor scroll identity, focus, motion, a11y keyed by path) that is left pointing at a forgotten tree, double panics, and the cost on the non-panic path.
   - The `keep` argument and the immediate-run path: does a closure that runs at once still get tracked where it must be? Is a cold build affected?
   - Whether the default `into_setting` is a hidden extra allocation on any real path.
3. Do not re-raise resolved items. Report new findings only if they are important, or nits within K1's scope.

Classify each finding as systemic, architectural, long-term or minor. Give PASS or FAIL, then the findings with file:line. Be concise.

