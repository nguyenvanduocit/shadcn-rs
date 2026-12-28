//! A message scroller whose list needs more rounds of layout than a frame gives everything else (#1249).

use std::time::Duration;

use gui::prelude::*;
use gui::{Scenario, ScenarioError, Signal, div};
use shadcn::{MessageScrollerProps, message_scroller, message_scroller_provider};

type Rows = Signal<Vec<(String, f32)>>;

/// A thread 560 px high that follows its end.
fn thread(rows: Rows) -> Result<Scenario, ScenarioError> {
    let mut scene = Scenario::measuring(
        move || {
            let props = MessageScrollerProps::default().auto_scroll(true);
            let body = message_scroller_provider(props, move |state| {
                message_scroller().child(state.viewport(
                    rows,
                    |(id, _): &(String, f32)| (id.as_str(), false),
                    move |_, row| div().height(move || row.with(|(_, h)| *h)),
                ))
            });
            div().width(900.0).height(560.0).child(body).into_element()
        },
        900,
        560,
        1.0,
    )?;
    for _ in 0..3 {
        scene.settle()?;
    }
    Ok(scene)
}

/// The rows drawn, top and bottom from the viewport's top.
fn drawn(scene: &Scenario) -> Vec<(f32, f32)> {
    let frame = scene.last();
    frame
        .walk()
        .filter(|n| n.name == Some("message-scroller-item"))
        .map(|n| gui::testing::window_bounds(frame, n))
        .map(|b| (b.y, b.y + b.height))
        .filter(|&(top, bottom)| top < 560.0 && bottom > 0.0)
        .collect()
}

/// Long replies that were read before fold at the end of the thread: what the first two frames draw, and what stays.
fn fold(replies: usize) -> Result<[Vec<(f32, f32)>; 3], ScenarioError> {
    let rows = Signal::new((0..60).map(|i| (format!("m{i}"), 1000.0)).collect::<Vec<_>>());
    let mut scene = thread(rows)?;
    scene.hover(200.0, 200.0);
    // Read them, so the list knows their heights, and come back to the end.
    for dy in [-800.0, 800.0] {
        for _ in 0..20 {
            scene.wheel(dy);
            scene.settle()?;
        }
    }
    scene.act("fold", || {
        rows.update(|r| r.iter_mut().rev().take(replies).for_each(|r| r.1 = 24.0))
    });
    scene.frame("folded")?;
    let first = drawn(&scene);
    scene.frame("next")?;
    let next = drawn(&scene);
    scene.wait(Duration::from_millis(400));
    scene.settle()?;
    let settled = drawn(&scene);
    assert_eq!(settled.last().map(|r| r.1), Some(560.0), "it follows the end");
    Ok([first, next, settled])
}

#[test]
fn six_replies_that_fold_leave_no_gap_for_a_frame() -> Result<(), ScenarioError> {
    let [first, _, settled] = fold(6)?;
    assert_eq!(first, settled);
    Ok(())
}

#[test]
fn twelve_replies_that_fold_are_right_in_the_next_frame() -> Result<(), ScenarioError> {
    let [first, next, settled] = fold(12)?;
    // #1249: the 32 px still missing below the last row are what is left.
    assert_eq!(first.last().map(|r| r.1), Some(528.0));
    assert_eq!(next, settled);
    Ok(())
}
