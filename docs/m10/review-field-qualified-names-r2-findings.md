# FIELD-QUALIFIED-NAMES r2, merged findings and r3 brief (LAST round, cap 3)

**Reviews:** both FAIL. All eight r1 findings are FIXED, and D300 holds. The new findings are in the D392 key itself.
- Codex: 4 IMPORTANT (`review-field-qualified-names-r2-codex.md`).
- Claude: 1 IMPORTANT, the same as Codex's finding 1 (`review-field-qualified-names-r2-claude.md`).

The findings:
1. **`code` depends on the session.** `ord` is assigned in first-mount order and hashed into `code`. Two routes from
   one fn-pointer table get one code across sessions; this is new failure class 47, "session-ordinal identity".
2. **One code for two sites in one session.** The raw Location and the scrubbed file disagree, so two raw locations
   that scrub to one path each get `ord` 0 and emit one code.
3. **Debug and release disagree.** Identical fns merge in release (same address) but not in debug.
4. **Type-erased bodies merge.** `Box<fn()>`, `Box<dyn Fn>` and the like at one call site merge.

**Final rule:** the architect's **D395** (`docs/decisions.tsv`). It supersedes D394 and the key and hash parts of D392.
D393 stands: the `SiteName` API, the private scrub and the lazy owner kind. D395 is canonical for r3.
1. **Key within a session:** `(parent, TypeId::of::<F>(), at: &'static Location, label)`.
   - Delete `fn_address`, the `addr` field, the `E: 'static` bound and `engine_component`. gui's two roots go back to
     `once::component`.
   - The four `.into_element()` caller fixes may stay.
2. **`code`** is FNV-1a over the TypeId (through `Hash` into the fixed FNV hasher), the label, and the scrubbed file,
   line and col. It is the same in every session of one build.
   - Delete `ord` everywhere: the key, the wire, the code and the ord map.
3. **A site is its code under its parent.** `intern_as` works in this order:
   1. Look up the raw key. This is the fast path, and it applies past the cap too.
   2. For a new raw key, compute `code` with an allocation-free scrub. Make it a `pub(crate)` fn that yields the
      scrubbed path's segments; `field.rs` `signature_path` must use the same fn.
   3. Look up `(parent, code)`. On a hit, alias the raw key to that site.
   4. Otherwise push a new site below the cap, or fold past it.
4. **`kind`** is FNV-1a over the verbatim type_name, the label and the scrubbed file, with no line.
5. **Stated limit.** A body chosen at run time is one site per (type, call site, label), as rows of a list are. That
   covers fn pointers or `Box<fn()>` from a table at one call site, a closure calling a captured fn pointer or
   `&dyn Fn`, and identical fns merged in release.
   - Document this in `once::component`'s doc and in ADR-0051 §3.1 "As built", with `.named()` as the remedy.
   - There is no debug warning.
6. **New failure class 47, "session-ordinal identity",** goes in `docs/failure-classes.md` with this task's r2 as the
   case. Claim that file.

## Tests (red first where they can be; plain and with `GUI_COLD_CHECK=1`)
- **Codes do not depend on the session.**
  - Run fresh sessions with mount orders [A,B], [B,A], [A] and [B].
  - Body pairs: macro-expansion pairs, sibling closures, and two TypeIds at one Location.
  - Each body has the same code in every session; different bodies have different codes.
  - This replaces both reviewers' repros.
- **Run-time bodies.**
  - A fn-pointer table and a `Box<fn() -> Element>` table at one call site give one site and one code in every
    order, as documented.
  - With `.named()` they give distinct codes that do not depend on order.
- **Scrubbing.** Two raw Locations that scrub to one path, with the same TypeId and label, give one site and one code.
- **Kind.**
  - Unlabelled fn-pointer bodies in two files give two kinds.
  - `panic_signature_survives_a_line_shift`: a shift above the component call keeps the kind and the signature.
- **Unchanged checks.**
  - A known key past the cap returns its site with 0 allocations.
  - A new site allocates only the index growth; the scrub allocates 0 (`gui::heap::COUNTING`).
  - 100 dropped sessions free everything.
  - `field_obs_measure` keeps `field_alloc` 0.
- **Python.** `aggregate_stacks` gives one row per body across sessions with swapped mount orders.

## Generator
Extend `class8_seeded_sites_are_what_the_code_declares`:
- Each seed runs 2–3 fresh sessions with shuffled mount orders.
- Bodies: macro pairs, sibling closures, fn-pointer and boxed tables, per-argument and trait impls, labels.
- The referee checks, against the declared static identity:
  - within a session, (parent, code) and site correspond one to one;
  - across sessions, a body has one code, and run-time-dispatched bodies merge exactly as declared.
- Each of these broken variants must be caught:
  - a first-mount `ord` in `code` (class 47);
  - interning by raw key with no code alias (scrub drift);
  - `code` without the TypeId;
  - r1's short-name rule;
  - a cap check placed before the known-key lookup.

## Also in r3 (from D394, still wanted under D395's wording)
- The doc on `once::component` states the run-time-body limit and the `.named()` remedy.
- The ADR-0051 §3.1 "As built" text records the rule.

## Round
r3 is the last round. In the r3 review, the kept reviewers verify only.
