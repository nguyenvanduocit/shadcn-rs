# IMA-KEYS r1 review (Claude): FAIL

Reviewer: Claude subagent aa596a70d3ee1c455. The orchestrator saved this report because the reviewer is read-only.

## IMPORTANT

### F1. The key drops block definiteness, which flex layout reads (K1, class 62; systemic and architectural)

**Root cause.** K2's declared reads are derived from style rules, not recorded where the algorithm reads its input. Anything the algorithm reads outside those rules is neither in the key nor caught by the debug fault.

**Code path**

1. `cache.rs:166` sets `definite[1] = reads.block_basis && !width_only && !derived && block_definite(input)`.
2. `reads.block_basis` is `child_totals[8]` (`mod.rs:1617`). It is set only by an in-flow child whose style reads a percentage height (`mod.rs:1882`). For a flex container with plain children it is false, so the definiteness bit is zeroed in every key.
3. Flex still reads that bit:
   - `flex.rs:275-281` and `:727-729`: `known_main_size_is_definite` and `has_definite_cross_size`.
   - `collect_flex_lines` (`:1385`): column-wrap forms lines only when the main size is definite.
   - The stretched aspect-ratio item (`:1009`, `:1652`, `:2560`).
   - The percentage flex-basis (`:1022`).
   - `ratio::initial_block_size` (`ratio.rs:240`).
4. Lookup, retained placement (`stack.rs` `final_plan`) and `final_answer` all compare the projected key with `==`, so a question that differs only in definiteness is served the other question's answer.
5. This is a regression from b622107f. There, `answers_at_width` compared `definite[1]` and `stack::answers` compared `known_dimensions_are_definite` in full.
6. The K2 debug check cannot see this read. Nothing is recorded at `flex.rs:727-729`.

**Repro.** The test file was `poc_ima_keys_claude.rs` (deleted). The tree is a wrapping flex column with min-height 0 and three 10×20 children. It is asked at known height 40, first with the height indefinite, then definite.

- Unequal merge: cold gives `[10x40, 20x40]`, live gives `[10x40, 10x40]`.
- Retained edit (`max-height 40` changed to `height 40`):
  - live children stay at `(0,0) (0,13.3) (0,26.7)`;
  - a cold build gives `(0,0) (0,20) (10,0)`.

The generator never varies definiteness alone. It should toggle a parent between height, max-height and a definite flex-basis above column-wrap, ratio and percentage-flex-basis children. It should also add R3 questions that differ only in `known_dimensions_are_definite.height`.

## PLAUSIBLE

- **P1 (same root as F1; class 11).** The debug `consume` in `reads.rs:72-93` recomputes the same rule as `heights_read` and `container_heights_read`. Only `TraceVariant::UndeclaredHeight` makes it fault. The parent width and height come from style percentages. The fault does not fire on every undeclared read path, and F1 is one it misses.

## NIT

- **N1 (classes 11 and 35).** `oracle.rs` applies the engine's single-line-column rule (MaxContent available height, frozen-factor line sum) to Taffy itself. R3 shares the K2 normalisation through `algorithm_input`.
  - The only independent evidence is the Chrome `columnBasis` golden.
  - The rule matches Blink (`flex_layout_algorithm.cc:799-810`), but neither referee can catch a drift in it beyond that golden.
- **N2 (existed before this task).** A width-only question delivers the known height but projects it away. A custom leaf that wrongly declares `width_reads_height: false` gets a merged answer and no fault.

## Verified

- **K4 (#1132).** Shared `flex_item::content_main_size` is used, and `StaleRowFraction` is wired.
- **K3.** The trim runs at a node's first access in a new pass, second chance keeps the tail, and a duplicate insert asserts. Memory is bounded per pass and trims back to 16 across passes.
- **Grid.** Grid stores both keyword answers once settled. This is sound.
- **layout_bench 5000 measure.** 145,005 misses and 60,000 leaf measures, sequential and parallel.
- **R5.** Passes (`keys::chain_slopes`).
- **The seven `keys::` tests.** All passed. `generated_proposal_sources` was skipped because D440 withdrew it.

## Verdict: FAIL
