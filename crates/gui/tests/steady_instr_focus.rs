//! Failure class 13 (a scan over the page in every steady frame), STEADY-INSTR
//! (D333, issue 909): a steady frame with focus on a node near the end of the
//! page finds that node in O(1), not by walking the nodes before it.
//!
//! SCROLL-SPACE (6c7ac438) made `focus::publish` take a page's focusable
//! nodes under `(epoch, focus_revision)` so a scroll-only commit publishes
//! nothing; `focus::node_of` still asked for them under
//! `(epoch, slot_changes.end())`, never the same pair, so every `node_of` in
//! a steady frame (`focus::drop_lost`, once a frame) missed the table and
//! walked the frame's entries up to the focused one: 53,000 instructions
//! a frame on the message-scroller page (705 nodes), none of it a change.
//!
//! The phase `drop_lost` of a steady frame is that one call
//! ([`gui::testing::phase`]). It must not move with the page.
//!
//! `cargo test -q --release --locked -p gui --features testing --test steady_instr_focus`
#![cfg(feature = "testing")]
#![expect(clippy::expect_used, reason = "a measurement fixture")]

use std::time::Duration;

use gui::prelude::*;
use gui::testing::phase;
use gui::{Color, FocusHandle, Scenario, ScenarioError, div, text};

const REFRESH: Duration = Duration::from_nanos(16_666_667);
const FRAMES: u32 = 20;

/// A column of `nodes` boxes with a composer as its last child, focused.
fn page(nodes: usize) -> Result<Scenario, ScenarioError> {
    let composer = FocusHandle::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .size(pct(100.0))
                .background(Color::WHITE)
                .children((0..nodes / 2).map(|i| {
                    div()
                        .height(1.0)
                        .background(Color::WHITE)
                        .child(text(format!("row {i}")))
                }))
                .child(div().height(32.0).track_focus(composer).child(text("Send")))
        },
        960,
        640,
        2.0,
    )?;
    s.settle()?;
    s.act("focus the composer", || composer.focus());
    s.settle()?;
    s.rest(Duration::from_secs(2))?;
    s.take_reports();
    Ok(s)
}

/// What the focus rules of a steady frame retire in `drop_lost`, per frame.
fn drop_lost(nodes: usize) -> Result<u64, ScenarioError> {
    let mut s = page(nodes)?;
    for _ in 0..16 {
        s.wait(REFRESH);
        s.settle()?;
    }
    phase::arm().expect("an instruction counter");
    for _ in 0..FRAMES {
        s.wait(REFRESH);
        s.settle()?;
    }
    let spent = phase::take();
    Ok(spent.of("drop_lost").checked_div(u64::from(FRAMES)).unwrap_or(0))
}

#[test]
fn a_steady_frame_finds_the_focused_node_without_walking_the_page() -> Result<(), ScenarioError> {
    if gui::instructions::Instructions::start().is_err() {
        return Ok(());
    }
    let (small, large) = (drop_lost(40)?, drop_lost(800)?);
    println!("STEADY_INSTR-MEASURE focus_lookup: drop_lost_40_nodes {small} drop_lost_800_nodes {large}");
    assert!(
        large <= small.saturating_mul(2).saturating_add(1_000),
        "a steady frame with focus on the last of 800 nodes retires {large} instructions finding it, {small} on 40: it walks the page"
    );
    Ok(())
}
