# Review brief: RANDOMSTATE-BAN r1 (engine lane, cap 3, round 1 = hunt)

**Canonical sources.**
- D280, tier 1.
- `docs/m10/design-2026-12-09-randomstate-audit.md`, including the new O21 row.
- Brief and Round 1 report: `docs/m10/handoff-randomstate-ban.md`.

**Scope.** The uncommitted diff under `crates/primitives`, `crates/shadcn/{src,tests,examples,clippy.toml}`,
`crates/gui` and `docs/api`, along with the clippy.toml bans. Ignore chatcn and other agents' files.

The diff is large and mostly mechanical. Spend the time on the parts that are not:
1. **Behaviour changes hidden in the migration.** Look for any change to iteration logic, capacity or
   constructor semantics. Examples:
   - `with_capacity` losing its capacity;
   - `entry` API changes;
   - a map that was a `BTreeMap` or a `Vec` turned into a hash map;
   - a `HashSet` used for ordered output.

   Grep the diff for lines that change more than a type or a constructor.
2. **O21.** `LayoutTree::repair` now releases unreachable ids and retained extras in ascending `NodeId`
   order. Check that this is correct, that the seeded referee really models shuffled orphan records, and
   that the broken (unsorted) variant fails.
3. **The bans.**
   - Do the `disallowed-types` entries in the three `clippy.toml` files catch every spelling?
     - std `HashMap`/`HashSet` with the default hasher;
     - `RandomState` on both paths;
     - the foldhash random aliases;
     - use through a type alias, a re-export or a macro.
   - Are the local lint expectations in gui (the two fixed aliases, `gui::random::fresh`) narrow, with
     nothing broader allowed?
   - Run `cargo clippy -p <crate> --all-targets -- -D warnings` for one crate.
4. **Public API.** `UiState::active` and `UiState::hovered` are now `gui::hash::Set<NodeId>`.
   - Is that the only public change?
   - Are callers in primitives, shadcn and chatcn updated, or still compiling? chatcn must still build:
     run `cargo check -p chatcn` only.
5. **Cost.** The slice and overflow counts are reported as unchanged; the biggest allocation rise was
   197 → 205 in the five-tab kept-panel case. Is that rise caused by the hasher (for example a lost
   `with_capacity`)?
6. **Ordering sites.** Are there sites where order now became defined-looking but where app code runs
   during iteration and they are not in the audit table?

**Rules.**
- Read-only, except one `repro_<tag>.rs` per finding, deleted afterwards.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-RSB-<you>`.
- Run filtered tests only, plain and with `GUI_COLD_CHECK=1`. Never a full suite or a whole crate's tests.
- An IMPORTANT finding needs a code path and a repro that was run; otherwise mark it PLAUSIBLE or NIT.

**Verdict.** PASS, or FAIL with findings: severity, file:line, the repro command and its result.
