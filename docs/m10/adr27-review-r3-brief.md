# ADR-0027 review, round 3 of 3 (the last)

Read /tmp/m10/adr27-review-brief.md for the rules: STRICTLY READ-ONLY, and no git stash.

## History
- Round 1 decisions: /tmp/m10/adr27-revision-r1.md.
- Round 2 decisions: /tmp/m10/adr27-revision-r2.md. They cover:
  - a bound of 2 measures + 1 layout per node;
  - the `fit` freeze-and-redistribute loop;
  - `AtMost`, which shrinks from content with no jump;
  - a child's own px size, which is content under `hug`/`fit`;
  - the L3 format, where `.typed` holds geometry exceptions only and the reader mapping decides the CSS subtrees;
  - narrowing bit-equality to a weight sum of at least 1;
  - item params leaving `Style`;
  - `each` keys saving their slot list;
  - `spacer` being gapless and yielding to fills.
- The author applied both rounds to these files:
  - docs/adr/0027-*.md, and the ADR-0026 amendments;
  - 23 fixtures in crates/gui/tests/chrome_one_pass/, with 7 `.typed` and 2 `.bugs` files;
  - the plan's M12 rows;
  - AGENTS.md:69.
- Numeric cases the reviewers raised in round 2, which the ADR must reproduce:
  - Two fits of 100 px each, weights 9 and 1, in a 50 px row: the result must be 0 and 50, not 0 and 85.
  - Fits of 10 px (weight 10) and 100 px (weight 1), with a 50 px deficit: one naive pass gives −15 and 75, and the loop must give a row that fits.
  - The author did not have these numbers and built his own cases. Check whether the ADR's algorithm gives the correct results for these exact inputs.

## This round
1. For each round-2 decision, check that the text implements it correctly and consistently with the code, the fixtures and the `.typed` files. Recompute 2–3 `.typed` boxes by hand from the ADR's rules. Report only what is unresolved or wrong.
2. Find NEW important problems, i.e. ones that make the design wrong, unbuildable, or force S8 to be rewritten. Anything else is a nit.
3. Do not re-raise resolved items, and do not re-argue the direction.

Final answer: PASS or FAIL, then the findings with class, section and a failure scenario. Be concise.

