# IMA-EDGE (IMA-EDGE-A) r2 brief (fix round)

r1 verdicts: Codex FAIL (3 IMPORTANT, `docs/m10/review-ima-edge-r1-codex.md`) and Claude FAIL (1 IMPORTANT,
`docs/m10/review-ima-edge-r1-claude.md`). Cap 3. Round 2 fixes the findings; only the kept reviewers verify.

## Fix 1: class 62 closed by design (D454; ADR-0055 §3). This covers Claude F1 and Codex IMPORTANT 1 and 2.

**Why the reads escaped.** D446 relied on every call site remembering `consume_limit()`. Propagation also read
`last_reads`, which on a cache hit is not the answer's real dependency.

**API**
- `In::forward_height()` returns `Fwd`. `Fwd` has no getter, `Deref`, `PartialEq` or `Into`. It can be used only in
  three ways:
  1. Passed unchanged into a child question through `ChildQ::forwarding`. `View::child_layout` is the only function
     that answers a child. It ORs `LIMIT` into the running parent whenever the answer it uses has `LIMIT`. "The answer
     it uses" means the run itself, or the stored `Reads` of the hit entry, never `last_reads`. This applies to every
     probe: basis, minimum and cross, hits included.
  2. Transformed by a closed set of pure methods (`clamp_by`, `minus`, `or_keyword`). The result stays a `Fwd`.
  3. Turned into a number only by `fwd.value(parent_in)`, which records the parent's `LIMIT`.
- A forward used as a child's KNOWN height gets no HEIGHT→LIMIT mapping. Building that known height needs `value()`,
  so the parent records the read at that point.
- Delete `forwarded_height`, `consume_limit`, and every `last_reads.has(LIMIT)` decision (`flex.rs:1930`, `2046`;
  `row.rs:1055`; `grid.rs:1037`).
- Route stretch and known-height substitution (`flex.rs:1018-1035`, `1059-1119`) through `value()`.

**Red tests first.** Use the reviewers' repros as your own regression tests:
- Claude F1: row-wrap → typed row → column-wrap, available heights 40 and 80, asked in both orders against
  `cold_answer`.
- Codex 1: `edge_stretch`, `edge_stretch_layout` and `edge_content`. Available heights 16 and 68 must give 20 and 34,
  and the column must be 28×20 and 68×34.
- Codex 2: `edge_keyword`. The basis and minimum probe reads must survive at `flex.rs:1180-1189`/`1330` and through the
  keyword substitution at `1928-1933`, giving widths 16 and 68.
- An unused-forward control: two available heights give one parent entry.

**Broken variants (each must go red)**
- Propagation turned off.
- `value()` records nothing.
- Propagation reads `last_reads` instead of the answer's reads, shown on the hit path.
- A keyword-substitution question drops the forward.
- `ForwardIsRead` fails the unused-forward control.

**Generator.** The D446 generator adds three shapes, each with a varying available height and every other number
equal:
- multi-line rows;
- typed children under a forward;
- keyword substitution.

Run them on four schedules, plain and with `GUI_COLD_CHECK=1`.

## Fix 2: grid auto-repeat counts area-template rows as fixed (Codex IMPORTANT 3, a local bug)

`edge_grid_area` sets up a 100×40 grid with two 40 px columns, rows `repeat(auto-fill, 30px)`, and a two-row,
two-column area template. The measure asks child 1 for a line and gets 34. Placement uses child 0 and gets 33.

`grid.rs:1940-1947` and `1983-2015` derive the repeat length from the explicit row count, and that count includes the
rows the areas add. Use the actual resolved repeat count, and classify the remaining area rows by their auto-track
sizing. Taffy does it this way: `references/taffy/src/compute/grid/mod.rs:326`, `explicit_grid.rs:305-309` and
`354-362`; cyclic exclusion in `types/grid_item.rs:171-182` and `mod.rs:935-947`.

Assert both contributor indices, and assert that the measure equals the placement.

## Gates (unchanged from r1)

- The D449 R5 gate: the four mutations; in-domain D446; out-of-domain chains pinned and gated by construction.
- 674 seeds × 25 states with 0 repeats, 0 second layouts and 0 unequal merges.
- `taffy_fixtures` bit-identical; Chrome goldens; edit oracles; `keys::`.
- `layout_bench`: 140,005 misses and 60,000 leaf measures; instructions within D443 against the saved pre-EDGE binary.
- Scoped `tools/check.sh`.
- Append an "r2" section to the handoff with the merge paths and a contract-tests line.
