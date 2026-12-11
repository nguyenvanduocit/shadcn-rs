# FIELD-QUALIFIED-NAMES r1, merged findings and r2 brief

**Reviews:** both FAIL.
- Codex: 5 IMPORTANT (`review-field-qualified-names-r1-codex.md`).
- Claude: 3 IMPORTANT (`review-field-qualified-names-r1-claude.md`).
- Six of the eight come from parsing `std::any::type_name` text. Patching the parser would not close the class.

**Design step:** the architect replaced the r1 rule with **D392** (`docs/decisions.tsv`, architecture). D392 is
canonical for r2. Its spec, in short:

1. **Key.**
   - The key is `Key::Body { type_id: TypeId::of::<F>(), addr, at: &'static Location, label }`.
   - `addr` is the fn address only when `F` is the `fn() -> E` pointer type, found by TypeId compare and an `Any`
     downcast (no unsafe). It is 0 otherwise.
   - Every constructor that takes a user body (`once::component` …) is `#[track_caller]` in release too.
   - Controls and engine sites use `Key::Engine(&'static str)` (`app`, `each`, `gui::Scrollbar`).
2. **Interner.**
   - It maps `(parent, Key)` to a site. `SiteEntry` keeps `ty` (the verbatim type_name), `label`, `at` and `ord`.
   - Delete `canonical_pieces`, `self_type`, `closing`, `segment`, the `segments` map, `new_segment` and
     `Box::leak`.
   - Order inside `intern_as`:
     1. An unknown or absorbing parent folds.
     2. A known `(parent, Key)` returns its site with 0 allocations, even past the cap.
     3. Past `MAX_SITES`, a new key folds.
     4. Otherwise push a new site.
   - Allocation happens only at a new site below the cap. Dropping a session frees everything.
3. **`ord`.** Two keys under one parent can have equal `(type_name, label, file, line, col)`: fn pointers in one
   loop, or two calls in one macro expansion. The later ones get `ord` 1, 2 … in the order they first mount.
4. **Wire.** `telemetry_version` goes from 3 to 4. A sites row is `[id, parent, name, kind, code, at]`.
   - `name` is display only (the label, else the short type name) and may be clipped.
   - `code` is a 16-hex FNV-1a of the verbatim type_name, label, file, line, col and ord. Every aggregation keys on
     it.
   - `kind` is a 16-hex FNV-1a of the verbatim type_name and label. It survives a line shift and feeds the
     signatures.
   - `at` is `file:line:col`, through `signature_path`, so no absolute paths.
   - The hashing and formatting happen on the gui-telemetry worker, off the UI thread (D300).
5. **Separators.**
   - Python keys a path as a tuple of codes and joins with `>` only to print.
   - Update `crates/shadcn/tests/field_page.rs` and the `page_matches` issue filed in r1.
6. **Signatures.**
   - The recorder's `Owner` keeps the `&'static` `ty` and label pointers.
   - `Context.kinds` folds each owner's `kind` at incident time and stays one `u64`.
   - The gui-telemetry perf signature (`incidents.rs:195`) hashes the top site's path of kinds, so `RULES_VERSION`
     goes up by one.
7. **#1030 and fn-pointer tables.** Their sites never merge. Their incident signatures group by `kind`; `.named()`
   splits them. The investigator lists every `kind` with more than one `code` per build.
8. **Generics** split per type argument.
9. **Docs.** Rewrite ADR-0051 §3.1 "As built" and the README names section. Regenerate the fixtures and update
   `selftest-obs`.

## Tests (red first; plain and with `GUI_COLD_CHECK=1`)
**Sites come apart for each of these:**
- two traits implementing one method name on one type;
- `impl W<u8>` / `impl W<u16>`, and `Field<bool>` / `Field<String>`;
- a fn-pointer router table mounted in a loop;
- two sibling closures in one fn;
- a const char `'>'`;
- labels holding `>`, `@` or NUL;
- a name long enough to be clipped.

**Other site tests:**
- Two calls in one macro expansion get `ord` 1.
- The same body under the same parent is the same site.
- A site already known past the cap returns itself with 0 allocations (`gui::heap::COUNTING`).
- 100 dropped sessions leave the heap where it started.

**Signatures:**
- `panic_signature_survives_a_line_shift` gets a shift above the component call.
- Signatures come apart for the trait-impl and per-argument-impl cases.
- Sibling closures group unless labelled, and come apart once labelled.

**Python and budgets:**
- A `selftest-obs` case where display names collide when joined with `>`, and where names are clipped.
- `field_obs_measure` keeps `field_alloc` 0.
- gui-telemetry `measure::` bytes stay within the D310 cap. Run `measure::` and the intake tests after the final
  edit.

## Generator
Extend `class8_seeded_sites_are_what_the_code_declares` so its declaration table holds every body kind above, plus
macro expansions and generic instances. Each of these broken variants must be caught:
- keying by type_name text alone;
- leaving out `ord`;
- r1's canonical rule;
- checking the cap before the known site.

## Round
r2 of cap 3. r2 review: the kept reviewers verify their own findings against the new rule. D392 is a redesign, so
they also judge whether the new key holds.
