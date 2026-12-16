# MODAL-ROOT-FLOW r1 review (orchestrator, by reading, D471/D472)

Verdict: PASS. Provisional: done by reading only. Nothing was built or run, because `/Volumes/Build` is hung.

Scope: the `crates/shadcn/src/dialog.rs` diff in `ModalRoot::into_element`.

## Checked

- `Position` default is `Relative`, the in-flow variant (`crates/gui/src/style.rs:255-261`). So:
  - a shown trigger keeps the old layout;
  - under `trigger_when`, switching between `Relative` and `Absolute` changes nothing else.
- The closure form of `.position(...)` is the `styled.rs:103` setter. The same form is used at
  `crates/chatcn/src/code/preview_toolbar.rs:378`.
- `trigger_when` is `Option<Rc<dyn Fn() -> bool>>` (`dialog.rs:220`), so cloning it for the position read is cheap
  and the original still goes to the `show`.
- With no trigger, the root is absolute with no inset. In CSS a gap goes only between in-flow items, so it takes no
  gap and has zero size. The panel presents on a layer, so the panel, focus return and dismissal are untouched.
- Dialog, sheet, alert dialog and drawer all go through `modal_root` (the engineer grepped this; I checked one
  caller).

## Owed when the drive returns

- `cargo test -p shadcn --test modal_root_flow`, plain and with `GUI_COLD_CHECK=1`.
- `chatcn` `it::markdown_flow`.
- `tools/check.sh`.
- Verdict on demos that place a controlled modal with no trigger inside a gap container; they become 12 px shorter,
  matching React.

No IMPORTANT findings.
