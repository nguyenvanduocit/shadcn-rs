# FOCUS-CHAIN round 1 · Codex · FAIL

**IMPORTANT — Closing sibling scopes together can restore focus to the unrelated sibling's trigger (class 4).** Two nonmodal scopes A and B have distinct, live explicit return targets. B's item holds focus immediately before both close. Declaring B first returns focus to B's trigger. Declaring A first returns focus to A's trigger. A single signal closes both, so the only changed input is declaration order.

At `crates/gui/src/focus.rs:1450` the close loop visits scopes in stack order. Line 1459 checks whether the focused node disappeared, without checking which closing scope contained it. At line 1479 the first scope restores its own target. The next scope sees that target alive and skips restoration at line 1460. The generator should vary sibling return targets independently and focus the same logical item before each permutation closes.

The fixed and seeded focus-chain tests and layer suite passed plain and cold (16 tests per mode), as did the named dropdown/dialog/toast acceptance test. They exercise disposal, nesting, replacement identity and a history-based referee (classes 3, 7, 8, 11). The custom check isolates class 4. No additional ranked findings.

## Check test

`crates/gui/tests/qa_focuschain_codex.rs` was deleted after both runs.

```rust
use gui::app::Scenario;
use gui::prelude::*;
use gui::{FocusHandle, FocusScope, Layer, Positioning, ScenarioError, Signal, deferred, div};

#[test]
fn closing_siblings_restores_the_focused_scopes_trigger() -> Result<(), ScenarioError> {
    for reverse in [true, false] {
        let open = Signal::new(false);
        let [a, b, a_item, b_item] = [(); 4].map(|_| FocusHandle::new());
        let mut s = Scenario::measuring(move || {
            let mut page = div().child(div().track_focus(a)).child(div().track_focus(b));
            let mut pairs = [(a, a_item), (b, b_item)];
            if reverse { pairs.reverse(); }
            for (trigger, item) in pairs {
                page = page.child(div().child(open.get().then(|| deferred(
                    Positioning::Fill,
                    div().layer(Layer::new().focus_scope(FocusScope::new().return_to(trigger)))
                        .child(div().track_focus(item)),
                ))));
            }
            page.into_element()
        }, 320, 240, 1.0)?;
        s.settle()?;
        s.act("open both", || open.set(true));
        s.settle()?;
        s.act("focus B", || b_item.focus());
        s.settle()?;
        assert_eq!(s.read(gui::focus::focused), Some(b_item.id()));
        s.act("close both", || open.set(false));
        s.settle()?;
        assert_eq!(s.read(gui::focus::focused), Some(b.id()), "reverse={reverse}, A={:?}", a.id());
    }
    Ok(())
}
```

## Plain run

```text
$ cargo test --locked -p gui --test qa_focuschain_codex
    Finished `test` profile [unoptimized] target(s) in 3.27s
     Running tests/qa_focuschain_codex.rs (/Volumes/Build/kiot-builds/cargo-intermediates/83/a4dd867f830591/debug/deps/qa_focuschain_codex-cb4150487301215f)

running 1 test
test closing_siblings_restores_the_focused_scopes_trigger ... FAILED

failures:

---- closing_siblings_restores_the_focused_scopes_trigger stdout ----

thread 'closing_siblings_restores_the_focused_scopes_trigger' (15402717) panicked at crates/gui/tests/qa_focuschain_codex.rs:31:9:
assertion `left == right` failed: reverse=false, A=FocusId(65540)
  left: Some(FocusId(65540))
 right: Some(FocusId(65541))
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    closing_siblings_restores_the_focused_scopes_trigger

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.74s

error: test failed, to rerun pass `-p gui --test qa_focuschain_codex`
```

## Cold run

```text
$ GUI_COLD_CHECK=1 cargo test --locked -p gui --test qa_focuschain_codex
    Finished `test` profile [unoptimized] target(s) in 1.83s
     Running tests/qa_focuschain_codex.rs (/Volumes/Build/kiot-builds/cargo-intermediates/83/a4dd867f830591/debug/deps/qa_focuschain_codex-cb4150487301215f)

running 1 test
test closing_siblings_restores_the_focused_scopes_trigger ... FAILED

failures:

---- closing_siblings_restores_the_focused_scopes_trigger stdout ----

thread 'closing_siblings_restores_the_focused_scopes_trigger' (15402687) panicked at crates/gui/tests/qa_focuschain_codex.rs:31:9:
assertion `left == right` failed: reverse=false, A=FocusId(65540)
  left: Some(FocusId(65540))
 right: Some(FocusId(65541))
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    closing_siblings_restores_the_focused_scopes_trigger

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.57s

error: test failed, to rerun pass `-p gui --test qa_focuschain_codex`
```
