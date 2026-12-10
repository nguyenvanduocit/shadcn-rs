**FAIL — TIMER-SPAN r2, Codex.** All five original findings are fixed. The requested D1 rehover check reproduced one in-scope IMPORTANT.

1. **FIXED (systemic).** A short delivery followed by 75 ms of other work emitted one record. `engine/turn.rs:246,257` brackets the turn and `profile/wire.rs:1382–1405` includes its remaining time.
2. **FIXED (systemic).** A’s timer draining B’s 75 ms timer emitted one record. `wire.rs:420,476,1313–1331` charges time before switching windows and resolves B separately.
3. **FIXED (systemic).** Dirty A no longer suppresses idle B’s record. `component.rs:1023,1783` marks the affected window and `wire.rs:1338,1386` retains its pending state.
4. **FIXED (systemic).** The timer-inside-input repro passed its elapsed-time bound. `wire.rs:432,1149,1226` gives the interval to the outermost category in that window.
5. **FIXED (architectural).** The investigator retained real `(frame, commit)` pairs `[(1,1),(2,0),(3,2)]`. The original synthetic duplicate still retained only commit 7. The producer now assigns and advances a unique record number at `wire.rs:1495,1606`. These five checks passed on macOS.

**(a, c) IMPORTANT (systemic) — rehover misattributes a timer to commit 0.** A hover callback drained a 75 ms timer and `converge` returned true. Expected the ensuing frame to carry the timer. Actual repro output: `expected timer on rehover frame, (commit, timer ms) [(0, 84), (2, 0)]` (exit 101). Rehover sets only pipeline dirty at `app.rs:867–871`. At turn exit (`engine/turn.rs:257`), `wire.rs:1309,1386–1418` sees no pending frame and publishes the stall early. This reproduces the D1 risk for rehover. Held scroll and motion remain unverified.

```rust
use gui::{clock, profile, compositor::{Headless, MainFrame, Presented, Shown}, prelude::*, window::Input};
use std::{thread::sleep, time::Duration};
#[test] fn rehover_that_drains_a_timer_requests_a_frame() {
    let (sink, mut feed) = profile::pool(); sink.attach();
    let mut p = gui::app::Pipeline::new(|| gui::div().size(40.).on_hover(|over| { if over { clock::after(Duration::ZERO, || sleep(Duration::from_millis(75))); assert!(clock::run_due_timers()); } }).into_element(), false);
    let mut h = Headless::new(gui::gpu::GpuRenderer::headless().unwrap(), gui::text::Glyphs::for_os(), false); let mut stats = Default::default();
    p.draw_with(&mut h, MainFrame::at(1000_u64), (64,64), 1., &mut stats); p.input_shown(Input::PointerMoved{x:10.,y:10.}, &Shown::Frame(std::sync::Arc::new(Presented::default())));
    feed.drain(|_,_| {}); assert!(p.converge(&h.shown())); p.draw_with(&mut h, MainFrame::at(1100_u64), (64,64), 1., &mut stats);
    let mut rows = Vec::new(); feed.drain(|r,_| rows.push((u64::from_le_bytes(r[16..24].try_into().unwrap()), u32::from_le_bytes(r[44..48].try_into().unwrap()) / 1_000_000)));
    assert!(rows.iter().any(|&(commit,ms)| commit != 0 && ms >= 75), "expected timer on rehover frame, (commit, timer ms) {rows:?}"); }
```

**(b) The comparison spans FIELD-ATTR.** The old scroll_10k workload already ran 155 layouts, 102 shapes and 154 paint records (`field-attr-before.log:357`), exactly the 411 additional timed ops and 822 touches. FIELD-ATTR charges each through `layout/engine/attr.rs:226` → `wire.rs:1097` → `span.rs:295–304`. Its pre-TIMER-SPAN review already measured App Data at 920–921 ops. The deltas give no evidence of delivery double counting. Steady idle remains zero.
The temporary Codex repro file was deleted.
