//! Input is routed in the frame that was on screen when it came (the
//! presented frame it is stamped with), not in a commit made since:
//! `/tmp/m10/hit-routing-interface.md`'s shared fixture. The compositor
//! owns a wheel gesture: its first event picks, in the presented frame, a
//! scroll container that can move that way (passing one at its end to the
//! one around it) and latches it; the rest of the gesture follows the
//! latch, whatever is under the pointer by then; a program's jump refuses
//! the rest of a phased gesture begun before it, never a notched wheel's.
//!
//! The scroll agent's gesture cases. A live run and its replay (the same
//! inputs, each with the presented frame it was stamped with) agree.

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::time::Duration;

use gui::app::Scenario;
use gui::clock;
use gui::compositor::{Seen, WheelInput, WheelPhase, Wheeled};
use gui::prelude::*;
use gui::window::Input;
use gui::{ScrollHandle, Signal, div};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

#[test]
fn scaled_anchor_opens_at_the_visible_trigger_edge() {
    let open = Signal::new(false);
    let scale = Signal::new(0.5);
    let top = Signal::new(30.0);
    let mut s = Scenario::measuring(
        move || {
            div()
                .size(240.0)
                .padding_left(40.0)
                .padding_top(move || top.get())
                .child(
                    div()
                        .size(100.0)
                        .origin(Origin::At([Calc::px(0.0); 2]))
                        .scale(move || scale.get())
                        .on_click(move |_| {
                            open.set(true);
                            scale.set(0.25);
                        })
                        .child(gui::deferred_at(
                            gui::Positioning::Anchored {
                                side: gui::Side::Bottom,
                                align: gui::SideAlign::Start,
                                offset: 0.0,
                                match_width: false,
                                fit_height: false,
                            },
                            div().size(30.0).named("scaled popup").invisible(move || !open.get()),
                        )),
                )
        },
        240,
        240,
        1.0,
    )
    .expect("scenario");
    s.frame("trigger").expect("present");
    s.click(70.0, 50.0);
    s.frame("open and change the committed scale").expect("open");
    let popup = |s: &Scenario| {
        s.last()
            .walk()
            .find(|n| n.name == Some("scaled popup"))
            .expect("popup")
            .bounds(gui::inspect::OUTSIDE)
    };
    let opened = popup(&s);
    s.frame("unchanged open popup").expect("settled");
    let settled = popup(&s);
    s.act("move the open trigger", || top.set(85.0));
    s.frame("first frame with the moved trigger").expect("moved");
    let moved = popup(&s);
    assert_eq!(
        [(opened.x, opened.y), (settled.x, settled.y), (moved.x, moved.y)],
        [(40.0, 55.0), (40.0, 55.0), (40.0, 110.0)]
    );
}

// A full-size page clipped by its thumbnail's small viewport. Lay out the
// button entirely outside the viewport, then scale it into view.
#[test]
fn scaled_hit_preview_routes_click_hover_and_wheel() {
    let interaction = gui::Interaction::new();
    let clicked = Signal::new(None);
    let moved = Signal::new(None);
    let scroll = ScrollHandle::new();
    let scale = Signal::new(0.5);
    let viewport = Signal::new(100.0);
    let mut s = Scenario::measuring(
        move || {
            let button = div()
                .position(Position::Absolute)
                .left(120.0)
                .top(20.0)
                .size(60.0)
                .background(gui::color::Color::BLACK)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&scroll)
                .child(div().height(240.0))
                .aria_label("scaled scroll button")
                .role(accesskit::Role::Button)
                .interaction(interaction)
                .cursor(Cursor::Pointer)
                .on_pointer_move(move |e| moved.set(Some((e.x - e.bounds.x, e.y - e.bounds.y))))
                .on_click(move |e| clicked.set(Some((e.x - e.bounds.x, e.y - e.bounds.y))));
            let page = div()
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(200.0)
                .height(120.0)
                .origin(Origin::At([Calc::px(0.0); 2]))
                .scale(move || scale.get())
                .child(button);
            div().size(240.0).child(
                div()
                    .width(move || viewport.get())
                    .height(60.0)
                    .overflow(Overflow::Hidden)
                    .child(page),
            )
        },
        240,
        240,
        1.0,
    )
    .expect("scenario");
    s.frame("half scale").expect("present");
    s.hover(70.0, 20.0);
    assert_eq!(s.cursor(), Cursor::Pointer);
    assert!(s.read(|| interaction.hovered()));
    assert_eq!(moved.get_untracked(), Some((20.0, 20.0)));
    s.click(70.0, 20.0);
    assert_eq!(clicked.get_untracked(), Some((20.0, 20.0)));
    assert!(s.wheel(16.0));
    s.frame("wheel taken in").expect("present");
    assert!(scroll.offset().1 > 0.0);

    let mut text = gui::text::TextSystem::new();
    let update = gui::access::tree(s.last(), None, 1.0, "preview", &mut text);
    let id = update
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("scaled scroll button"))
        .expect("button")
        .0;
    let tree = accesskit_consumer::Tree::new(update, true);
    let bounds = tree
        .state()
        .node_by_tree_local_id(id, accesskit::TreeId::ROOT)
        .and_then(|n| n.bounding_box())
        .expect("accessible bounds");
    assert_eq!([bounds.x0, bounds.y0, bounds.x1, bounds.y1], [60.0, 10.0, 90.0, 40.0]);

    // Widen the clip to expose the old layout box. The paint stays put.
    s.act("widen preview clip", || {
        clicked.set(None);
        viewport.set(160.0);
    });
    s.frame("wider clip").expect("present");
    s.click(140.0, 40.0);
    assert_eq!(s.cursor(), Cursor::Default);
    assert!(!s.read(|| interaction.hovered()));
    assert_eq!(clicked.get_untracked(), None);
    assert!(!s.wheel(16.0));

    s.act("collapse scale", || scale.set(0.0));
    s.frame("zero scale").expect("present");
    s.click(70.0, 20.0);
    s.click(0.0, 0.0);
    assert_eq!(s.cursor(), Cursor::Default);
    assert_eq!(clicked.get_untracked(), None);
    assert!(!s.wheel(16.0));
}

#[test]
fn scaled_hit_drag_ring_and_ime_follow_the_visible_field() {
    let scale = Signal::new(1.0);
    let interaction = gui::Interaction::new();
    let dragged = Signal::new(None);
    let field = gui::TextField::new("scale");
    let mut s = Scenario::measuring(
        move || {
            div().size(200.0).background(gui::color::Color::WHITE).child(
                div()
                    .position(Position::Absolute)
                    .left(20.0)
                    .top(20.0)
                    .origin(Origin::At([Calc::px(0.0); 2]))
                    .scale(move || scale.get())
                    .child(
                        gui::text_input(&field)
                            .width(100.0)
                            .height(40.0)
                            .interaction(interaction)
                            .ring(move || {
                                interaction
                                    .focus_visible()
                                    .then_some(Ring::new(4.0, gui::color::Color::BLACK))
                            }),
                    )
                    .child(div().width(100.0).height(40.0).on_drag(move |e| {
                        if e.phase == gui::DragPhase::End {
                            dragged.set(Some((e.x - e.bounds.x, e.y - e.bounds.y)));
                        }
                    })),
            )
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.frame("full scale").expect("present");
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.frame("keyboard focus").expect("present");
    assert!(s.read(|| interaction.focus_visible()));
    let full = s.ime_target().expect("full size caret area").area;
    assert!(full.width > 0.0 && full.height > 0.0);

    s.act("halve scale", || scale.set(0.5));
    s.frame("transformed focus").expect("present");
    let half = s.ime_target().expect("transformed caret area").area;
    let expected = [
        20.0 + (full.x - 20.0) * 0.5,
        20.0 + (full.y - 20.0) * 0.5,
        full.width * 0.5,
        full.height * 0.5,
    ];
    for (actual, expected) in [half.x, half.y, half.width, half.height].into_iter().zip(expected) {
        assert!(
            (actual - expected).abs() < 0.01,
            "caret area {half:?} at half scale of {full:?}"
        );
    }
    let pixels = s.shot(false).expect("read the focused frame");
    assert_eq!(pixels.pixel(71, 30).map(|p| p[0]), Some(0), "painted right ring edge");
    assert_eq!(pixels.pixel(121, 30).map(|p| p[0]), Some(255), "former right ring edge");

    s.drag((30.0, 45.0), (48.0, 52.0));
    assert_eq!(dragged.get_untracked(), Some((56.0, 24.0)));
}

#[test]
fn scaled_pass_through_handler_gets_its_own_coordinates() {
    let pressed = Signal::new(None);
    let root = |scale: f32| {
        div()
            .size(200.0)
            .child(
                div()
                    .size(100.0)
                    .origin(Origin::At([Calc::px(0.0); 2]))
                    .scale(scale)
                    .pass_through()
                    .on_mouse_down(move |e| pressed.set(Some((e.x - e.bounds.x, e.y - e.bounds.y))))
                    .child(div().width(50.0).height(100.0).cursor(Cursor::Pointer)),
            )
            .into_element()
    };
    let mut input = gui::interact::InputState::default();
    let mut text = gui::text::TextSystem::new();
    let frame = gui::layout::layout(
        &root(0.5),
        200.0,
        200.0,
        input.state(),
        &mut gui::motion::Motion::default(),
        &mut text,
    );
    let mut painter = gui::paint::Painter::default();
    painter.record(
        &frame,
        &mut text,
        (200, 200),
        1.0,
        gui::color::Color::WHITE,
        false,
        &mut gui::compositor::Commit::default(),
    );
    let shown = std::sync::Arc::new(gui::compositor::Presented::of(painter.scene(), 1));
    input.show(Some(shown.clone()));
    let current = gui::layout::layout(
        &root(0.25),
        200.0,
        200.0,
        input.state(),
        &mut gui::motion::Motion::default(),
        &mut text,
    );
    let mut miss = gui::interact::InputState::default();
    miss.show(Some(shown));
    miss.mouse_down(&current, &mut text, 35.0, 30.0);
    assert_eq!(pressed.get_untracked(), None, "the transparent box cannot take a press");
    input.mouse_down(&current, &mut text, 20.0, 30.0);
    assert_eq!(pressed.get_untracked(), Some((40.0, 60.0)));
}

#[test]
fn scaled_pass_through_field_keeps_its_presented_ime_caret() {
    let field = gui::TextField::new("scale");
    let pose = Signal::new(1.0);
    let mut s = Scenario::measuring(
        move || {
            div().size(200.0).padding(20.0).child(
                gui::text_input(&field)
                    .width(100.0)
                    .height(40.0)
                    .origin(Origin::At([Calc::px(0.0); 2]))
                    .scale(move || pose.get())
                    .pass_through(),
            )
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.frame("field").expect("present");
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.frame("keyboard focus").expect("present");
    s.press(gui::NamedKey::Home, gui::Modifiers::default());
    s.frame("caret at the start").expect("present");
    let start = s.ime_target().expect("focused field").area;
    s.press(gui::NamedKey::End, gui::Modifiers::default());
    s.frame("caret at the end").expect("present");
    let full = s.ime_target().expect("focused field").area;
    assert!(full.right() > start.right(), "the IME area follows the moved caret");
    assert!(
        full.height > 0.0 && full.height < 40.0,
        "the caret occupies a line, {full:?}"
    );

    s.act("halve scale", || pose.set(0.5));
    s.frame("scaled field").expect("present");
    let half = s.ime_target().expect("focused scaled field").area;
    let expected = [
        20.0 + (full.x - 20.0) * 0.5,
        20.0 + (full.y - 20.0) * 0.5,
        full.width * 0.5,
        full.height * 0.5,
    ];
    for (actual, expected) in [half.x, half.y, half.width, half.height].into_iter().zip(expected) {
        assert!((actual - expected).abs() < 0.01, "scaled caret {half:?} from {full:?}");
    }
}

type RowPress = Signal<Option<(u64, f32, f32)>>;

fn rows_scenario(rows: Signal<Vec<u64>>, scale: Signal<f32>, got: RowPress) -> Scenario {
    let mut s = Scenario::measuring(
        move || {
            div().size(200.0).child(gui::component::each(
                move || rows.get(),
                |row| *row,
                move |row| {
                    let key = row.key();
                    div()
                        .size(100.0)
                        .origin(Origin::At([Calc::px(0.0); 2]))
                        .scale(move || scale.get())
                        .pass_through()
                        .on_mouse_down(move |e| got.set(Some((key, e.x - e.bounds.x, e.y - e.bounds.y))))
                        .child(div().width(50.0).height(100.0).cursor(Cursor::Pointer))
                },
            ))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.frame("rows").expect("present");
    s
}

#[test]
fn unmounted_transparent_row_receives_nothing() {
    let rows = Signal::new(vec![1, 2]);
    let got = Signal::new(None);
    let mut s = rows_scenario(rows, Signal::new(0.5), got);
    let press = s.queue(Input::MouseDown { x: 10.0, y: 20.0 });
    s.act("drop row 1", || rows.set(vec![2]));
    s.frame("dropped").expect("present");
    s.handle(press);
    assert_eq!(got.get_untracked(), None);
    s.click(10.0, 20.0);
    assert_eq!(got.get_untracked(), Some((2, 20.0, 40.0)));
}

#[test]
fn remounted_transparent_row_rejects_the_old_press() {
    let rows = Signal::new(vec![1, 2]);
    let got = Signal::new(None);
    let mut s = rows_scenario(rows, Signal::new(0.5), got);
    let press = s.queue(Input::MouseDown { x: 10.0, y: 20.0 });
    s.act("drop row 1", || rows.set(vec![2]));
    s.frame("dropped").expect("present");
    s.act("remount row 1", || rows.set(vec![1, 2]));
    s.frame("remounted").expect("present");
    s.handle(press);
    assert_eq!(got.get_untracked(), None);
    s.click(10.0, 20.0);
    assert_eq!(got.get_untracked(), Some((1, 20.0, 40.0)));
}

#[test]
fn keyed_swap_routes_to_the_shown_transparent_row_in_its_space() {
    let rows = Signal::new(vec![1, 2]);
    let scale = Signal::new(0.5);
    let got = Signal::new(None);
    let mut s = rows_scenario(rows, scale, got);
    let press = s.queue(Input::MouseDown { x: 10.0, y: 20.0 });
    s.act("swap rows", || rows.set(vec![2, 1]));
    s.frame("swapped").expect("present");
    s.handle(press);
    assert_eq!(got.get_untracked(), Some((1, 20.0, 40.0)));
    let press = s.queue(Input::MouseDown { x: 10.0, y: 20.0 });
    s.act("shrink after the swap", || scale.set(0.25));
    s.frame("shrunk").expect("present");
    s.handle(press);
    assert_eq!(got.get_untracked(), Some((2, 20.0, 40.0)));
}

#[test]
fn recipient_width_edit_keeps_paint_allocation_count() {
    use gui::{color::Color, compositor::Commit, interact::InputState, layout::LayoutTree};
    use gui::{motion::Motion, paint::Painter, text::TextSystem};

    fn samples(receiver: bool, matrix_only: bool) -> Vec<u64> {
        let width = Signal::new(100.0);
        let scale = Signal::new(0.5);
        let parent = div()
            .height(100.0)
            .origin(Origin::At([Calc::px(0.0); 2]))
            .pass_through()
            .width(move || width.get())
            .scale(move || scale.get());
        let parent = if receiver { parent.on_mouse_down(|_| {}) } else { parent };
        let page = div()
            .size(200.0)
            .pass_through()
            .child(parent.child(div().width(50.0).height(100.0).cursor(Cursor::Pointer)))
            .into_element();
        let state = InputState::default();
        let mut tree = LayoutTree::new();
        let mut painter = Painter::default();
        let mut text = TextSystem::new();
        let mut motion = Motion::default();
        let mut commit = Commit::default();
        let mut counts = Vec::new();
        for step in 0..10 {
            let alternate = step < 8 && step % 2 == 1;
            if matrix_only {
                scale.set(if alternate { 0.25 } else { 0.5 });
            } else {
                width.set(if alternate { 120.0 } else { 100.0 });
            }
            let frame = tree.layout(&page, 200.0, 200.0, state.state(), &mut motion, &mut text);
            let (_, heap) = gui::heap::measure(|| {
                painter.record(frame, &mut text, (200, 200), 1.0, Color::WHITE, false, &mut commit);
            });
            if step >= 4 {
                counts.push(heap.expect("counting allocator").allocations);
            }
        }
        counts
    }

    let passive = samples(false, true);
    let recipient = samples(true, true);
    assert_eq!(recipient, passive, "matrix-only allocation count");
    assert_eq!(recipient, [0; 6], "matrix edits and the steady frame");
    let passive = samples(false, false);
    let recipient = samples(true, false);
    assert_eq!(recipient, passive, "recipient-only width allocation count");
    assert_eq!(recipient, [0; 6], "width edits and the steady frame");
}

/// The three scroll containers: the page around, and two lists 100 px
/// square side by side at its top, each scrolling down 300 px.
#[derive(Clone, Copy)]
struct Lists {
    page: ScrollHandle,
    left: ScrollHandle,
    right: ScrollHandle,
}

/// The page (400×100, its content 300 tall), the two lists in it; when
/// `swapped`, the right list shows on the left and the left one on the
/// right (a commit that changes what is under the pointer).
fn scene(l: Lists, swapped: Signal<bool>) -> Scenario {
    Scenario::measuring(
        move || {
            let list = |h: &ScrollHandle, left: bool| {
                div()
                    .position(Position::Absolute)
                    .left(move || if swapped.get() == left { 200.0 } else { 0.0 })
                    .top(0.0)
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(h)
                    .child(div().height(400.0))
            };
            div()
                .width(400.0)
                .height(100.0)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&l.page)
                .child(
                    div()
                        .position(Position::Relative)
                        .width(400.0)
                        .height(300.0)
                        .child(list(&l.left, true))
                        .child(list(&l.right, false)),
                )
                .into_element()
        },
        400,
        100,
        1.0,
    )
    .expect("a scenario")
}

/// A wheel input as the platform thread stamps it: at `at` seconds on the
/// clock, under the presented frame `seen`.
fn input(at: f32, dy: f32, precise: bool, phase: WheelPhase, seen: u64) -> WheelInput {
    WheelInput {
        point: (50.0, 50.0),
        delta: (0.0, dy),
        time: clock::nanos_of(at),
        precise,
        phase,
        seen: Seen::Frame(seen),
    }
}

/// Where the three containers are once the UI took in what the
/// compositor did: (page, left, right).
fn offsets(s: &mut Scenario, l: Lists) -> (f32, f32, f32) {
    s.frame("taken in").expect("a frame");
    (l.page.offset().1, l.left.offset().1, l.right.offset().1)
}

fn lists() -> Lists {
    Lists {
        page: ScrollHandle::new(),
        left: ScrollHandle::new(),
        right: ScrollHandle::new(),
    }
}

/// What a run gives: each wheel as stamped, what it became, and the
/// offsets at the end.
type Run = (Vec<WheelInput>, Vec<Wheeled>, (f32, f32, f32));

/// Frame A is presented (the left list under the pointer); a commit B
/// swaps the lists and is presented before the render thread takes in
/// wheels stamped under A. `feed` gives each wheel its stamp: the first
/// run's (`None`: A's frame for those before B, B's after), or a replay's.
fn run(phased: bool, replayed: Option<&[WheelInput]>) -> Run {
    let l = lists();
    let swapped = Signal::new(false);
    let mut s = scene(l, swapped);
    s.frame("A").expect("a frame");
    let t0 = clock::current_seconds();
    let a = s.compositor().presented().frame;
    s.act("B swaps the lists", || swapped.set(true));
    s.frame("B").expect("a frame");
    let b = s.compositor().presented().frame;
    assert!(b > a, "B is presented after A");
    // The first two under A, the rest under B: one gesture.
    let (first, rest) = if phased {
        (WheelPhase::Began, WheelPhase::Changed)
    } else {
        (WheelPhase::None, WheelPhase::None)
    };
    let script = [
        input(t0 + 0.001, 30.0, phased, first, a),
        input(t0 + 0.017, 30.0, phased, rest, a),
        input(t0 + 0.033, 30.0, phased, rest, b),
        input(t0 + 0.049, 30.0, phased, rest, b),
    ];
    let inputs = replayed.map_or_else(|| script.to_vec(), <[WheelInput]>::to_vec);
    let mut became = Vec::new();
    for w in &inputs {
        clock::advance_to(Duration::from_nanos(w.time));
        let c = s.compositor();
        became.push(c.wheel_input(*w));
        c.tick(clock::current_seconds());
    }
    (inputs, became, offsets(&mut s, l))
}

/// A notched wheel stamped under A, taken in after B is presented, goes
/// to A's list under the pointer; its later turns, under B (the other list
/// under the pointer now), follow the latch. A replay of the same inputs
/// gives the same.
#[test]
fn a_notched_wheel_stamped_under_a_goes_to_as_list_and_its_turns_follow_it() {
    let (inputs, became, (page, left, right)) = run(false, None);
    assert!(
        became.iter().all(|w| *w == Wheeled::Scrolled),
        "each turn scrolls: {became:?}"
    );
    assert_eq!((page, right), (0.0, 0.0), "nothing else moved");
    assert_eq!(left, 120.0, "all four turns on A's list");
    let replay = run(false, Some(&inputs));
    assert_eq!(replay.1, became, "the replay routes as the run did");
    assert_eq!(replay.2, (page, left, right), "and ends where it did");
}

/// The same for a trackpad's gesture: its first event, stamped under A,
/// latches A's list; its moves under B follow it.
#[test]
fn a_trackpads_gesture_begun_under_a_stays_on_as_list() {
    let (inputs, _, (page, left, right)) = run(true, None);
    assert_eq!((page, right), (0.0, 0.0), "nothing else moved");
    assert!(left > 0.0, "A's list took the gesture");
    let replay = run(true, Some(&inputs));
    assert_eq!(replay.2, (page, left, right), "the replay ends where the run did");
}

/// The first wheel of a gesture over a list at its end goes to a container
/// around it that can move that way (the page); its later turns follow
/// the page, even once the list could move.
#[test]
fn a_gestures_first_wheel_picks_an_ancestor_that_can_move() {
    let l = lists();
    let swapped = Signal::new(false);
    let mut s = scene(l, swapped);
    s.act("the left list to its end", || l.left.scroll_to((0.0, 300.0)));
    s.frame("A").expect("a frame");
    let t0 = clock::current_seconds();
    let seen = s.compositor().presented().frame;
    for k in 0..3_u8 {
        let at = t0 + 0.001 + 0.016 * f32::from(k);
        clock::advance_to(Duration::from_secs_f32(at));
        let w = s
            .compositor()
            .wheel_input(input(at, 30.0, false, WheelPhase::None, seen));
        assert_eq!(w, Wheeled::Scrolled, "turn {k}");
    }
    let (page, left, _) = offsets(&mut s, l);
    assert_eq!(page, 90.0, "the page took the gesture");
    assert_eq!(left, 300.0, "the list at its end did not");
}

/// A trackpad's gesture on A's list, its fingers resting, when the program
/// jumps the list: the rest of the gesture, and the platform's momentum
/// after the lift, are the reader's input after the jump, so they move on
/// from it, on A's list alone; a notched wheel's turn after scrolls on
/// from there (ADR-0032: a jump is an assignment; only the compositor's
/// own fling stops at one).
#[test]
fn a_jump_lets_the_rest_of_the_gesture_and_a_new_notch_go_on_from_it() {
    let l = lists();
    let swapped = Signal::new(false);
    let mut s = scene(l, swapped);
    s.frame("A").expect("a frame");
    let t0 = clock::current_seconds();
    let step = |s: &mut Scenario, at: f32, dy: f32, precise: bool, phase: WheelPhase| {
        clock::advance_to(Duration::from_secs_f32(t0 + at));
        let seen = s.compositor().presented().frame;
        let c = s.compositor();
        let w = c.wheel_input(input(t0 + at, dy, precise, phase, seen));
        c.tick(t0 + at);
        w
    };
    step(&mut s, 0.0, 20.0, true, WheelPhase::Began);
    step(&mut s, 0.016, 20.0, true, WheelPhase::Changed);
    s.frame("moved").expect("a frame");
    // The fingers rest; the program jumps the list.
    clock::advance_to(Duration::from_secs_f32(t0 + 0.3));
    s.act("jump", || l.left.scroll_to((0.0, 100.0)));
    s.frame("jumped").expect("a frame");
    let (page, _, right) = offsets(&mut s, l);
    assert_eq!(
        step(&mut s, 0.35, 20.0, true, WheelPhase::Changed),
        Wheeled::Scrolled,
        "the fingers' move"
    );
    step(&mut s, 0.36, 0.0, true, WheelPhase::Ended);
    for (k, phase) in [
        WheelPhase::MomentumBegan,
        WheelPhase::Momentum,
        WheelPhase::MomentumEnded,
    ]
    .into_iter()
    .enumerate()
    {
        let at = 0.37 + 0.016 * f32::from(u8::try_from(k).unwrap_or(0));
        step(&mut s, at, 20.0, true, phase);
    }
    let after = offsets(&mut s, l);
    assert!(after.1 > 100.0, "on from where the program put it: {after:?}");
    assert_eq!((after.0, after.2), (page, right), "A's list alone");
    assert_eq!(
        step(&mut s, 0.5, 40.0, false, WheelPhase::None),
        Wheeled::Scrolled,
        "a new notch"
    );
    assert_eq!(offsets(&mut s, l).1, after.1 + 40.0, "on from there");
}

/// The shared fixture's layered scene: a scroll container (100×60) in a
/// group that filters (a layer) scaled three times about its corner at
/// (9.825, 19.825), so its clips' edges fall between pixels and the
/// composite resamples them; in it two rounded cards (`radius`, 60
/// square) that clip, and in both a black field (80×60) that scrolls and
/// counts its clicks. The page is white. Without `filtered` the group
/// is drawn straight to the canvas, no layer between.
fn layered(
    outer: ScrollHandle,
    inner: ScrollHandle,
    radius: Signal<f32>,
    filtered: Signal<bool>,
    clicks: Signal<u32>,
) -> Scenario {
    Scenario::measuring(
        move || {
            let filters = move || {
                if filtered.get() {
                    gui::style::Filters::repeat(1, Filter::Brightness(1.0))
                } else {
                    gui::style::Filters::default()
                }
            };
            let card = |c: gui::element::Div| {
                div()
                    .width(60.0)
                    .height(60.0)
                    .radius(move || Corners::all(radius.get()))
                    .overflow(Overflow::Hidden)
                    .child(c)
            };
            let field = div()
                .margin_left(-10.0)
                .width(80.0)
                .height(60.0)
                .background(gui::color::Color::BLACK)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&inner)
                .on_click(move |_| clicks.set(clicks.get_untracked().saturating_add(1)))
                .child(div().width(80.0).height(200.0));
            let around = div()
                .width(100.0)
                .height(60.0)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&outer)
                .child(div().width(100.0).height(200.0).child(card(card(field))));
            let layer = div()
                .scale(3.0)
                .origin(Origin::At([Calc::fraction(0.0), Calc::fraction(0.0)]))
                .filters(filters)
                .child(around);
            div()
                .width(400.0)
                .height(200.0)
                .background(gui::color::Color::WHITE)
                .padding_left(9.825)
                .padding_top(19.825)
                .child(layer)
                .into_element()
        },
        400,
        200,
        1.0,
    )
    .expect("a scenario")
}

/// What a read-back pixel shows of the black field over white.
fn shown(shot: &gui::image::Pixels, x: u32, y: u32) -> f32 {
    shot.pixel(x, y).map_or(0.0, |p| 1.0 - f32::from(p[0]) / 255.0)
}

/// The pixel on row 60 of the frame presented that shows a little over
/// half of the field (read back): its column, row and centre.
fn part_shown(s: &mut Scenario) -> (u32, u32, (f32, f32)) {
    let shot = s.shot(false).expect("read back");
    let y = 60_u32;
    let x = (0..40_u32)
        .find(|&x| (0.5..0.7).contains(&shown(&shot, x, y)))
        .expect("a pixel part shown");
    let centre = |v: u32| f32::from(u16::try_from(v).expect("small")) + 0.5;
    (x, y, (centre(x), centre(y)))
}

/// A notched wheel at `at`, stamped under the frame `seen`, one
/// millisecond on: what the compositor made of it.
fn wheel_under(s: &mut Scenario, at: (f32, f32), seen: u64) -> Wheeled {
    let t = clock::current_seconds() + 0.001;
    clock::advance_to(Duration::from_secs_f32(t));
    s.compositor().wheel_input(WheelInput {
        point: at,
        delta: (0.0, 10.0),
        time: clock::nanos_of(t),
        precise: false,
        phase: WheelPhase::None,
        seen: Seen::Frame(seen),
    })
}

/// Frame A is drawn through a layer that resamples; commit B draws the
/// same boxes straight to the canvas, and is presented. A wheel stamped
/// under A, on a pixel A showed a little over half of the field and B
/// shows less of, routes by A's layers with A's tables: the frame's
/// hit-test data is all of that one frame, its layers too.
#[test]
fn a_wheel_stamped_under_an_older_frame_reads_that_frames_layers() {
    let (outer, inner) = (ScrollHandle::new(), ScrollHandle::new());
    let (radius, filtered, clicks) = (Signal::new(8.0_f32), Signal::new(true), Signal::new(0_u32));
    let mut s = layered(outer, inner, radius, filtered, clicks);
    s.frame("A").expect("a frame");
    let (x, y, at) = part_shown(&mut s);
    let a = s.presented();
    assert!(a.stages.iter().any(|l| l.resamples()), "A is drawn through a layer");
    s.act("B draws to the canvas", || filtered.set(false));
    s.frame("B").expect("a frame");
    let b = s.presented();
    assert!(b.frame > a.frame, "B is presented");
    assert!(!b.stages.iter().any(|l| l.resamples()), "B has no layer to resample");
    let shot = s.shot(false).expect("B read back");
    assert!(shown(&shot, x, y) < 0.5, "B shows less than half of the field there");
    assert_eq!(wheel_under(&mut s, at, a.frame), Wheeled::Scrolled, "the wheel scrolls");
    s.frame("scrolled").expect("a frame");
    assert!(inner.offset().1 > 0.0, "the field took the wheel, as A showed it");
    assert_eq!(outer.offset().1, 0.0, "the container around it did not");
}

/// The devtools send input as the platform does, through the frame the
/// screen shows: a click sent at a point A shows the field on lands on
/// it while commit B, which cuts that pixel away, is laid out and not
/// yet presented.
#[test]
fn the_devtools_send_input_through_the_frame_shown() {
    let (outer, inner) = (ScrollHandle::new(), ScrollHandle::new());
    let (radius, filtered, clicks) = (Signal::new(8.0_f32), Signal::new(true), Signal::new(0_u32));
    let mut session = gui::devtools::Session::new(layered(outer, inner, radius, filtered, clicks)).expect("a session");
    let (_, _, at) = part_shown(session.scenario());
    session.scenario().act("B rounds the corners more", || radius.set(20.0));
    session.run(&format!("click {},{}", at.0, at.1)).expect("clicked");
    assert_eq!(clicks.get_untracked(), 1, "the click lands on the field as A showed it");
}

/// Frame A is presented with the cards' corners 8 round; the pointer is
/// on a pixel of the corner's arc that shows a little over half of the
/// field (read back from A). Commit B rounds the corners to 20, which cuts
/// that pixel away; the UI lays it out as input comes, but it is not yet
/// presented. A click, the devtools' pick and the first wheel all land in
/// the field, as A showed it; B, once presented, shows less than half
/// there (the input did not follow B).
#[test]
fn input_before_b_is_presented_lands_as_as_pixels_show_by_click_devtools_and_wheel() {
    let (outer, inner) = (ScrollHandle::new(), ScrollHandle::new());
    let (radius, clicks) = (Signal::new(8.0_f32), Signal::new(0_u32));
    let filtered = Signal::new(true);
    let mut session = gui::devtools::Session::new(layered(outer, inner, radius, filtered, clicks)).expect("a session");
    let s = session.scenario();
    let (x, y, at) = part_shown(s);
    let seen = s.presented().frame;
    s.act("B rounds the corners more", || radius.set(20.0));
    s.send(gui::window::Input::PointerMoved { x: 399.0, y: 199.0 });
    // The click.
    s.click(at.0, at.1);
    assert_eq!(clicks.get_untracked(), 1, "the click lands on the field as A showed it");
    // The devtools' pick: the box the field's centre picks, inside it.
    let field = session.run("at 100 110").expect("the field's centre");
    let picked = session.run(&format!("at {} {}", at.0, at.1)).expect("the pick");
    assert_eq!(
        picked.lines().next(),
        field.lines().next(),
        "the devtools pick the field as A showed it"
    );
    // The first wheel, stamped under A.
    let s = session.scenario();
    assert_eq!(s.presented().frame, seen, "B is not presented yet");
    assert_eq!(wheel_under(s, at, seen), Wheeled::Scrolled, "the wheel scrolls");
    s.frame("B").expect("a frame");
    assert!(inner.offset().1 > 0.0, "the field took the wheel");
    assert_eq!(outer.offset().1, 0.0, "the container around it did not");
    let b = s.shot(false).expect("B read back");
    assert!(shown(&b, x, y) < 0.5, "B shows less than half of the field there");
}
