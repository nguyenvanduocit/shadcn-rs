# GUI-RESTYLE round 2: verify only

This round checks fixes. Do not hunt for new problems.

## Read

- `docs/m10/gui-restyle-r2-brief.md`
- `docs/m10/gui-restyle-r2-architect.md`: D144, the exit rule.
- `docs/m10/gui-restyle-r1-report.md`, section "Round 2"
- `docs/m10/gui-restyle-r1-codex.md` and `gui-restyle-r1-claude.md`

## Check

1. **Codex 1.** An exit supplied by a parent's restyle keeps the row's owner alive for the whole fade. The unmount callback does not run on the first exit frame. An exit on a descendant or in a deferred layer counts too.
2. **Codex 2.** A row with a fixed fade plus an identity `.restyle(|s| s)` has `moving.is_some()` on the first exit frame.
3. **D144 conformance.**
   - commit decides only whether to hold the row (`may_exit`) and holds it as `Pending`;
   - layout walks the row's stamped roots and layers and reports through `leaving_hidden`;
   - a row with no exit unmounts in the same frame;
   - `leave_style` is a pure layer applied after the user result;
   - the memo and `held()` keep the style from before the layer;
   - `leaving_copy` no longer writes motion;
   - the cold build reproduces both.
4. **Trackers.** A tracker that read nothing is dropped. The 64-child scene keeps 4 live graph nodes, a toggle still costs 1 binding, and a steady frame costs 0.
5. **Generator.** It covers exit rows and plain fixed divs with a width or padding restyle. Both broken variants fail it:
   - presence deciding from `common.style.motion`;
   - the memo storing the layered style.

   Codex reruns its own round-1 repros. Claude rebuilds them from the descriptions in `gui-restyle-r1-codex.md`.

## Rules

- Read-only: edit no source.
- Codex names its repro `crates/gui/tests/poc_<tag>.rs`; Claude names it `repro_<tag>.rs`. Delete it before you reply.
- Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
  - `cargo test -p gui --test restyle --test seeded`;
  - `cargo test -p gui --lib binding component presence`.
- Verdict: PASS, or FAIL with the item that is NOT FIXED, its code path and the repro that was run.
- Raise a new IMPORTANT finding only if round 2 caused it, and only with a repro that was run.
