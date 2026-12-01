# API round 1: freeze the public API (engine lane, cap 3)

Goal: R8 in `docs/release-standard.md`. The public API is a contract users build on, so any change to it is a decision, not a side effect.

## Scope

1. **API snapshot** for `gui`, `primitives` and `shadcn`:
   - `docs/api/<crate>.txt`, written by a script in `tools/` from rustdoc JSON. Rustdoc JSON needs nightly, and `nightly` is installed. Add no new dependency to the workspace graph; a dependency of the script only is fine if it lives outside `Cargo.lock`.
   - A test, or a `tools/check.sh` step, that fails when the build differs from the snapshot. A deliberate update is committed together with its snapshot.
   - The output is stable and sorted: the same build gives the same bytes.
2. **Remove or privatise** anything public only for the legacy path (deleted at K8) or only for tests. Tests use `pub(crate)`, `#[cfg(test)]`, or a feature named for it (`testing`) if integration tests need it. List every removal in the report with its reason.
3. **Docs.**
   - Turn on `#![warn(missing_docs)]` in all three crates and make them clean.
   - `cargo doc --no-deps` has no broken intra-doc links (`-D rustdoc::broken_intra_doc_links`).
4. **Examples.** Every shadcn component has a runnable doc example (doctest) taken from its docs demo page in `crates/shadcn/examples/docs/pages/`. Doctests run headless.
5. **Issues folded into this task.** Each one is fixed here or closed with evidence:
   - **226:** shadcn wrappers that build a callback bind take a plain `T`, so the getter form can't be reached (for example `MenuEntry::checked`). Accept `impl Into<Value<T>>` or the bound form where the primitive does.
   - **236:** `Element::restyle` on a bare control node (`show`/`each`/`dynamic_view` as a direct box child) sets a fallthrough that `resolve_element` ignores. Make it a named fault, or apply the restyle to the control's root, consistent with D153.
   - **237:** `examples/docs/pages/code_block/stream.rs` streams through `dynamic_view` keyed on length or source, which remounts. Port it to `text_spans` (D159).
   - **238:** `Rows::mount` allocates the item and place signals eagerly. That costs 30 allocations in Burst 30. Decide lazy or eager and measure. If eager stays, record why. This needs `component/control.rs`, which you get once SNAPSHOT-READ commits.
   - **241:** the trybuild `overlay_parts` and `typed_parts` expected stderr has drifted because of the implementor-example list. Make the UI tests independent of that list, or re-bless them deliberately.

## Engine lane

- **Peer research note**, `docs/research-2026-12-01-api.md`. Cover how Rust GUI and other crates freeze their API: for example `cargo-public-api` or rustdoc JSON diffing, and semver-checks. Also how peers in `references/` mark test-only or unstable API (for example `#[doc(hidden)]`, `unstable` features). Cite file:line where it applies. Keep it short.
- **Failure-class tests.** The API task touches mainly these:
  - class 26: one path, so no public duplicate of an internal mechanism;
  - a public item that exists only for tests.

  Write a red test first for each snapshot or lint gate: the snapshot test fails on an added `pub fn`.
- **Generator.** None is needed for the snapshot itself. The fixes for 226, 236 and 238 extend the existing generators of their areas (reactive, structure).

## Claims and sequencing

- You hold `tools/`. Ask me for other paths as you need them.
- SNAPSHOT-READ still holds many gui, primitives and shadcn files and is close to committing. Start with the research, the snapshot tooling, the docs gates and the doc examples in files nobody holds. Take the visibility and doc changes in SNAPSHOT-READ's files after it commits.

## Run

- Narrow tests plain and with `GUI_COLD_CHECK=1`.
- The snapshot test.
- `cargo doc --no-deps` for the three crates.
- The doctests of shadcn.
- `tools/check.sh` when the tree is settled.
- `python3 tools/score.py` exits 0.

Write `docs/m10/api-r1-report.md`. Don't commit.
