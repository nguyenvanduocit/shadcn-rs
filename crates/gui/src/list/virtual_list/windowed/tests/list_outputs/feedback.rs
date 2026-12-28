//! Commands read the live model. Publications must describe a complete pass.
use super::*;
use crate::ScrollHandle;
use crate::scroll::Align;

fn command_then_wheel(target: u64, delta: f32, expected: f32) {
    let l = ListState::new(20.0);
    let mut s = simple(l);
    let command = Signal::new(target);
    let runs = Rc::new(Cell::new(0_u32));
    let count = runs.clone();
    let owner = Effect::new(move || {
        count.set(count.get().saturating_add(1));
        l.scroll_into_view(command.get());
    });
    s.settle().unwrap();
    assert_eq!(l.view().top, f64::from(expected - delta));
    s.hover(20.0, 20.0);
    assert!(s.wheel(delta));
    s.frame("reader after a one-shot command").unwrap();
    let anchor = frame_anchor(&s, 100, |_| 20.0);
    let top = crate::convert::u64_to_f64(anchor.row) * 20.0 + f64::from(anchor.offset);
    assert_eq!(
        (top, l.view().top, runs.get()),
        (f64::from(expected), f64::from(expected), 1)
    );
    owner.dispose();
}

#[test]
fn class60_poc_reveal_command() {
    command_then_wheel(0, 60.0, 60.0);
}

#[test]
fn class60_effect_reveals_once_before_the_reader_scrolls_up() {
    command_then_wheel(10, -60.0, 60.0);
}

#[test]
fn class60_poc_append_then_reveal() {
    append_then_reveal();
}

fn append_then_reveal() {
    let l = ListState::new(20.0);
    let count = Signal::new(100);
    let mut s = hundred(move || {
        virtual_each(&l, move || count.get(), |i| i, |_| div().height(20.0))
            .height(100.0)
            .into_element()
    });
    let owner = watch(
        move || l.view().top,
        move |y, _| {
            if *y == 20.0 {
                l.splice(100, 0, 1);
                count.set(101);
                l.scroll_into_view(100);
            }
        },
    );
    s.act("start", || l.scroll_to_row(1));
    s.frame("append and reveal").unwrap();
    assert_eq!((l.len(), l.view().top), (101, 1920.0));
    assert_eq!(frame_anchor(&s, 101, |_| 20.0).row, 96);
    owner.dispose();
}

fn scroller(h: ScrollHandle, height: Signal<f32>) -> Scenario {
    hundred(move || {
        div()
            .width(100.0)
            .height(100.0)
            .overflow_y(crate::Overflow::Scroll)
            .track_scroll(&h)
            .child(div().height(20.0).key(4))
            .child(div().height(move || height.get()))
            .into_element()
    })
}

#[test]
fn class2_poc_unread() {
    for writes in [false, true] {
        let h = ScrollHandle::new();
        let height = Signal::new(280.0);
        let mut s = scroller(h, height);
        let before = crate::app::FEEDBACK_PASSES.with(Cell::get);
        let unread = Signal::new(0.0);
        let owner = watch(
            move || h.layout().unwrap(),
            move |layout, _| {
                if layout.offset.1 == 0.0 {
                    h.scroll_to((0.0, 40.0));
                } else if writes {
                    unread.set(layout.offset.1);
                }
            },
        );
        s.act("grow", || height.set(340.0));
        s.frame("one correction").unwrap();
        assert_eq!(s.presented().scroll.first().unwrap().offset.1, 40.0);
        assert_eq!(
            crate::app::FEEDBACK_PASSES.with(Cell::get) - before,
            2,
            "writes {writes}"
        );
        owner.dispose();
    }
}

fn overshoot(extra: f32) {
    let h = ScrollHandle::new();
    let height = Signal::new(280.0);
    let mut s = scroller(h, height);
    s.act("bottom", || h.scroll_to((0.0, 200.0)));
    s.settle().unwrap();
    assert_eq!(s.presented().scroll.first().unwrap().offset.1, 200.0);
    s.act("jump, grow and reveal", || {
        h.scroll_to((0.0, 500.0));
        height.set(280.0 + extra);
        h.reveal_child(4, Align::Start);
    });
    s.frame("latest request").unwrap();
    assert_eq!(s.presented().scroll.first().unwrap().offset.1, 0.0);
}

#[test]
fn class59_poc_reveal_after_overshoot() {
    overshoot(200.0);
}

fn fourth_binding(step: f32, reset: bool) {
    let a = ScrollHandle::new();
    let b = ScrollHandle::new();
    let mut s = hundred(move || {
        div()
            .display(crate::Display::Flex)
            .child(
                div()
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(crate::Overflow::Scroll)
                    .track_scroll(&a)
                    .child(div().height(300.0)),
            )
            .child(
                div()
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(crate::Overflow::Scroll)
                    .track_scroll(&b)
                    .child(div().height(move || 300.0 + a.offset().1)),
            )
            .into_element()
    });
    let owner = watch(
        move || a.offset().1,
        move |y, _| {
            if *y > 0.0 && *y < step * 4.0 {
                a.scroll_to((0.0, y + step));
            } else if reset && *y == step * 4.0 {
                a.reset();
            }
        },
    );
    s.act("start", || a.scroll_to((0.0, step)));
    s.frame("fourth placement").unwrap();
    assert_eq!(s.presented().scroll.first().unwrap().offset.1, step * 4.0);
    assert_eq!(a.offset().1, step * 3.0, "last published offset");
    let max = s.last().walk().rev().find_map(|n| n.scroll(OUTSIDE)).unwrap().max.1;
    assert_eq!(max, 200.0 + step * 3.0);
    assert_eq!(b.layout().unwrap().max.1, 200.0 + step * 2.0);
    let generation = a.generation();
    s.frame("immediate feedback").unwrap();
    assert_eq!(a.generation(), generation);
    assert_eq!(s.presented().scroll.first().unwrap().offset.1, step * 4.0);
    assert_eq!(a.offset().1, step * 4.0);
    assert_eq!(b.layout().unwrap().max.1, 200.0 + step * 4.0);
    owner.dispose();
}

#[test]
fn class2_poc_fourth_binding() {
    fourth_binding(20.0, false);
}

#[test]
fn class2_poc_fourth_reset() {
    fourth_binding(20.0, true);
}

fn reset_pending(distance: f32) {
    let h = ScrollHandle::new();
    let mut s = scroller(h, Signal::new(280.0));
    let mut generation = 0;
    s.act("reset the geometry of a pending jump", || {
        h.scroll_to((0.0, distance));
        generation = h.generation();
        h.reset();
    });
    assert_eq!(h.generation(), generation);
    s.frame("preserved request").unwrap();
    assert_eq!(s.presented().scroll.first().unwrap().offset.1, distance);
    assert_eq!(h.generation(), generation);
}

#[test]
fn class59_reset_keeps_the_pending_offset_and_generation() {
    reset_pending(80.0);
}

#[test]
fn class2_poc_list_fourth() {
    let l = ListState::new(20.0);
    let tall = Signal::new(false);
    let mut s = hundred(move || {
        virtual_each(
            &l,
            || 100,
            |i| i,
            move |_| {
                div()
                    .named("data-row")
                    .height(move || if tall.get() { 40.0 } else { 20.0 })
            },
        )
        .height(100.0)
        .into_element()
    });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let samples = seen.clone();
    let owner = watch(
        move || (l.view().top, l.row_height(0), l.anchor(), l.rows().first().copied()),
        move |sample, _| {
            samples.borrow_mut().push(*sample);
            match sample.0 {
                20.0 => l.scroll_to_row(2),
                40.0 => l.scroll_to_row(3),
                60.0 => tall.set(true),
                _ => {}
            }
        },
    );
    s.act("start", || l.scroll_to_row(1));
    s.frame("fourth").unwrap();
    let row = s
        .last()
        .walk()
        .find(|n| n.name == Some("data-row"))
        .unwrap()
        .bounds(OUTSIDE);
    assert_eq!(row.height, 40.0);
    let boxes = s
        .last()
        .walk()
        .filter(|n| n.name == Some("data-row"))
        .map(|n| crate::testing::window_bounds(s.last(), n));
    let first_y =
        crate::testing::window_bounds(s.last(), s.last().walk().find(|n| n.name == Some("data-row")).unwrap()).y;
    // The rows grew in the fourth round; the list placed the row asked for
    // in the next, though what it published waits for the next frame.
    assert_eq!(first_y, -120.0);
    let (index, visible) = boxes.enumerate().find(|(_, b)| b.y <= 0.0 && b.bottom() > 0.0).unwrap();
    let key = u64::try_from(index).unwrap();
    let anchor = Anchor {
        row: key,
        key: Some(key),
        offset: -visible.y,
    };
    assert_eq!(l.rows().first().unwrap().height, 20.0);
    assert_eq!(
        l.peek(|s| s.position.anchor()),
        Some(anchor),
        "the live anchor is current"
    );
    seen.borrow_mut().clear();
    s.frame("publish placed rows").unwrap();
    let (top, height, published, first) = seen.borrow().first().copied().unwrap();
    assert_eq!((top, height, published), (f64::from(-first_y), row.height, anchor));
    assert_eq!((first.unwrap().height, first.unwrap().top), (row.height, first_y));
    owner.dispose();
}

/// The fourth round places the row by its old height and holds the thumb it
/// makes for the next frame; the fifth is back where the thumb was. What the
/// fifth found wins.
#[test]
fn class2_a_thumb_held_in_one_round_gives_way_to_the_next_round() {
    let l = ListState::new(20.0);
    let grown = Signal::new(false);
    let mut s = hundred(move || {
        virtual_each(
            &l,
            || 2,
            |i| i,
            move |i| {
                div().height(move || match (i.index(), grown.get()) {
                    (0, false) => 140.0,
                    (0, true) => 180.0,
                    (_, false) => 160.0,
                    (_, true) => 120.0,
                })
            },
        )
        .height(100.0)
        .into_element()
    });
    let to = move |offset| {
        l.scroll_to(Anchor {
            row: 0,
            key: None,
            offset,
        });
    };
    s.act("where it ends up", || to(80.0));
    s.settle().unwrap();
    let thumb = l.peek(|s| s.thumb.get_untracked()).unwrap();
    s.act("away", || to(0.0));
    s.settle().unwrap();
    let owner = watch(
        move || l.view().top,
        move |top, _| match *top {
            10.0 => to(20.0),
            20.0 => to(80.0),
            80.0 if !grown.get_untracked() => {
                l.scroll_to_row_bottom(0, 0.0);
                grown.set(true);
            }
            _ => {}
        },
    );
    s.act("start", || to(10.0));
    s.frame("five rounds").unwrap();
    s.settle().unwrap();
    assert_eq!(l.view().top, 80.0);
    assert_eq!(l.peek(|s| s.thumb.get_untracked()).unwrap(), thumb);
    owner.dispose();
}

#[test]
fn class60_getters_keep_the_published_position_until_feedback() {
    let h = ScrollHandle::new();
    let mut s = scroller(h, Signal::new(280.0));
    s.act("jump", || h.scroll_to((0.0, 60.0)));
    assert_eq!(h.offset().1, 0.0);
    s.frame("jump applied").unwrap();
    assert_eq!(h.offset().1, 60.0);
    let l = ListState::new(20.0);
    let mut list = simple(l);
    list.act("two live commands", || {
        l.scroll_to_row(6);
        l.scroll_into_view(2);
    });
    assert_eq!((l.view_top(), l.anchor().row), (0.0, 0));
    list.frame("second command supersedes first").unwrap();
    assert_eq!((l.view_top(), l.anchor().row), (40.0, 2));
}

#[test]
fn class2_unread_list_telemetry_does_not_cost_a_pass() {
    for writes in [false, true] {
        let l = ListState::new(20.0);
        let mut s = hundred(move || {
            virtual_each(&l, || 1_000, |i| i, |_| div().height(20.0))
                .height(100.0)
                .into_element()
        });
        let before = crate::app::FEEDBACK_PASSES.with(Cell::get);
        let sink = Signal::new(0.0);
        let owner = Effect::new(move || {
            let top = l.view().top;
            if writes {
                sink.set(top);
            }
        });
        for turn in 1..=4 {
            s.act("wheel", || wheel(l, 40.0));
            s.frame("reader").unwrap();
            assert_eq!(l.view().top, f64::from(turn) * 40.0);
        }
        assert_eq!(
            crate::app::FEEDBACK_PASSES.with(Cell::get) - before,
            8,
            "writes {writes}"
        );
        owner.dispose();
    }
}

#[test]
fn class60_seeded_commands_and_feedback() {
    crate::testing::run_seeded(4, &[1101, 1113, 1114], |seed| {
        let mut rng = crate::testing::Rng::new(seed);
        for edit in 0..4 {
            let step = 8.0 + f32::from(u16::try_from(rng.below(24)).unwrap());
            match seed.wrapping_add(edit) % 4 {
                0 => {
                    command_then_wheel(0, step, step);
                    append_then_reveal();
                }
                1 => fourth_binding(step, false),
                2 => reset_pending(step * 4.0),
                _ => overshoot(step * 6.0),
            }
        }
    });
}
