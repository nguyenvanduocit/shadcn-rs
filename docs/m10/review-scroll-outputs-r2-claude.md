# SCROLL-OUTPUTS r2 Claude verify

**Verdict: PASS.** Both r1 findings are fixed, plain and with `GUI_COLD_CHECK=1`. Both requested code checks hold.

Command:
`GUI_COLD_CHECK=<0|1> SHADCN_RS_AGENT=SCROLL-OUTPUTS cargo test -p gui --features testing --test repro_scroll_outputs_claude -- --nocapture --test-threads=1`.
5 passed in both modes. The repro file has since been deleted.

## 1. A command called in an effect: FIXED

```
untracked=false: after reveal top 120; after wheel up 60: top 60, effect runs 1
untracked=true:  after reveal top 120; after wheel up 60: top 60, effect runs 1   (control)
```

In r1 the effect stayed at top 120 and ran 4 times.

## 2. Append, then reveal: FIXED

```
untracked=false splice=true: top 1920, effect runs 2
untracked=true  splice=true: top 1920, effect runs 2   (control)
```

In r1 the effect ran 4 times and hit the 4-pass-limit fault.

## 3. Select's `reveal_row` and `step`

- `reveal` and `reveal_row` (`select.rs:784-808`) run inside `gui::scroll::command` and call only
  `scroll_into_view_inset`.
- `step` (`select.rs:984-996`) runs inside `command("Select::step")` and calls only `scroll_by_item`.
- None of them calls a public getter.
- The gui commands `scroll_into_view_inset` (`virtual_list.rs:2796`) and `scroll_by_item` (:2826) enter
  `LayoutFeedback::command` and read live state.
- `step_height` (:973) reads tracked getters. Its only caller is a derived value (`select.rs:576`), which is the
  intended use.

## 4. `reveal_child` NIT: addressed

`scroll.rs:691-694`: `#[track_caller]`, `LayoutFeedback::command("ScrollHandle::reveal_child")` and `self.used()`.

**PASS**
