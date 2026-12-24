//! A view keeps its state when its data changes (ADR-0026, "Which view, and
//! what it shows"): `keyed` keeps the scroll offset, the focus and a drag
//! under way while its key is equal, `redraw` starts its view again and the
//! frame's report names what went with the old one.

#![expect(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "a test fails by panicking"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gui::app::Scenario;
use gui::component::{LostState, Row, each, keyed, on_unmounted, redraw};
use gui::events::DragPhase;
use gui::focus::focused;
use gui::prelude::*;
use gui::style::Overflow;
use gui::window::Input;
use gui::{Element, FocusHandle, ScrollHandle, Signal, div, text};

/// Which list, and its rows: what an app holds.
type Data = (u32, Vec<u32>);

/// What the last list built keeps, and how many were built and unmounted.
#[derive(Default)]
struct Log {
    scroll: Cell<Option<ScrollHandle>>,
    focus: Cell<Option<FocusHandle>>,
    phases: RefCell<Vec<DragPhase>>,
    built: Cell<u32>,
    gone: Cell<u32>,
}

impl Log {
    fn scroll(&self) -> ScrollHandle {
        self.scroll.get().unwrap()
    }
}

/// A list that scrolls, takes the focus and is dragged, its rows by `rows`.
fn list(log: &Rc<Log>, rows: impl Fn() -> Vec<u32> + 'static) -> Element {
    let (scroll, focus) = (ScrollHandle::new(), FocusHandle::new());
    log.scroll.set(Some(scroll));
    log.focus.set(Some(focus));
    log.built.set(log.built.get() + 1);
    let gone = Rc::clone(log);
    on_unmounted(move || gone.gone.set(gone.gone.get() + 1));
    let drags = Rc::clone(log);
    div()
        .width(200.0)
        .height(100.0)
        .overflow_y(Overflow::Scroll)
        .track_scroll(&scroll)
        .track_focus(focus)
        .on_drag(move |e| drags.phases.borrow_mut().push(e.phase))
        .child(each(
            rows,
            |i| *i,
            |row| div().height(20.0).flex_shrink(0.0).child(text(row.key().to_string())),
        ))
        .into_element()
}

fn scenario(root: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(root, 200, 100, 1.0).unwrap();
    s.check_cold(true);
    s.settle().unwrap();
    s
}

fn by_keyed(data: Signal<Option<Data>>, log: &Rc<Log>) -> Scenario {
    let log = Rc::clone(log);
    scenario(move || {
        let log = Rc::clone(&log);
        div()
            .child(keyed(
                move || data.get(),
                |d| d.0,
                move |row: Row<Data, u32>| list(&log, move || row.with_item(|d| d.1.clone())),
            ))
            .into_element()
    })
}

fn by_redraw(data: Signal<Data>, log: &Rc<Log>) -> Scenario {
    let log = Rc::clone(log);
    scenario(move || {
        let log = Rc::clone(&log);
        div()
            .child(redraw(
                move || data.get(),
                move |d: &Data| {
                    let rows = d.1.clone();
                    list(&log, move || rows.clone())
                },
            ))
            .into_element()
    })
}

fn rows(n: u32) -> Vec<u32> {
    (0..n).collect()
}

/// Every loss the frames of a settle reported.
fn lost(s: &mut Scenario) -> Vec<LostState> {
    s.settle().unwrap();
    s.take_reports().into_iter().flat_map(|r| r.lost_state).collect()
}

/// Scroll it, focus it and hold a drag on it.
fn engage(s: &mut Scenario, log: &Log) {
    s.act("scroll", || log.scroll().scroll_to((0.0, 60.0)));
    s.act("focus", || log.focus.get().unwrap().focus());
    s.settle().unwrap();
    s.send(Input::PointerMoved { x: 50.0, y: 50.0 });
    s.send(Input::MouseDown { x: 50.0, y: 50.0 });
    s.send(Input::PointerMoved { x: 50.0, y: 70.0 });
    s.settle().unwrap();
    s.take_reports();
    assert_eq!(s.read(|| log.scroll().offset()), (0.0, 60.0));
    assert_eq!(s.read(focused), Some(log.focus.get().unwrap().id()));
    assert_eq!(log.phases.borrow().first(), Some(&DragPhase::Start));
}

/// Class 8: an equal key is the same view, and its data shows.
#[test]
fn new_data_under_an_equal_key_keeps_scroll_focus_and_drag() {
    let data = Signal::new(Some((1, rows(20))));
    let log = Rc::new(Log::default());
    let mut s = by_keyed(data, &log);
    engage(&mut s, &log);

    s.act("a row more", || data.set(Some((1, rows(21)))));
    assert_eq!(lost(&mut s), []);
    assert!(s.last().walk().count() > 0 && s.locate("4").is_ok());
    assert_eq!((log.built.get(), log.gone.get()), (1, 0));
    assert_eq!(s.read(|| log.scroll().offset()), (0.0, 60.0));
    assert_eq!(
        s.read(|| log.scroll().layout().unwrap().children.len()),
        21,
        "the new data shows"
    );
    assert_eq!(s.read(focused), Some(log.focus.get().unwrap().id()));
    s.send(Input::PointerMoved { x: 50.0, y: 80.0 });
    assert!(!log.phases.borrow().contains(&DragPhase::Cancel));
    assert_eq!(log.phases.borrow().last(), Some(&DragPhase::Move));
}

/// Class 8: another key is another view, and nothing is lost by mistake.
#[test]
fn another_key_starts_fresh_and_none_unmounts() {
    let data = Signal::new(Some((1, rows(20))));
    let log = Rc::new(Log::default());
    let mut s = by_keyed(data, &log);
    engage(&mut s, &log);

    s.act("another list", || data.set(Some((2, rows(20)))));
    assert_eq!(lost(&mut s), [], "a choice of view drops its state on purpose");
    assert_eq!((log.built.get(), log.gone.get()), (2, 1));
    assert_eq!(s.read(|| log.scroll().offset()), (0.0, 0.0));

    s.act("none", || data.set(None));
    assert_eq!(lost(&mut s), []);
    assert_eq!((log.built.get(), log.gone.get()), (2, 2));

    // Class 9: what comes after a mount of nothing is held to the same rule.
    s.act("again", || data.set(Some((2, rows(20)))));
    s.settle().unwrap();
    s.act("scroll", || log.scroll().scroll_to((0.0, 40.0)));
    s.settle().unwrap();
    s.act("a row less", || data.set(Some((2, rows(19)))));
    s.settle().unwrap();
    assert_eq!((log.built.get(), log.gone.get()), (3, 2));
    assert_eq!(s.read(|| log.scroll().offset()), (0.0, 40.0));
}

/// A redraw throws its view away: the report names the call and each loss.
#[test]
fn a_redraw_that_loses_state_is_reported() {
    let data = Signal::new((1, rows(20)));
    let log = Rc::new(Log::default());
    let mut s = by_redraw(data, &log);
    engage(&mut s, &log);

    s.act("a row more", || data.set((1, rows(21))));
    let found = lost(&mut s);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].scrolled && found[0].focused && found[0].dragged, "{found:?}");
    assert!(found[0].site.file().ends_with("keyed_view.rs"), "{found:?}");
    assert!(found[0].to_string().contains("`keyed`"), "{}", found[0]);
}

/// Class 20: what loses nothing says nothing: a list at its top, a page
/// that leaves with the redraw in it.
#[test]
fn a_redraw_that_loses_nothing_is_silent() {
    let data = Signal::new((1, rows(20)));
    let log = Rc::new(Log::default());
    let mut s = by_redraw(data, &log);
    s.act("a row more", || data.set((1, rows(21))));
    assert_eq!(lost(&mut s), []);

    let page = Signal::new(true);
    let inner = Rc::clone(&log);
    let mut s = scenario(move || {
        let log = Rc::clone(&inner);
        div()
            .child(gui::component::show(
                move || page.get(),
                move || {
                    let log = Rc::clone(&log);
                    redraw(
                        move || data.get(),
                        move |d: &Data| {
                            let rows = d.1.clone();
                            list(&log, move || rows.clone())
                        },
                    )
                },
            ))
            .into_element()
    });
    s.act("scroll", || log.scroll().scroll_to((0.0, 60.0)));
    s.settle().unwrap();
    s.act("leave the page", || page.set(false));
    assert_eq!(lost(&mut s), []);
}

/// Class 20: state the app holds outside the view is not lost with it.
#[test]
fn state_held_outside_the_redraw_is_not_reported() {
    let n = Signal::new(0_u32);
    let handles: Rc<Cell<Option<(ScrollHandle, FocusHandle)>>> = Rc::default();
    let out = Rc::clone(&handles);
    let mut s = scenario(move || {
        let (scroll, focus) = (ScrollHandle::new(), FocusHandle::new());
        out.set(Some((scroll, focus)));
        div()
            .child(redraw(
                move || n.get(),
                move |n: &u32| {
                    div()
                        .height(100.0)
                        .overflow_y(Overflow::Scroll)
                        .track_scroll(&scroll)
                        .track_focus(focus)
                        .child(div().height(500.0).flex_shrink(0.0).child(text(n.to_string())))
                },
            ))
            .into_element()
    });
    let (scroll, focus) = handles.get().unwrap();
    s.act("engage", || {
        scroll.scroll_to((0.0, 60.0));
        focus.focus();
    });
    s.settle().unwrap();
    s.act("redraw", || n.set(1));
    assert_eq!(lost(&mut s), []);
    assert_eq!(s.read(|| scroll.offset()), (0.0, 60.0));
    assert_eq!(s.read(focused), Some(focus.id()));
}

/// The engine keeps the offset of a container without a handle: it goes with
/// the view, as a handle made in it does.
#[test]
fn a_container_scrolled_without_a_handle_is_reported() {
    let n = Signal::new(0_u32);
    let mut s = scenario(move || {
        div()
            .child(redraw(
                move || n.get(),
                |n: &u32| {
                    div()
                        .width(200.0)
                        .height(100.0)
                        .overflow_y(Overflow::Scroll)
                        .child(div().height(500.0).flex_shrink(0.0).child(text(format!("top {n}"))))
                },
            ))
            .into_element()
    });
    s.act("at its top", || n.set(1));
    assert_eq!(lost(&mut s), []);

    let offset = |s: &Scenario| {
        s.last()
            .walk()
            .find_map(|node| node.scroll(gui::inspect::OUTSIDE))
            .unwrap()
            .offset
            .1
    };
    s.send(Input::PointerMoved { x: 50.0, y: 50.0 });
    s.wheel(60.0);
    s.settle().unwrap();
    assert!(offset(&s) > 0.0, "the wheel scrolled it: {}", offset(&s));
    s.take_reports();
    s.act("redraw", || n.set(2));
    let found = lost(&mut s);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].scrolled && !found[0].focused && !found[0].dragged, "{found:?}");
    assert!(offset(&s).abs() < 0.5, "the new view is at its top");
}

/// However many labels are redrawn with it, the one list that lost its
/// place is reported.
#[test]
fn a_loss_among_many_redraws_is_reported() {
    let n = Signal::new(0_u32);
    let log = Rc::new(Log::default());
    let held = Rc::clone(&log);
    let mut s = scenario(move || {
        let log = Rc::clone(&held);
        div()
            .child(redraw(move || n.get(), move |_: &u32| list(&log, || rows(20))))
            .children((0..100).map(|_| redraw(move || n.get(), |n: &u32| text(n.to_string()))))
            .into_element()
    });
    s.act("scroll", || log.scroll().scroll_to((0.0, 60.0)));
    s.settle().unwrap();
    s.act("redraw", || n.set(1));
    let found = lost(&mut s);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].scrolled, "{found:?}");
}

/// A view that plays an exit loses its state as it starts to leave: one
/// report then, none as the exit ends.
#[test]
fn a_view_that_leaves_with_an_exit_is_reported_once() {
    let n = Signal::new(0_u32);
    let log = Rc::new(Log::default());
    let held = Rc::clone(&log);
    let mut s = scenario(move || {
        let log = Rc::clone(&held);
        div()
            .child(redraw(
                move || n.get(),
                move |_: &u32| {
                    div()
                        .duration_ms(100.0)
                        .exit_animation(Animation::exit().fade(0.0))
                        .child(list(&log, || rows(20)))
                },
            ))
            .into_element()
    });
    s.play_motion();
    engage(&mut s, &log);
    s.act("redraw", || n.set(1));
    let first = s.frame("the exit starts").unwrap().lost_state;
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].scrolled && first[0].focused && first[0].dragged, "{first:?}");
    assert_eq!(log.gone.get(), 0, "the old view plays its exit");
    s.take_reports();
    s.wait(std::time::Duration::from_millis(300));
    assert_eq!(lost(&mut s), []);
    assert_eq!(log.gone.get(), 1, "the exit ended");
}

/// A layout an input asks for, before any frame is drawn, decides what was
/// lost then: neither another window's frame nor what happens later in this
/// one changes it.
#[test]
fn a_loss_is_its_own_windows_and_of_its_own_time() {
    let data = Signal::new((1, rows(20)));
    let log = Rc::new(Log::default());
    let mut a = by_redraw(data, &log);
    let mut b = scenario(|| text("another window").into_element());
    a.act("scroll", || log.scroll().scroll_to((0.0, 60.0)));
    a.settle().unwrap();
    a.take_reports();
    b.take_reports();
    a.act("a row more", || data.set((1, rows(21))));
    a.send(Input::PointerMoved { x: 50.0, y: 50.0 });
    b.act("draw", || ());
    b.frame("b draws first").unwrap();
    assert_eq!(lost(&mut b), []);
    let found = lost(&mut a);
    assert_eq!(found.len(), 1, "{found:?}");

    // The page above keeps the offset through the redraw, then leaves.
    let (page, n) = (Signal::new(true), Signal::new(0_u32));
    let handle: Rc<Cell<Option<ScrollHandle>>> = Rc::default();
    let out = Rc::clone(&handle);
    let mut s = scenario(move || {
        let out = Rc::clone(&out);
        div()
            .child(gui::component::show(
                move || page.get(),
                move || {
                    let scroll = ScrollHandle::new();
                    out.set(Some(scroll));
                    redraw(
                        move || n.get(),
                        move |n: &u32| {
                            div()
                                .height(100.0)
                                .overflow_y(Overflow::Scroll)
                                .track_scroll(&scroll)
                                .child(div().height(500.0).flex_shrink(0.0).child(text(n.to_string())))
                        },
                    )
                },
            ))
            .into_element()
    });
    s.act("scroll", || handle.get().unwrap().scroll_to((0.0, 60.0)));
    s.settle().unwrap();
    s.act("redraw", || n.set(1));
    s.send(Input::PointerMoved { x: 50.0, y: 50.0 });
    s.act("leave the page", || page.set(false));
    s.send(Input::PointerMoved { x: 51.0, y: 50.0 });
    assert_eq!(lost(&mut s), []);
}

/// Class 1: a source, key or view that panics once leaves the rest as it
/// was, and the next good value shows.
#[test]
fn a_panic_in_the_value_the_key_or_the_view_is_recovered() {
    for at in ["value", "key", "view"] {
        let n = Signal::new(0_u32);
        let mut s = scenario(move || {
            div()
                .child(text("beside"))
                .child(keyed(
                    move || {
                        let v = n.get();
                        assert!(at != "value" || v != 1, "value");
                        Some(v)
                    },
                    move |v| {
                        assert!(at != "key" || *v != 1, "key");
                        *v
                    },
                    move |row: Row<u32, u32>| {
                        assert!(at != "view" || row.key() != 1, "view");
                        text(format!("n {}", row.key()))
                    },
                ))
                .into_element()
        });
        s.act("a bad value", || n.set(1));
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle()));
        assert!(failed.is_err(), "{at}: the panic reaches the caller");
        s.act("a good value", || n.set(2));
        s.settle().unwrap();
        assert!(s.locate("beside").is_ok() && s.locate("n 2").is_ok(), "{at}");
        assert!(s.locate("n 0").is_err(), "{at}: the old view is gone");
    }
}

/// Class 3: a redraw disposed in the frame that changes its data reports
/// nothing late, and its view is unmounted once.
#[test]
fn a_redraw_disposed_with_its_change_reports_nothing_late() {
    let data = Signal::new((1, rows(20)));
    let on = Signal::new(true);
    let log = Rc::new(Log::default());
    let held = Rc::clone(&log);
    let mut s = scenario(move || {
        let log = Rc::clone(&held);
        div()
            .child(gui::component::show(
                move || on.get(),
                move || {
                    let log = Rc::clone(&log);
                    redraw(
                        move || data.get(),
                        move |d: &Data| {
                            let rows = d.1.clone();
                            list(&log, move || rows.clone())
                        },
                    )
                },
            ))
            .into_element()
    });
    s.act("scroll", || log.scroll().scroll_to((0.0, 60.0)));
    s.settle().unwrap();
    s.act("both", || {
        data.set((1, rows(21)));
        on.set(false);
    });
    assert_eq!(lost(&mut s), []);
    assert_eq!((log.built.get(), log.gone.get()), (1, 1));
}
