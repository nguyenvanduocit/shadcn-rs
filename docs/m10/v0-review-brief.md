You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), on branch m10-style with an uncommitted working tree. HEAD a3478f9 holds the "before" state. A second reviewer from another model family reviews the same change in parallel, and you will not see each other's reports.

## STRICTLY READ-ONLY
- Do not edit, create or delete files in the repo, and do not change git state.
- Do not run `cargo clean` and do not delete anything under target/.
- You may read files, use `git diff` and `git show HEAD:<path>`, run the read-only checker below, and run `cargo check -p gui`, `cargo clippy -p gui --all-targets -- -D warnings` and `cargo test -p gui --lib layout`.

## SCOPE
Task V0 is a **mechanical split** of `crates/gui/src/layout/mod.rs` (5,708 lines at HEAD) into modules by concern, with **no behaviour change**.

Rank a finding IMPORTANT only if one of these is true:
- the split changed behaviour or lost or duplicated code;
- it changed a public or crate path that other code uses;
- it widened visibility beyond what is needed;
- it broke a check;
- it leaves a module boundary that will clearly collide again for the next tasks. Those tasks are: K1 (binding allocations, `BoundRun`/`StyleBinding`), K4 (core component mounting / patch), K5 (frame write, `Write::All`), L2 (layout engine one-pass) and text-field fixes.

Bugs that were already in the old code are OUT-OF-SCOPE; list them in one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT findings.

## CLASS
Tag every finding with a class:
- **systemic:** the same kind of problem appears in many places.
- **architectural:** a design or ownership flaw.
- **long-term:** debt that grows with time.
- **minor.**

## Files
New files in `crates/gui/src/layout/`:
- `mod.rs` (1022 lines)
- `frame.rs` (406)
- `changes.rs` (200)
- `state.rs` (82)
- `binding.rs` (250)
- `patch.rs` (1020)
- `write.rs` (399)
- `layers.rs` (206)
- `place.rs` (642)
- `field.rs` (221)
- `tests.rs` (1369)

## Claims made by the implementing agent
1. The only differences from the old file, as multisets of trimmed lines, are:
   - `use`/`mod` lines;
   - 4 new `impl LayoutTree {` headers and 3 net `}`;
   - 34 visibility changes to `pub(super)`;
   - two rustfmt reflows in `tests.rs`. One of them turned `in_cold_frame(|| { exact(…) })` into `in_cold_frame(|| exact(…))`.
2. The checker is `/tmp/v0_check/check_move.py`. Run it read-only with `python3 -I /tmp/v0_check/check_move.py /Users/firegroup/projects/shadcn-rs`. Read the script too and judge whether it would actually catch a lost, duplicated or changed line.
3. Every existing `crate::layout::X` path still resolves through re-exports in `mod.rs`. The one exception is `crate::layout::InputText`, which is no longer re-exported because nothing names it.
4. `Extra`, `PaintStyle`, `Inherit`, the run-buffer helpers and the layer structs stay in `mod.rs`, so that their private fields remain visible to child modules without about 60 field-visibility changes.
5. There is no `focus.rs`, because focus is too small to be its own group.
6. Results: fmt, clippy `-D warnings` and all gui, primitives and shadcn tests pass; `GUI_COLD_CHECK=1` on the gui lib passes; release check is ok.
7. Seven private-item doc links break only under `--document-private-items`.

## Look for
- Any token change beyond the claims: a changed expression, a changed `#[cfg]` or `#[expect]`/`#[allow]` attribute, a doc comment now attached to the wrong item, or a changed order that matters (for example `Drop` order or `#[cfg(test)]` gating).
- Whether each `pub(super)` is needed, and whether any item became more visible outside `layout` than it was.
- Whether the module boundaries suit the next tasks named in SCOPE. Is `mod.rs` at 1,022 lines still a collision point for K1 and K4, and would a different cut be clearly better now?
- Whether moving the tests changed what they test, for example through private access paths.

## Final answer
Give the verdict, PASS or FAIL. Then list the findings ranked important / nit / out-of-scope, each with its class, file:line, and a concrete scenario or the exact differing token. Be concise.

