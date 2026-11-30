# GUI-RESTYLE round 1 · Claude · PASS

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repro `crates/gui/tests/repro_claude_rs.rs`.

No IMPORTANT findings.

## Runs

Each plain and with `GUI_COLD_CHECK=1`:

| Test | Result |
|---|---|
| `restyle` | 11/11 |
| `seeded` | 1/1 |
| `--lib binding component` | 147 passed, 1 ignored |

## Repros (all passed, plain and cold)

1. **Focused text input, fixed width, parent restyle toggled.** The width goes 80 → 150 → 80, focus stays on the same node, there are 0 renders, and bindings is 1.
2. **Keyed legacy rows in `each`, the restyle reading a branch.** A signal no longer read costs 0. The child re-renders a new width under the override, then the rows are reordered. Releasing the override shows the child's new width (52) at once, with 0 renders and 3 bindings. The op rebinds on the retained node.
3. **Leaving row with a bound width and a restyle.** Neither closure runs while it leaves. Revived, it shows the current 44 × 36.
4. **The restyle panics while the child's bound width changes.** Live and cold agree: the node holds 30 × 20, and recovery shows 70 × 30.

## NIT

1. **Panic hold covers the whole style.** `StyleBinding::held` holds a single `HeldWrite::Replay` for the whole resolved style. While the restyle panics, the child's bound writes are hidden as well. This matches the architect's rule 1, but it is weaker than the per-setter promise in the `HeldNode` doc. Document it in that comment.
2. **Generator gaps.** In `RandomTree::build`, a fixed width implies a component root, so a plain fixed div with a restyle is never generated. The restyle also writes only width, while the architect asked for width or padding.
3. **Long-term.** Each static restyle site allocates a bindings list, a `StyleBinding` and a tracker even when its closure reads nothing. Counts are unchanged, and the revisit condition is not triggered.

## Notes

- `tools/measures.txt` also carries the data_measure and form_measure lines from other tasks. Don't commit them under GUI-RESTYLE.
- `component.rs` has no diff; the existing `fall_through` cache is reused.
- That the eager variant fails the generator rests on the report alone.

Classes probed: 1, 2, 3/19, 6, 7, 9, 12, 15, and the budgets.
