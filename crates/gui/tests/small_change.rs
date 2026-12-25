//! A small change costs its own size, whatever holds it (D519): the same
//! edit in ten times the content, in a container ten times as large, visits
//! no more nodes and redraws no more pixels. Counts, not times, so it says
//! the same on every machine.
//!
//! A new kind of container, or a new way to change one node, is a line in
//! [`HOLDERS`] or [`EDITS`]. And what plays on its own costs the UI thread
//! nothing (D521): a new property to animate is a line in [`loops`].

use std::time::{Duration, Instant};

use gui::motion::{Extent, Keyframe, Pose};
use gui::prelude::*;
use gui::style::{BackgroundImage, Calc, Filter, LinearGradient, Stop, StopColor};
use gui::{Animation, Color, Element, Icon, RunOptions, Scenario, ScrollFade, Signal, div, icon, text, text_bound};

/// A container of the content it is given.
type Holder = fn(Element) -> Element;

/// Each kind of container: what it makes of the content it is given, and
/// whether that is drawn into a layer of its own.
const HOLDERS: [(&str, bool, Holder); 10] = [
    ("a box", false, |c| div().size(pct(100.0)).child(c).into_element()),
    ("a scroller", false, |c| scroller(c).into_element()),
    ("a rounded clip", false, |c| {
        div()
            .size(pct(100.0))
            .radius(12.0)
            .overflow(Overflow::Hidden)
            .child(c)
            .into_element()
    }),
    ("a scroller with a faded edge", true, |c| faded(c).into_element()),
    ("a faded group", true, |c| {
        div()
            .size(pct(100.0))
            .background(Color::hex(0xf4f4f5))
            .opacity(0.5)
            .child(c)
            .into_element()
    }),
    ("a filtered group", true, |c| {
        div()
            .size(pct(100.0))
            .filters([Filter::Brightness(0.9)])
            .child(c)
            .into_element()
    }),
    ("a faded edge in a filtered group", true, |c| {
        div()
            .size(pct(100.0))
            .filters([Filter::Brightness(0.9)])
            .child(faded(c))
            .into_element()
    }),
    ("a scaled group", true, |c| faded(c).scale(0.5).into_element()),
    ("a box with an out-of-flow one", false, |c| {
        div()
            .size(pct(100.0))
            .child(c)
            .child(
                div()
                    .position(Position::Absolute)
                    .right(0.0)
                    .bottom(0.0)
                    .width(20.0)
                    .height(20.0)
                    .background(Color::BLACK),
            )
            .into_element()
    }),
    ("a grid", false, |c| {
        div().size(pct(100.0)).display(Display::Grid).child(c).into_element()
    }),
];

/// It scrolls: what follows the content is out of sight.
fn scroller(c: Element) -> gui::Div {
    div()
        .size(pct(100.0))
        .overflow_y(Overflow::Scroll)
        .overflow_x(Overflow::Hidden)
        .child(c)
        .child(div().height(200.0))
}

/// Cove's chat: a scroller whose lower edge fades while there is more below.
fn faded(c: Element) -> gui::Div {
    scroller(c).mask(ScrollFade::new(Axis::Vertical).start(false).end(true).size(Some(20.0)))
}

/// The small things that change in it, and whether the engine plays the
/// change by itself (a spinner) rather than a signal making it.
const EDITS: [(&str, bool); 6] = [
    ("a colour", false),
    ("a word", false),
    ("an opacity", false),
    ("a last row growing", false),
    ("a spinner", true),
    ("a sliding background", true),
];

/// Every property an animation moves, a pose of it, and whether each step
/// of it needs a frame of the UI thread. The render thread plays a loop
/// that does not, so the UI thread sleeps while it turns.
fn loops() -> [(&'static str, bool, Pose); 9] {
    let rest = Pose::default();
    [
        ("opacity", false, rest.opacity(Some(0.2))),
        ("blur", false, rest.blur(Some(3.0))),
        ("translate_x", false, rest.translate_x(Some(Calc::px(9.0)))),
        ("translate_y", false, rest.translate_y(Some(Calc::px(9.0)))),
        ("toward_anchor", false, rest.toward_anchor(Some(9.0))),
        ("scale", false, rest.scale(Some(0.5))),
        ("rotate", false, rest.rotate(Some(90.0))),
        // What is around it lays out again.
        ("height", true, rest.height(Some(Extent::Px(9.0)))),
        ("background_x", false, rest.background_x(Some(1.0))),
    ]
}

/// `rows` rows of 10 px, with what `edit` changes in the third (or the last).
fn content(edit: usize, rows: usize, on: Signal<bool>) -> Element {
    let small = move || {
        let b = div().width(14.0).height(10.0);
        match edit {
            0 => b
                .background(move || if on.get() { Color::BLACK } else { Color::WHITE })
                .into_element(),
            1 => b
                .child(
                    text_bound(move || if on.get() { "on" } else { "no" }.to_owned())
                        .text_size(8.0)
                        .line_height(10.0),
                )
                .into_element(),
            2 => b
                .background(Color::BLACK)
                .opacity(move || if on.get() { 1.0 } else { 0.5 })
                .into_element(),
            3 => b.into_element(),
            4 => icon(Icon::LoaderCircle)
                .size(10.0)
                .animation(Animation::spin())
                .into_element(),
            _ => sliding(b)
                .animation(looping(Pose::default().background_x(Some(1.0))))
                .into_element(),
        }
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .children((0..rows).map(move |i| {
            let row = div()
                .display(Display::Flex)
                .flex_shrink(0.0)
                .child(text(format!("row {i}")).text_size(8.0).line_height(10.0));
            let row = if edit == 3 && i.saturating_add(1) == rows {
                row.height(move || if on.get() { 14.0 } else { 10.0 })
            } else {
                row.height(10.0)
            };
            if i == 2 { row.child(small()) } else { row }
        }))
        .into_element()
}

/// `b` with a gradient half as wide as it is, at its left.
fn sliding(b: gui::Div) -> gui::Div {
    let stop = |color, at| Stop {
        color: StopColor::Color(color),
        at: Calc::fraction(at),
    };
    let image = BackgroundImage::new(LinearGradient::new(
        90.0,
        [stop(Color::BLACK, 0.0), stop(Color::WHITE, 1.0)].into(),
    ));
    b.background_image(image.size([Calc::fraction(0.5), Calc::fraction(1.0)]))
}

/// From a node's own values to `pose`, over and over.
fn looping(pose: Pose) -> Animation {
    Animation::new(vec![Keyframe::new(1.0, pose)], 1.0, Easing::Linear).infinite()
}

/// The work of one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cost {
    resolved: u64,
    placed: u64,
    recorded: usize,
    encoded: usize,
    /// Pixels redrawn on the canvas, and in the layers' textures.
    canvas: u64,
    layers: u64,
}

/// The most a frame of `edit` in `holder` costs, over a few.
#[expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]
fn cost(holder: Holder, edit: usize, plays: bool, rows: usize) -> Cost {
    let on = Signal::new(false);
    // Room for every row and the last one's growth.
    let height = u32::try_from(rows.saturating_mul(10).saturating_add(40)).expect("a height");
    let mut s = Scenario::measuring(move || holder(content(edit, rows, on)), 200, height, 1.0).expect("a scenario");
    s.frame("first").expect("a frame");
    s.frame("rest").expect("a frame");
    if plays {
        s.play_motion();
        s.wait(Duration::from_millis(40));
        s.frame("starts").expect("a frame");
    }
    let mut most: Option<Cost> = None;
    for step in 0..4 {
        if plays {
            s.wait(Duration::from_millis(40));
        } else {
            s.act("edit", || on.set(step % 2 == 0));
        }
        let r = s.frame("edited").expect("a frame");
        assert!(r.drawn.submitted, "the edit shows: {}", r.drawn);
        let now = Cost {
            resolved: r.visits.resolved,
            placed: r.visits.placed,
            recorded: r.paint.recorded,
            encoded: r.drawn.encoded,
            canvas: r.drawn.damage,
            layers: r.drawn.layer_damage,
        };
        most = Some(most.map_or(now, |m| Cost {
            resolved: m.resolved.max(now.resolved),
            placed: m.placed.max(now.placed),
            recorded: m.recorded.max(now.recorded),
            encoded: m.encoded.max(now.encoded),
            canvas: m.canvas.max(now.canvas),
            layers: m.layers.max(now.layers),
        }));
    }
    most.expect("a frame was drawn")
}

/// What `large` costs over `small` in nodes, or in pixels past what a
/// different place on the pixel grid explains.
fn grew(small: Cost, large: Cost) -> bool {
    let pixels = |small: u64, large: u64| large.saturating_sub(small) > (small / 4).saturating_add(64);
    large.resolved > small.resolved
        || large.placed > small.placed
        || large.recorded > small.recorded
        || large.encoded > small.encoded
        || pixels(small.canvas, large.canvas)
        || pixels(small.layers, large.layers)
}

/// `edit` in every holder, at 20 rows and at 200.
#[expect(clippy::expect_used, reason = "an edit that is not listed is a failed test")]
fn costs_the_same(edit: usize) {
    let (what, plays) = *EDITS.get(edit).expect("an edit");
    let mut wrong = Vec::new();
    for (name, layered, holder) in HOLDERS {
        let (small, large) = (cost(holder, edit, plays, 20), cost(holder, edit, plays, 200));
        assert_eq!(
            large.layers > 0,
            layered,
            "{what} in {name} is drawn into a layer: {large:?}"
        );
        if grew(small, large) {
            wrong.push(format!("in {name}:\n   20 rows {small:?}\n  200 rows {large:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{what} costs more in ten times the content\n{}",
        wrong.join("\n")
    );
}

// One test each, so they run at the same time.

#[test]
fn a_colour_costs_its_own_size() {
    costs_the_same(0);
}

#[test]
fn a_word_costs_its_own_size() {
    costs_the_same(1);
}

#[test]
fn an_opacity_costs_its_own_size() {
    costs_the_same(2);
}

#[test]
fn a_growing_row_costs_its_own_size() {
    costs_the_same(3);
}

#[test]
fn a_spinner_costs_its_own_size() {
    costs_the_same(4);
}

#[test]
fn a_sliding_background_costs_its_own_size() {
    costs_the_same(5);
}

/// How many of 30 frames in a row the UI thread made, once `pose` loops.
#[expect(clippy::expect_used, reason = "a window that cannot run is a failed test")]
fn ui_frames(pose: Pose) -> usize {
    let w = gui::offscreen(
        move || {
            move || {
                sliding(div().width(40.0).height(20.0))
                    .animation(looping(pose))
                    .into_element()
            }
        },
        RunOptions::default(),
        (100, 100),
        1.0,
        Duration::from_millis(16),
    )
    .expect("a window");
    let start = Instant::now();
    let mut frames = Vec::new();
    while frames.len() < 40 {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "it plays: {} frames",
            frames.len()
        );
        std::thread::sleep(Duration::from_millis(50));
        frames.extend(w.take_frames());
    }
    drop(w);
    // The first ones start it.
    frames.iter().skip(10).take(30).filter(|f| f.commit.is_some()).count()
}

/// A loop that wakes the UI thread for each of its frames spends a frame's
/// build, layout and paint on nothing the app changed.
#[test]
fn a_loop_plays_without_the_ui_thread() {
    let known = loops().map(|(name, ..)| name);
    let all = format!("{:?}", Pose::default());
    for name in all.split(['{', ',']).filter_map(|f| Some(f.split_once(':')?.0.trim())) {
        assert!(known.contains(&name), "`Pose::{name}` is not in `loops`");
    }
    let wrong: Vec<String> = std::thread::scope(|s| {
        loops()
            .map(|(name, needs, pose)| s.spawn(move || (name, needs, ui_frames(pose))))
            .into_iter()
            .filter_map(|t| match t.join() {
                Ok((name, needs, made)) => {
                    (needs != (made > 3)).then(|| format!("{name}: the UI thread made {made} of 30 frames"))
                }
                Err(_) => Some("a loop did not play".to_owned()),
            })
            .collect()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
