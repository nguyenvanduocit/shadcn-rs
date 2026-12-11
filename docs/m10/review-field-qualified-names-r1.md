# FIELD-QUALIFIED-NAMES r1, review brief (engine lane: Codex + Claude hunt; later rounds verify only)

**Task:** FIELD-QUALIFIED-NAMES, issue 118.
- Canonical: ADR-0051 §3 (sites) and §3.1, D300 (telemetry on minus off = 0 allocations), and
  `docs/m10/field-qualified-names-handoff.md` (brief plus the r1 results).
- The brief's class 46 is wrong. The correct class is 8 (identity).

**Scope** (uncommitted diff of these paths):
- `crates/gui/src/component.rs`
- `crates/gui/src/component/{once,control}.rs`
- `crates/gui/src/field.rs`
- `crates/gui/src/profile/site.rs`
- `crates/gui/src/profile/wire.rs`
- `crates/gui/src/profile/wire/{tests,turn_tests}.rs`
- `docs/adr/0051-…`

## What changed
- **Before:** two component types with one short name (two `card`s in two modules) were one site, `app>card` with
  count 2. Two incidents in them got one signature.
- **What identifies a component:**
  - A component element now carries its body's full `type_name` and, apart from it, the `.named()` label. The label
    stays the name shown.
  - A site is named by the component's code path. Generic arguments are dropped and `<T as Trait>::f` is written
    `T::f`, so a name never holds `<` or `>`.
  - A labelled component is `label@path`. One generic component with different type arguments is one site. The app
    root stays `app`.
- **Allocations:**
  - A plain type name is used as is.
  - A labelled or generic name is built once per session, only for a new site and only below the site cap.
- **Field recorder:**
  - It registers each component's type before its setup runs.
  - `field::Context` carries one `u64 kinds`: the type-path hashes folded into one word, hashed without allocating.
    This keeps `engine::turn::Failed` under clippy's `result_large_err`.
  - An incident line prints the display name. The signature also takes `kinds`.
- **No wire-shape change** (`[id, parent, name]`) and no RULES_VERSION bump. AppData grows from 469,082 to 469,628
  bytes a minute.
- **Known limit:** two unlabelled closures in one function share a site (#1030).
- **Filed, failing at HEAD on other code:** #1028 (gui-telemetry intake tests) and #1029 (devtools `RandomState`).

## Hunt for
1. **Identity holes.**
   - Can two different component types still share a site or a signature? Try components that differ only in
     generic arguments, a trait impl body, a closure in a generic fn, a label equal to another component's path, a
     `@` or `>` inside a label, and the site cap reached.
   - The reverse: does one component get two sites across frames, remounts, hot paths or windows?
2. **`kinds` folding.**
   - Is the fold order-sensitive? Can it collide in practice (XOR of equal hashes cancelling, a parent and child
     swapped)?
   - Is the hash deterministic across runs and processes? No `RandomState`. The signature must survive a restart and
     a line shift.
3. **D300 and the allocation budget.**
   - Is any allocation or lock on the UI thread new, with telemetry on minus off?
   - Is the name built only for a new site below the cap? What happens above the cap?
   - Does the off path read `type_name`, or build anything?
4. **Display versus identity.**
   - Do devtools and incident lines still show the label?
   - Do `tools/field.py`, `field_profile.py` and the fixtures still parse the new names?
   - Do downstream consumers split on `>` or `@`?
5. **Referee independence.**
   - Is the seeded referee computed apart from the live path (class 11)?
   - Is the broken variant (keyed by short name) real?

## Rules
- Read-only. Repro tests only in your own file (Codex `crates/gui/tests/poc_fqn_codex.rs`, Claude
  `crates/gui/tests/repro_fqn_claude.rs`, or a temporary in-lib probe). Delete them after.
- No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=FIELD-QUALIFIED-NAMES`. Filtered tests only.
- An IMPORTANT finding needs a code path and a repro that was run; without a run repro it is PLAUSIBLE.
- Verdict: PASS or FAIL, with findings.
