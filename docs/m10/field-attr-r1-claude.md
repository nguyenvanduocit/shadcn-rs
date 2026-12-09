# FIELD-ATTR r1: Claude review, FAIL

## C1 IMPORTANT: paint ops lose their cause when an input lays out the change first

The frame node stamps its cause with the reactive frame number. Paint accepts the cause only if that number still
matches, and `App::refresh` advances the number. So when an input refreshes, layout runs under n and paint runs
under n+1, and the cause is dropped. This hits every pointer move or keypress between a write and its frame, and
every key handler that writes.

Code path:
- app.rs:869-876: `route` calls `refresh()` before it routes the input.
- app.rs:1009-1021: `refresh` calls `begin_frame()` (n) and then `lay_out()`. app.rs:941 does the same after a key
  handler.
- layout/place.rs:1091-1095: the node is placed with `Charged { cause: placing (Signal), frame: n }`.
- app.rs:1276-1277: the granted frame calls `begin_frame()` again (n+1). Nothing is marked, so no node is placed.
- paint.rs:2972-2977 (scrollbar path at 3242-3247): `attr::open(Op::Record, site, node.charged.cause(), pass)`.
- layout/frame.rs:697-703: `Charged::cause()` returns UNKNOWN because n != n+1. attr.rs:276 falls back to the
  pass base, which paint.rs:1190 sets to UNKNOWN.

New failure class (proposed): "a stamp read on another clock's epoch". A producer marks a fact valid for one epoch
of clock X, and a later consumer reads it. Can an extra X boundary fall in between (an input refresh, a second
layout pass, a nested turn)?

Observed:
```
control: recorded 2 layout misses 4
control LayoutRun (kind, count): [(1, 3), (1, 1)]
control Record    (kind, count): [(1, 2)]
input: recorded 2 layout misses 3
input LayoutRun (kind, count): [(1, 2), (1, 1)]
input Record    (kind, count): [(0, 2)]
assertion failed: left 2, right 0
```

```rust
use gui::prelude::*;
use gui::window::Input;
use gui::{Color, Scenario, Signal, div, once, text_bound};
const RECORD: usize = 384; const HEADER: usize = 8; const ENTRY: usize = 28;
const OP_RECORD: u8 = 14; const OP_LAYOUT_RUN: u8 = 10;
fn u32_at(b: &[u8], at: usize) -> u32 { u32::from_le_bytes([b[at], b[at+1], b[at+2], b[at+3]]) }
fn entries(feed: &mut gui::profile::Feed) -> Vec<(u8, u32, u32)> {
    let mut last = Vec::new();
    feed.drain(|b| {
        let block = &b[RECORD..];
        let n = usize::from(u16::from_le_bytes([block[2], block[3]]));
        last = (0..n).map(|i| { let at = HEADER + i * ENTRY;
            (block[at + 9], u32_at(block, at + 4) >> 28, u32_at(block, at + 12)) }).collect();
    });
    last
}
fn of(es: &[(u8, u32, u32)], op: u8) -> Vec<(u32, u32)> { es.iter().filter(|e| e.0 == op).map(|e| (e.1, e.2)).collect() }

#[test]
fn repro_cl_record_cause_lost_when_an_input_lays_out_first() {
    let (sink, mut feed) = gui::profile::pool();
    sink.attach();
    let width = Signal::labeled("edited width", 40.0_f32);
    let mut s = Scenario::measuring(move || {
        div().child(once::component(move || {
            div().width(move || width.get()).height(25.0).background(Color::WHITE)
                .child(text_bound(move || format!("{}", width.get())))
        }).named("Resizable")).into_element()
    }, 200, 200, 1.0).unwrap();
    s.settle().unwrap(); s.frame("warm").unwrap(); entries(&mut feed);
    s.act("width", || width.set(70.0));                 // control
    let report = s.frame("edit").unwrap(); let es = entries(&mut feed);
    println!("control: recorded {} layout misses {}", report.paint.recorded, report.layout.misses);
    println!("control LayoutRun (kind, count): {:?}", of(&es, OP_LAYOUT_RUN));
    println!("control Record    (kind, count): {:?}", of(&es, OP_RECORD));
    s.act("width", || width.set(110.0));                // same edit, then an input before its frame
    s.send(Input::PointerMoved { x: 190.0, y: 190.0 });
    let report = s.frame("edit after input").unwrap(); let es = entries(&mut feed);
    println!("input: recorded {} layout misses {}", report.paint.recorded, report.layout.misses);
    println!("input LayoutRun (kind, count): {:?}", of(&es, OP_LAYOUT_RUN));
    println!("input Record    (kind, count): {:?}", of(&es, OP_RECORD));
    let unknown: u32 = of(&es, OP_RECORD).iter().filter(|r| r.0 == 0).map(|r| r.1).sum();
    assert_eq!(unknown, 0, "every chunk the edit re-recorded names its cause (kind 1, Signal)");
}
```

## PLAUSIBLE (not run)
- LayoutRun's "unchanged" is judged only on cache re-checks. Only `verify` (engine/mod.rs:1946-1966) passes
  `previous`. `compute` (~2055), `compute_missed` (~2119) and the boundary relayout (~1925) pass None, so a run on
  those paths always reports "changed".
- A window closed while it is current leaks its slot. `window_gone` (wire.rs:499-511) resets the window's pages,
  but the next `switch` (wire.rs:337-348) parks its state under the closed id, and nothing removes that entry.

## NIT
- `enable(true)` while profiling is already on drops live page claims: `set_on` calls `clear()` on any call
  (wire.rs:432-440). Run: the page went 1 → 0.
- The seeded referee is thin: one fixed tree with 16 width values, not a structural generator.
- `Tracked::get_compared(run: impl FnOnce, same: impl FnOnce)` forwards to the generic `update_over` (D262 edge
  rule).

## Sound
- Unsafe site 20: signatures, OnceLock timebase, expect/SAFETY/ADR row and inventory are all correct.
- Ticks to ns: u128 widening, saturation.
- The field_attr and pages tests pass.
