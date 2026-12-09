# Review brief: RANDOMSTATE-AUDIT r1 (engine lane, cap 3, round 1 = hunt)

**Canonical sources.**
- Decision D280 in `docs/decisions.tsv`.
- Design: `docs/m10/design-2026-12-09-randomstate-audit.md`.
- The D280 section of `docs/adr/0034-a-check-switches-worlds-without-running-app-code.md`.
- Issue 138.
- Handoff, with the Round 1 report at its end: `docs/m10/handoff-randomstate-audit.md`.

**Scope.** The uncommitted diff in:
- `crates/gui/src/`: `hash.rs` (new), `lib.rs`, `testing.rs`, `engine.rs`, `engine/verify.rs`,
  `engine/disposal_cost.rs`, `holder.rs`, `reactive/runtime.rs`, `component.rs`, `component/control.rs`,
  `access.rs`.
- `crates/primitives/src/`: `number_format.rs`, `progress.rs`, `context.rs`.
- `crates/gui/tests/fork_owns_only_its_own.rs`, `docs/api/gui.txt` and `docs/m10/measures.tsv`.

Ignore chatcn and other agents' files.

**Checks.**
1. **Drain order.** Each of the six order-observable drains in the design's audit table now runs in a
   defined order that is independent of any hasher seed. The order is reverse first insertion where a
   sequence exists, and ascending engine key otherwise. `Keyed::retain` asks `keep` in issue order.
   - Is the order really independent of the seed, including after removal and re-insertion of a key
     (first insertion versus latest)?
   - Is any order-observable drain missed? Re-run the design's grep yourself and spot-check the sites it
     classifies as "order-irrelevant".
2. **App code during teardown.** No caller key is compared, and no app code (`PartialEq`, `Hash`, `Ord`,
   `Drop`) runs inside a sort.
   - Check what happens when a destructor panics or re-enters mid-drain (failure classes 1, 2 and 3).
   - Check that the first fault reported is deterministic.
3. **`Parts` bound.** `Parts` for `HashMap`/`HashSet` accepts only `gui::hash::Fixed`. The compile-fail
   doctests should really fail for std `RandomState` and for a custom hasher, and their diagnostic should
   name the alternatives.
   - Is `gui::hash` the only public new surface (`docs/api/gui.txt`)?
   - Is the test seed hook read once per map at construction, unreachable in release from app code, and
     free of per-hash cost?
4. **Cost.** No per-read or per-hash work. The engineer reports that slice counts are unchanged and that
   the 10,000-key retain went from 13 allocations to 1. Issue 764 records a timing variance over 20%: is
   that noise or a real slowdown of `Keyed::retain` or teardown? Keep checks deterministic: compare
   instruction or allocation counts, not wall time, on a loaded machine.
5. **Tests.** Each two-seed test would fail if the order came from the hasher. The V3 generator runs under
   two seeds and replays one. The four broken variants would really be caught.

**Rules.**
- Read-only, except one `repro_<tag>.rs` per finding, deleted afterwards.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-RSA-<you>`.
- Filtered tests only, run plain and with `GUI_COLD_CHECK=1`. Never a full suite or a whole crate.
- An IMPORTANT finding needs a code path and a repro that was run. Otherwise mark it PLAUSIBLE or NIT.

**Verdict.** PASS, or FAIL with findings: severity, file:line, the repro command and its result.
