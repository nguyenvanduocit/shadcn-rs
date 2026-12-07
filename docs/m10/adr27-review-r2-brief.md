# ADR-0027 review, round 2 of 3

Read /tmp/m10/adr27-review-brief.md first. The rules are the same as round 1: STRICTLY READ-ONLY, never run `git stash`.

## What changed since round 1
Round 1 had two reviewers, Codex (6 findings) and Fable (8), and both returned FAIL. My decisions are in /tmp/m10/adr27-revision-r1.md. The author applied them:
- **ADR text:** rewrote docs/adr/0027-a-typed-container-lays-out-in-one-pass.md.
- **Fixtures:** added 4, for 21 in total: `min_auto_replaced`, `tab_list_at_most`, `hug_column_stretched_rows`, `hug_label_in_fill`.
- **Expectations:** added per-box `<fixture>.typed` and `<fixture>.bugs` files.
- **Images:** added `<img data-natural>` support in one-pass.mjs and in crates/gui/tests/chrome_layout.rs.
- **Taffy:** pinned to `=0.15.1`.
- **ADR-0026 amendment:** the `Lay` builder, `Row` as a `Copy` handle, and the rule that a component's root is a box.
- **Plan:** updated rows L1, L2 and L3.

The author also told me these things. I accept them as deliberate, since Chrome is the reference and not the ceiling:
- The 200 px tab list overflows in Chrome, at 245.73 px. Our typed `AtMost` fill shares 200 px by weight, and this is recorded per box.
- Mapping the default item to `fit` changes `rows_under_each` and `hug_label_in_fill` row 4. Those are recorded per box too.

The author left two things undecided:
- the anchor type of `overlay`;
- the `fit` site count, left to S8.

## This round
1. For each decision in revision-r1, check that the ADR text implements it correctly and consistently against the code and the fixtures. Report only decisions that are unresolved or wrong.
2. Find NEW important problems, especially:
   - Is `fit`'s algorithm well defined, including shrink by weight × content, the floor at 0, and how many layouts it takes?
   - Is the `AtMost` fill rule well defined?
   - Is the claim "one kept measure plus one layout at any depth" valid, given the L3 cache key?
   - Is the compile-error vs report split consistent with the real `Styled` API?
   - Is the `Lay` API consistent with ADR-0026 and ADR-0028?
   - Can L3 consume the `.typed` and `.bugs` formats unambiguously?
3. Do not re-raise items that are resolved.

Final: PASS or FAIL, then findings ranked important / nit, each with its class, section and a failure scenario. Be concise.

