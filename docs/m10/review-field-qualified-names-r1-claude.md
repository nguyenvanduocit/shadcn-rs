# FIELD-QUALIFIED-NAMES r1, Claude review (copied by the orchestrator)

FAIL — three IMPORTANT findings, all class 8 (identity), each with a repro that was run. In each, two different
component bodies get one field site. That breaks "two different component types never share one field site". The
incident signature merges the same way, because `field::kind_of` hashes the same `canonical_pieces` text.

## IMPORTANT
1. **Two trait impls with one method name on one type share a site.** Codex found this too, as its finding 1.
   - Path:
     1. `once.rs:27` stores `type_name::<F>()`.
     2. `intern_as` takes the canonical route.
     3. `canonical_pieces` → `self_type` drops ` as Trait`.
     4. `intern_named` interns by `(parent, name)` text.
   - Output: one site `…m::Card::view::{{closure}}`, where two were expected.
   - Fix: keep the trait in the segment, e.g. `m::Card as m::Render::view::{{closure}}`. That has no `<` or `>`.
2. **Separate impls for different type arguments share a site** (architectural).
   - Example: `impl W<u8> { fn view }` and `impl W<u16> { fn view }`, each with its own code. The common case is
     `impl IntoElement for Field<bool>` and `impl IntoElement for Field<String>`.
   - `canonical_pieces` drops the generic arguments, so both are `m::W::view::{{closure}}`.
   - Root: a `type_name` with its generic arguments dropped cannot tell one generic body from separate bodies, one
     per argument. #1030 (two closures in one fn) has the same root.
   - Design choice for the architect:
     - keep the arguments, escaped: a generic component splits per instance, but two bodies never merge;
     - or add a code identity such as `#[track_caller]` `Location`, which is not stable across a line shift.
3. **A component passed as an `fn` pointer gets a segment holding `>`, the path separator.**
   - Example: a router table `[(&str, fn() -> Element)]` mounted with `once::component(*page)`.
   - `type_name` is `fn() -> gui::element::Element`. It has no `<`, so the fast path uses it as is.
   - This breaks ADR-0051's as-built text. `field_profile.py` (`split('>')[-1]`) and `field_page.rs` (`join(">")`)
     misparse it.
   - Every page in the table also shares one site. That merge existed before the change, with the same root as 2.

The generator `class8_seeded_sites_are_what_the_code_declares` should gain all three kinds: a trait-impl body,
per-argument impls, and an `fn` pointer.

## Checked, no defect found
- **The `kinds` fold** is order-sensitive (chained FNV, no XOR) and deterministic: it uses a constant FNV at
  field.rs:143.
- **D300 holds.** With telemetry off, `name_owner` stops in `with_live` and `intern_component` stops in `on!`. Both
  stop before `ty` is read. `new_segment` runs only below `MAX_SITES`.
- **The cold check does not leak.** 200 checked frames grew the heap equally whether labelled, unlabelled, or with
  no check at all.
- **The referee is independent** (class 11), and the short-name broken variant is real.
- The task's `class8_` tests pass 6/6.

## NIT
- `Box::leak` happens once per pair per `Sites`, so it is bounded per world. Codex's finding 4 shows it is not freed
  across sessions.
- `crates/shadcn/tests/field_page.rs` reads site paths but was not in the engineer's run list.

## OUT-OF-SCOPE (filed, FIELD-OBS minor)
`field_profile.py` `page_matches` compares the whole last segment. So `--page Watcher` no longer matches
`Watcher@app::panel::{{closure}}`, and FRAME lines now print the long path.
