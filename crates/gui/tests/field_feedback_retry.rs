//! A timed-out resize charges the UI commit once when its retry shows it.
#![cfg(feature = "testing")]
#![expect(
    clippy::expect_used,
    reason = "a failed virtual window or malformed record fails this test"
)]

use gui::prelude::*;
use gui::profile::{DrawnCounts, Feed, Handled, Joiner, Shows};
use gui::testing::{VirtualFault, VirtualWindow};
use gui::{Color, Element, div};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(8);
static SINK: Mutex<Option<gui::profile::Sink>> = Mutex::new(None);

fn setup() -> Box<dyn Fn() -> Element> {
    SINK.lock().expect("sink lock").take().expect("sink").attach();
    Box::new(|| {
        div()
            .size(pct(100.0))
            .background(Color::BLACK)
            .child(div().width(pct(50.0)).height(pct(50.0)).background(Color::WHITE))
            .into_element()
    })
}

struct Seen {
    commit: u64,
    shown: u64,
    header: Vec<u8>,
    drawn: Option<DrawnCounts>,
}

fn wait_for_show(feed: &mut Feed, after: u64) -> Vec<Seen> {
    let start = Instant::now();
    let mut seen = Vec::new();
    loop {
        feed.presents(|header, shows| {
            let word = |range: std::ops::Range<usize>| {
                u64::from_le_bytes(header.get(range).expect("header").try_into().expect("word"))
            };
            seen.push(Seen {
                commit: word(8..16),
                shown: word(48..56),
                header: header.to_vec(),
                drawn: shows.drawn,
            });
        });
        if seen.iter().any(|p| p.commit > after && p.shown != 0) {
            return seen;
        }
        assert!(
            start.elapsed() < TIMEOUT,
            "missing showing present after commit {after}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn field_detect_failed_draw_charges_its_retry() {
    let (sink, mut feed) = gui::profile::pool();
    *SINK.lock().expect("sink lock") = Some(sink);
    let mut window = VirtualWindow::start(setup, (64, 64), 1.0, Duration::from_nanos(16_666_667)).expect("window");
    window.wait_exact((64, 64), TIMEOUT).expect("initial size");
    let before = wait_for_show(&mut feed, 0);
    let initial = before.iter().find(|p| p.drawn.is_some()).expect("initial draw").commit;
    window.fault(VirtualFault::Timeout);
    window.resize((72, 68), 1.0);
    window.wait_exact((72, 68), TIMEOUT).expect("resized");
    let attempts = wait_for_show(&mut feed, initial);
    let failed = attempts
        .iter()
        .find(|p| p.commit > initial && p.shown == 0)
        .expect("failed draw");
    assert!(failed.drawn.is_none());

    let mut frame = [0_u8; 384];
    frame[0] = 1;
    frame[16..24].copy_from_slice(&failed.commit.to_le_bytes());
    let mut joiner = Joiner::default();
    let showing = attempts
        .iter()
        .find(|p| {
            let mut shows = Shows::new(&[], 16_666_667, None);
            shows.drawn = p.drawn;
            joiner
                .join(&mut frame, &p.header, &shows, &Handled::default())
                .is_some()
        })
        .expect("frame shown");
    assert_eq!(showing.commit, failed.commit);
    let encoded = u32::from_le_bytes(frame[204..208].try_into().expect("encoded"));
    assert!(encoded > 0, "shown commit {} lost its encodes", failed.commit);
}
