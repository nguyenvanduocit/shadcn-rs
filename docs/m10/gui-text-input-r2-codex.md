# GUI-TEXT-INPUT round 2 · Codex

**FAIL.** The original round-1 scenario is **FIXED**. The keydown handler locks the field and returns false, and the text stays `a` in both plain and cold runs.

**Continuation rule — NOT FIXED for direct public dispatch.** `Pipeline::route_key` refreshes after the handler. The public `InputState::key_repeated` and `InputState::key` entry points at `crates/gui/src/interact.rs:3641` and `:3650` call `begin_key` and `finish_key` with the same frame. The handler sets the lock, but the edit still sees the earlier writable mode. Both entry points produced `ax`. Window and Scenario dispatch use the corrected pipeline.

The six permanent scenarios passed plain and cold. They cover ordinary and repeated keys across lock, focus transfer and removal, and SetValue immediately after locking. Paste uses the same default key edit. IME dispatch refreshes before checking the focused field's mode and has no intervening field callback. The lock/move/remove matrix sends character keys and repeats only. The first-panic fallback is documented at `crates/gui/src/element.rs:609`. The interact filter passed 75 tests and the edit filter passed 16 in each mode.

## Direct dispatch repro

```rust
use gui::prelude::*;
use gui::{Scenario, Signal, TextField, text_input};

#[test]
fn public_key_continuations() {
    let mut values = Vec::new();
    for repeat in [false, true] {
        let field = TextField::new("a");
        let locked = Signal::new(false);
        let mut s = Scenario::measuring(move || {
            text_input(&field).read_only(move || locked.get())
                .on_key_down(move |_| { locked.set(true); false }).into_element()
        }, 200, 80, 1.0).unwrap();
        s.settle().unwrap();
        s.act("focus", || field.focus.focus());
        s.settle().unwrap();
        let frame = s.last().clone();
        s.act("key", || {
            let mut input = gui::interact::InputState::default();
            let mut text = gui::text::TextSystem::new();
            let key = gui::KeyEvent { key: gui::Key::Character("x".into()),
                text: Some("x".into()), modifiers: Default::default() };
            if repeat { input.key_repeated(&frame, &mut text, &key); }
            else { input.key(&frame, &mut text, &key); }
        });
        assert!(locked.get_untracked());
        values.push(field.text());
    }
    assert_eq!(values, ["a", "a"]);
}
```

`cargo test --locked -p gui --test poc_codex` produced this result both plain and with `GUI_COLD_CHECK=1`:

```text
test lock_during_keydown ... ok
test public_key_continuations ... FAILED

assertion `left == right` failed
  left: ["ax", "ax"]
 right: ["a", "a"]
```

Deleted the temporary check file `crates/gui/tests/poc_codex.rs`.
