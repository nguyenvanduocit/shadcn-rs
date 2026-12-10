# FIELD-FEEDBACK r1 — reviewer findings with repro code

Reviewers: Codex 440157f3 (PASS, 1 plausible + 1 NIT), Claude ae1befbf46e38e5ad (FAIL, 1 IMPORTANT).
Merged FAIL. Decision and items: docs/m10/handoff-field-feedback.md "Round 2 brief".

## Claude IMPORTANT — failed first draw: retry shows the commit, counts reach no frame

Run: `SHADCN_RS_AGENT=... cargo test -p gui --features testing --test repro_cl -- --nocapture`

```rust
#![expect(clippy::expect_used, clippy::print_stderr, reason = "review repro")]
use gui::prelude::*;
use gui::profile::{DrawnCounts, Handled, Joiner, Shows};
use gui::testing::{VirtualFault, VirtualWindow};
use gui::{Color, Element, div};
use std::sync::Mutex;
use std::time::Duration;

static SINK: Mutex<Option<gui::profile::Sink>> = Mutex::new(None);
fn page() -> Element {
    div().size(pct(100.0)).background(Color::hex(0x0c1722))
        .child(div().width(pct(50.0)).height(pct(50.0)).background(Color::WHITE)).into_element()
}
fn setup() -> Box<dyn Fn() -> Element> {
    if let Some(sink) = SINK.lock().expect("sink").take() { sink.attach(); }
    Box::new(page)
}
#[derive(Debug, Clone)]
struct Seen { commit: u64, flags: u8, shown_ns: u64, encoded: Option<u64>, header: Vec<u8>, drawn: Option<DrawnCounts> }
fn drain(feed: &mut gui::profile::Feed, out: &mut Vec<Seen>) {
    feed.presents(|h, shows| out.push(Seen {
        commit: u64::from_le_bytes(h[8..16].try_into().expect("commit")), flags: h[1],
        shown_ns: u64::from_le_bytes(h[48..56].try_into().expect("shown")),
        encoded: shows.drawn.map(|d| d.encoded), header: h.to_vec(), drawn: shows.drawn,
    }));
}
/// The worker's join (worker/join.rs:75-90): first present the Joiner accepts, in order.
fn join_frame(commit: u64, presents: &[Seen]) -> (Option<u64>, u32) {
    let mut frame = [0u8; 384];
    frame[0] = 1;
    frame[16..24].copy_from_slice(&commit.to_le_bytes());
    let mut joiner = Joiner::default();
    for p in presents {
        let mut shows = Shows::new(&[], 16_666_667, None);
        shows.drawn = p.drawn;
        if joiner.join(&mut frame, &p.header, &shows, &Handled::default()).is_some() {
            return (Some(p.commit), u32::from_le_bytes(frame[204..208].try_into().expect("encoded")));
        }
    }
    (None, 0)
}
#[test]
fn repro_cl_failed_first_draw_loses_counts() {
    const TIMEOUT: Duration = Duration::from_secs(8);
    let (sink, mut feed) = gui::profile::pool();
    *SINK.lock().expect("sink") = Some(sink);
    let mut size = (64, 64);
    let mut window = VirtualWindow::start(setup, size, 1.0, Duration::from_nanos(16_666_667)).expect("virtual window");
    window.wait_exact(size, TIMEOUT).expect("first frame");
    std::thread::sleep(Duration::from_millis(200));
    let mut seen = Vec::new();
    drain(&mut feed, &mut seen);
    let before = seen.len();
    let control = seen.iter().rev().find(|p| p.encoded.is_some()).map(|p| p.commit).expect("a drawn commit");
    eprintln!("control frame {control}: joined (present commit, encoded) = {:?}", join_frame(control, &seen));
    window.fault(VirtualFault::Timeout);
    size = (72, 68);
    window.resize(size, 1.0);
    window.wait_exact(size, TIMEOUT).expect("exact after fault");
    std::thread::sleep(Duration::from_millis(300));
    drain(&mut feed, &mut seen);
    for s in &seen { eprintln!("present commit {} flags {} shown_ns {} drawn.encoded {:?}", s.commit, s.flags, s.shown_ns, s.encoded); }
    let faulted = seen[before..].iter().map(|p| p.commit).max().expect("a present after the fault");
    let joined = join_frame(faulted, &seen);
    eprintln!("frame {faulted}: joined (present commit, encoded) = {joined:?}");
    assert_eq!(joined.0, Some(faulted), "frame {faulted} is shown by a present of its own commit");
    assert!(joined.1 > 0, "frame {faulted} was drawn and shown, yet carries no draw counts");
    drop(window);
}
```

Observed r1:
```
control frame 1: joined (present commit, encoded) = (Some(1), 2)
present commit 0 flags 1 shown_ns 17739292 drawn.encoded None
present commit 1 flags 24 shown_ns 53047667 drawn.encoded Some(2)
present commit 2 flags 16 shown_ns 0 drawn.encoded None
present commit 2 flags 24 shown_ns 408367167 drawn.encoded None
frame 2: joined (present commit, encoded) = (Some(2), 0)
panicked: frame 2 was drawn and shown, yet carries no draw counts
```

## Codex PLAUSIBLE — counts sampled before end_frame (overlay-removal blit)

Unit test in `gpu::tests` (not run, private API) — in the Round 2 brief, item 2.

## NITs and out-of-scope

- Codex: seeded referee renewals always use a fresh commit (`first` advances), wire/tests.rs:46.
- Claude: atlas bytes lost in a non-submitting draw (frame.rs:1997, :2177); generator skips the worker
  `Frames` queue; `DrawnCounts::window_px` pub(crate).
- Claude out-of-scope: issue 895 (field_profile.py encoded as steady work, re-homed to FIELD-FEEDBACK),
  issue 896 (image texture uploads uncounted, FIELD-DETECT).
- Claude plausible: WITHOUT_UI draw of a UI commit while a grant is owed (thread.rs:1622).
