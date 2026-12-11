# FIELD-QUALIFIED-NAMES r2, Claude verify (copied by the orchestrator)

FAIL. All three of the Claude r1 findings are FIXED, and the checks on the new key hold. One NEW IMPORTANT finding,
reproduced.

## r1 findings
| r1 finding | Result | Evidence |
|---|---|---|
| A: two traits with one method name on one type | FIXED | two sites, two codes, two kinds |
| B: `impl W<u8>` / `impl W<u16>` | FIXED | two of each |
| D: a fn-pointer router table in a loop | FIXED (sites) | two codes, one kind, as D392 §6 accepts. The name is display only and the tools key on codes. |

**Signatures:** A and B sign apart. Unlabelled sibling closures have one kind; labelled ones have two. The engineer's
`class8_trait_and_per_argument_impls_sign_apart` and `class8_sibling_closures_group_unless_labelled` pass.

## Checks on the new key
- **Remount:** toggling `show(…)` off and on three times names no new site.
- **Order of `ord` within a session:** fixed at the body's first mount, and a known key returns first.
- **The owner-kind test is real.** `an_owners_kind_is_its_site_names_kind` runs the same `kind_of` / `engine_kind`
  functions.
- **`engine_component`** is `pub(crate)`, called only at component.rs:1288 and window/decoration.rs:316.
- **D300:** `field_obs_measure --ignored` gives `field_alloc` 0 in all 5 cases.
- Filtered lib tests 13/13; `field_obs_measure` 6/6.

## NEW [IMPORTANT, class 8]: one `code` names two different bodies in two sessions of one build
**Code path:**
1. `profile/site.rs` `new_site` sets `ord` in first-mount order, from `ords.entry((parent, ty, label, at))`.
2. `SiteName::code` hashes `(type_name, label, file, line, col, ord)`. It leaves out the fn address and the TypeId,
   the parts that actually tell these bodies apart.
3. `tools/field_profile.py:1107` `aggregate_stacks` keys rows across sessions by code path.

**Effect:** a router mounting pages from a `fn() -> Element` table at one call site gives `ord` 0 to whichever page
the user opens first. A session that opens home first and one that opens settings first give two different pages the
same code, so the investigator merges their work. That is r1 finding D again, now at aggregation. A macro expansion
that builds two components hits it the same way.

**Repro** (each session a fresh thread; one call site `fn page(i) { once::component(ROUTES[i].1) }`):

```
SESSION home:     id 3 parent 2 name "Element" kind 25b3fd2a05e07ba8 code 3727aaf07f75f742 at repro:60:5
SESSION settings: id 3 parent 2 name "Element" kind 25b3fd2a05e07ba8 code 3727aaf07f75f742 at repro:60:5
assertion `left != right` failed: two page bodies share one code across sessions of one build
```

**Suggested fix, for the architect:** within a build, `code` hashes values that do not depend on the session, in
place of `ord`:
- the fn address as an offset from a fixed anchor fn (`addr - anchor as usize`). This stays the same under ASLR
  within one binary and needs no unsafe code.
- the `TypeId`, hashed with the fixed FNV. It is fixed per build and separates closures from one macro expansion.

`ord` would then no longer be needed in `code`.

## NIT
A fn-pointer body's `kind` hashes only `fn() -> gui::element::Element` and the label. So every unlabelled fn-pointer
component in an app shares one kind, not only those in one table, and perf signatures group all such pages.

Possible new class: "session-ordinal identity", an identity that must hold across sessions taking a value assigned
in mount order.
