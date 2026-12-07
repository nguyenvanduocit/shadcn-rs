# SELECT-WINDOW

Select uses an indexed `Options` source and a flat presentation list on `virtual_each_in` at every size. `SelectSlots` collects data and each option builds its body on mount. The listbox holds focus, drives navigation from the data and pins the active option. The port removed the mounted collection and the option box and height registries. Combobox already uses the same window through `CommandList::mount`. The slice harness now measures Command filtering at both sizes.

## Engine issues

- **680, LIST-ANCHOR.** A row built while dormant can wake with its set size and rank on the wrapper. In the 10,000-option repro, the first active option lacks `size_of_set` even though its listbox active descendant resolves. The open snapshot starts with the list already awake. It shows `active=banana` on the listbox and positions 1/5 through 5/5 on the option nodes, as D253 requires for ranks over the full option set. The grouped large-list test checks ranks that skip the heading.
- **681, LIST-ANCHOR.** On the 10,000-option item-aligned repro, row 9,000 is built and measured. Its label centre is y=96 while the trigger centre is y=138. The placement path reports that it writes the scroll layout after reading it in the same frame.

[D254](handoff-list-anchor.md#681-placement-design) supersedes D253 §1's second placement for item-aligned Select. After LIST-ANCHOR commits the API, Select will call `ListState::scroll_to_row_centred(k)` at open and remove `placed` and its second-placement logic. That wiring is deferred to a separate follow-up.

Both repros failed plain and cold in round 1 and were ignored with their issue numbers. Run the remaining ignored repro with `SHADCN_RS_AGENT=SELECT-WINDOW cargo test -p shadcn --lib select::tests::item_aligned_select_lines_up_row_nine_thousand -- --exact --ignored`. Use `GUI_COLD_CHECK=1` to repeat against the cold rebuild.

## Measurements

Baseline is the local before-port run. The after numbers are from the final standalone release slice harness. The table shows `alloc / frame_alloc`. The scoreboard also captured the large-list cases in [measures.tsv](measures.tsv).

| Case | Bindings before → after | Allocations before → after | Setups / unmounts after |
| --- | ---: | ---: | ---: |
| Select open, n=10 | 5 → 3 | 668 / 397 → 533 / 264 | 0 / 0 |
| Select close, n=10 | 5 → 3 | 322 / 188 → 192 / 57 | 0 / 0 |
| Select open, n=1,000 | 5 → 3 | 31,651 / 29,890 → 1,489 / 905 | 0 / 0 |
| Select open, n=10,000 | — → 3 | — → 1,488 / 905 | 0 / 0 |
| Select close, n=1,000 | 5 → 3 | 14,553 / 14,402 → 338 / 188 | 0 / 1 |
| Select close, n=10,000 | — → 3 | — → 338 / 188 | 0 / 1 |
| Options mount, n=10 | — → 145 | — → 3,072 / 2,920 | 0 / 0 |
| Options mount, n=1,000 | 4,005 → 539 | 103,554 / 103,405 → 6,066 / 5,913 | 0 / 0 |
| Options mount, n=10,000 | 40,005 → 539 | 1,022,173 / 1,022,025 → 6,042 / 5,889 | 0 / 0 |
| Command filter, n=1,000 | — → 258 | — → 5,295 / 4,708 | 0 / 89 |
| Command filter, n=10,000 | — → 255 | — → 5,246 / 4,663 | 0 / 89 |

Select bindings and frame allocations on open and close match at n=1,000 and n=10,000. The whole opening turn differed by one allocation in the standalone run. Setup and unmount counts did not rise.

## Verification

- The resumed serial runs passed 62 distinct filtered tests plain and 62 cold. The two LIST-ANCHOR repros remain ignored in both modes. Tested group renaming, seeded source edits, late responses and disposal during a pick, the scroll timer on close, close with a highlight pinned outside the viewport, and the short item-aligned case.
- The retained group heading reads its live row after a data replacement. Select releases the window holder borrow before invoking the option source. Both changes were included in the resumed runs.
- Select verdict on Vega passed at 100/100 on all three demos. The temporary Vite process exited after the run.
- Scoped `tools/check.sh` exited 0 after the pinned-highlight close test was added. Workspace compilation, public API snapshots, typed-part doctests, formatting, Clippy, and the check's scoreboard ratchets passed.
- The final standalone release slice harness passed all four filtered measurements. The full `score.py --measure` exited 0 with 36 cases, zero reported measure regressions and 19 failed harness commands. The diagnostic retry passed the slice, overflow, and span harnesses and reproduced `gui::restyle`'s allocation assertion (`[7, 7, 7]`, PERF-DX issue 692). The retry stopped during `docs_measure` to free memory for ChatCN. The aggregate results are incomplete.

## Changed files

- `crates/primitives/src/{listbox,select}.rs`
- `crates/primitives/tests/{select_lists,slice}.rs` and `crates/primitives/tests/snapshots/select_lists__select_a11y_open.snap`
- `crates/shadcn/src/select.rs`
- `crates/shadcn/examples/docs/pages/button_group.rs`
- `crates/shadcn/tests/{slice,slice_measure}.rs` and `crates/shadcn/tests/ui/typed_part_errors.rs`
- `docs/api/{primitives,shadcn}.txt`, `docs/issues.tsv`, `docs/m10/measures.tsv` and this handoff

## Round 2

- Select caches the first focusable index and the value-to-index map while the popup sleeps. The map rebuilds when the source or its values change. Availability can update the first-focusable lookup independently. Indexing shifts the linear reads and allocation cost to source installation or replacement.
- A grouped option's AccessKit `described_by` relation points to a visually hidden copy of the current group label. The relation resolves even when the virtual window excludes the heading. The large-list navigation scenario checks this alongside the active descendant and set position over all 10,000 options.
- Custom bodies use the enclosing slot or record key as part of the virtual row key. A changed content key rebuilds the body. An unchanged sibling retains its node and mount state. The Plain-to-Organic scenario also checks that the rebuilt Apple row is still the listbox's active descendant.

All three review repros failed before the fixes, plain and with `GUI_COLD_CHECK=1`. Opening read counts cover the initial open through settle. The binding count is from the first open frame.

| First-open case | Options | Availability reads before → after | Value reads before → after | Bindings after |
| --- | ---: | ---: | ---: | ---: |
| Disabled prefix | 1,000 | 1,104 → 104 | 113 → 113 | 474 |
| Disabled prefix | 10,000 | 10,104 → 104 | 113 → 113 | 474 |
| Far selection | 1,000 | 105 → 104 | 1,113 → 113 | 475 |
| Far selection | 10,000 | 105 → 104 | 10,113 → 113 | 475 |

The four filtered slice measurements passed in both debug and release. The table compares the standalone release runs from round 1 and round 2.

| Slice case | Options | Bindings r1 → r2 | Allocations r1 → r2 | Setups / unmounts r2 |
| --- | ---: | ---: | ---: | ---: |
| Select open, warmed | 1,000 | 3 → 3 | 1,489 → 1,489 | 0 / 0 |
| Select open, warmed | 10,000 | 3 → 3 | 1,488 → 1,488 | 0 / 0 |
| Select close | 1,000 | 3 → 3 | 338 → 338 | 0 / 1 |
| Select close | 10,000 | 3 → 3 | 338 → 336 | 0 / 1 |
| Options mount | 1,000 | 539 → 537 | 6,066 → 8,052 | 0 / 0 |
| Options mount | 10,000 | 539 → 537 | 6,042 → 26,028 | 0 / 0 |
| Command filter | 1,000 | 258 → 258 | 5,295 → 5,296 | 0 / 89 |
| Command filter | 10,000 | 255 → 255 | 5,246 → 5,248 | 0 / 89 |

52 filtered scenarios passed plain and 52 passed cold, including the scroll timer on close. This includes the issue 680 wake-up repro, enabled again after LIST-ANCHOR landed `ee70c450`. Issue 681 remains ignored pending the placement wiring follow-up. Scoped `tools/check.sh` passed after the test was re-enabled, including workspace compilation, public API checks, doctests, formatting, Clippy and the scoreboard ratchets.

The Vega Select verdict scored 100/100 on all three demos, with zero pixel difference. The Vite process exited after the run.

`python3 tools/score.py --measure` exited 0 and recorded 67 cases with zero count regressions. It reported six failed harness commands. The focused release slice harness passed all four cases. The aggregate warnings for option-mount allocations were +33% at 1,000 options and +331% at 10,000, relative to the scoreboard's previous rows.

Round 2 files are `crates/primitives/src/select.rs`, `crates/shadcn/src/select.rs`, `crates/shadcn/tests/slice_measure.rs`, `docs/api/shadcn.txt`, `docs/m10/measures.tsv` and this handoff.
