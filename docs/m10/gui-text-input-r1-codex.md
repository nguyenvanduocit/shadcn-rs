# GUI-TEXT-INPUT round 1 · Codex

**FAIL — IMPORTANT.** A focused field accepts a character after its own keydown handler sets its tracked read-only flag. Returning `false` delegates the key to the field's default action. That action inserts the character using the writable mode from the start of dispatch.

`crates/gui/src/app.rs:818` refreshes the frame before routing the key. `crates/gui/src/interact.rs:3670` calls the field's handler, then passes the same frame to `self.edit` at line 3675. The read-only guard at line 4042 consequently sees the old mode. The supplied tests exercise locking between events. This check changes the mode between the handler and the default edit within one event.

```rust
use gui::prelude::*;
use gui::{Scenario, Signal, TextField, text_input};

#[test]
fn lock_during_keydown() {
    let field = TextField::new("a");
    let locked = Signal::new(false);
    let mut s = Scenario::measuring(move || {
        text_input(&field)
            .read_only(move || locked.get())
            .on_key_down(move |_| {
                locked.set(true);
                false
            })
            .into_element()
    }, 200, 80, 1.0).unwrap();
    s.settle().unwrap();
    s.act("focus", || field.focus.focus());
    s.type_text("x");
    assert!(locked.get_untracked());
    assert_eq!(field.text(), "a");
}
```

Plain output:

```text
thread 'lock_during_keydown' (15992409) panicked at crates/gui/tests/qa_textinput_codex.rs:21:5:
assertion `left == right` failed
  left: "ax"
 right: "a"

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.52s
```

`GUI_COLD_CHECK=1` output:

```text
thread 'lock_during_keydown' (15992410) panicked at crates/gui/tests/qa_textinput_codex.rs:21:5:
assertion `left == right` failed
  left: "ax"
 right: "a"

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.51s
```

All four supplied scenarios passed in both modes, covering classes 1, 2, 6, 8, 10, 11 and 13. All 76 filtered edit and interaction unit tests passed in each mode. No additional findings. Deleted `crates/gui/tests/qa_textinput_codex.rs`.
