# FIELD-ATTR r1: Codex review, FAIL (paseo agent 364b76f5-8e2d-4cab-b489-94a61d7cf7fe)

Three IMPORTANT findings, all systemic, all reproduced through the public API (exit 101).

## A1. A nested window frame loses the outer window's layout attribution (classes 2, 16, 26)

Window A's width binding draws window B. When A resumes, its frame reports 1 layout miss but its attribution block holds 0 LayoutRun.

Root cause: both windows share one thread-local recording state.
- A starts it at layout/write.rs:371.
- B's pass overwrites it at layout/engine/attr.rs:102.
- B's guard disables it at attr.rs:224.
- A's next layout miss opens an op at layout/engine/mod.rs:2134, and the disabled recorder skips it at attr.rs:273.

Observed: left 0, right 1.

## A2. Revealing text charges its shape to Mount instead of the signal that revealed it

`visible` goes from false to true, which produces one Shape with cause kind 8 (Mount). The expected kind is 1 (Signal).

Root cause:
- Building a layout node gives it a mount cause unconditionally (layout/patch.rs:238).
- The first mark wins (layout/engine/mod.rs:1051).
- The run uses that mark (mod.rs:2134), and shaping inherits it (text/mod.rs:933).

The seeded referee only changes text on nodes that are already mounted (profile/wire/tests.rs:184), so it never sees this case.

Observed: left [8], right [1].

## A3. Nested owner scopes at the same component site choose the wrong page

The inner scope names its claim first, then the outer scope makes an unnamed claim. D315 says the outer claim wins, so the page should be 0. The record carried 1, the inner label.

Root cause: claims are ranked by component-path depth. Nested Scopes create distinct owners (reactive/scope.rs:26, :44), but both claims get the same site depth (profile/wire.rs:544). The earliest-claim tie-break then picks the inner claim (wire.rs:164).

Observed: left 1, right 0.

## Repro (crates/gui/tests/repro_cdx.rs, deleted)

```rust
use gui::{Scenario, profile, reactive::Scope, text};

#[test]
fn nested_window_frame_preserves_outer_layout_counts() {
    use gui::{div, prelude::*, reactive::Signal};
    use std::{cell::RefCell, rc::Rc};

    let mut b = Scenario::measuring(|| text("B"), 100, 100, 1.0).unwrap();
    b.settle().unwrap();
    let b = Rc::new(RefCell::new(b));
    let draw = Signal::new(false);
    let mut a = Scenario::measuring(
        move || div().width(move || {
            if draw.get() {
                b.borrow_mut().frame("B").unwrap();
                80.0
            } else {
                40.0
            }
        }),
        160, 100, 1.0,
    ).unwrap();
    a.settle().unwrap();

    let (sink, mut feed) = profile::pool();
    sink.attach();
    a.act("resize child", || draw.set(true));
    let report = a.frame("A").unwrap();
    assert!(report.layout.misses > 0);

    let mut runs = 0;
    feed.drain(|block| {
        // B completes first. The final block is A's.
        runs = block[392..].chunks_exact(28)
            .filter(|e| e[9] == 10)
            .map(|e| u64::from(u32::from_le_bytes(e[12..16].try_into().unwrap())))
            .sum();
    });
    assert_eq!(runs, report.layout.misses);
}

#[test]
fn newly_visible_text_inherits_the_show_signals_cause() {
    use gui::{component::show, reactive::Signal};

    let visible = Signal::labeled("visible", false);
    let mut s = Scenario::measuring(
        move || show(move || visible.get(), || text("now visible")),
        160, 100, 1.0,
    ).unwrap();
    s.settle().unwrap();

    let (sink, mut feed) = profile::pool();
    sink.attach();
    s.act("show", || visible.set(true));
    let report = s.frame("show").unwrap();
    assert!(report.shaped > 0);

    let mut kinds = Vec::new();
    feed.drain(|block| {
        for e in block[392..].chunks_exact(28) {
            if e[9] == 13 { // Shape
                kinds.push(e[7] >> 4);
            }
        }
    });
    assert_eq!(kinds, vec![1]); // Signal
}

#[test]
fn outer_owner_wins_when_both_claims_share_a_component_site() {
    let mut s = Scenario::measuring(|| text("page"), 100, 100, 1.0).unwrap();
    s.settle().unwrap();
    let mut held = None;
    s.act("claim inner first", || {
        let outer = Scope::new();
        held = Some(outer.run(|| {
            let inner = Scope::new();
            let nested = inner.run(profile::auto_page);
            nested.name("inner");
            (nested, profile::auto_page())
        }));
    });
    let record = s.frame("winner").unwrap().record.encode();
    assert_eq!(u16::from_le_bytes([record[4], record[5]]), 0);
    drop(held);
}
```
