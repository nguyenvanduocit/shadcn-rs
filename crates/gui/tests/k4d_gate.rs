//! The one gate into user code (ADR-0036, K4d r3), checked by kind: every
//! [`Site`] the engine stores is reached through a row that leaves, and
//! what runs is what the site's rule ([`HeldAs`]) says.
//!
//! The cases are generated from [`Site::ALL`]: [`kind`] names each site
//! without a wildcard, so a site the engine gains fails to compile here,
//! and [`every_site_is_a_case`] fails until the fixture reaches it.
//!
//! The fixture is one window: an [`each`] of rows `[1, 2]`, row 2 owning a
//! scope ([`Cx::scope`]) and the deferred work of its own body (a render,
//! a binding, an effect, a cleanup); and, outside the rows, a portal built
//! in row 2's scope, so its handlers and hooks are row 2's while their
//! nodes stay live and reachable (what holds them is their owner's state,
//! never the row's inertness). Each pass drives every site, then asks the
//! log:
//! - live: every site runs (the script reaches each one);
//! - frozen (row 2 leaves): `Answer`, `Observe`, `Defer` and `Teardown`
//!   sites run nothing; `Inline` runs where it is called;
//! - revived (row 2 back before its exit ends): every `Defer` site that
//!   was due runs, once;
//! - pending (row 2's parent commit not yet run): `Answer` and `Observe`
//!   sites run; an effect notified waits for the commit's end;
//! - torn down: its cleanup runs once; nothing else of it ever runs.
//!
//! [`a_broken_gate_fails_every_arm`] turns the gate off
//! ([`GateFault::Gate`]) and shows each held arm fails. And a steady frame
//! with work held allocates nothing ([`a_steady_frame_allocates_nothing`],
//! D045).

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};
use std::thread::ThreadId;
use std::time::Duration;

use gui::app::Scenario;
use gui::component::{Derive, each, show};
use gui::engine::{HeldAs, Site};
use gui::events::{ImeEvent, Key, KeyEvent, Modifiers, NamedKey, TouchEvent, TouchPhase};
use gui::prelude::*;
use gui::window::Input;
use gui::{
    Animation, Callback, Dismiss, DismissPolicy, Div, Effect, Element, FocusHandle, Layer, ListState, Members,
    PointerKind, Positioning, Preedit, Scope, ScrollHandle, Signal, deferred, div, key_of, virtual_each,
};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

/// Long enough that a pass ends before row 2's exit does.
const EXIT_MS: f32 = 2000.0;

/// What ran, by the test's thread (tests run side by side).
static LOG: Mutex<Vec<(ThreadId, &'static str)>> = Mutex::new(Vec::new());

fn log(kind: &'static str) {
    let me = std::thread::current().id();
    LOG.lock().unwrap_or_else(PoisonError::into_inner).push((me, kind));
}

fn take() -> Vec<&'static str> {
    let me = std::thread::current().id();
    let mut l = LOG.lock().unwrap_or_else(PoisonError::into_inner);
    let (mine, rest): (Vec<_>, Vec<_>) = l.drain(..).partition(|(t, _)| *t == me);
    *l = rest;
    mine.into_iter().map(|(_, k)| k).collect()
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The kind the fixture logs a [`Site`] as: every site, without a
/// wildcard, so a site the engine gains fails to compile here.
const fn kind(site: Site) -> &'static str {
    match site {
        Site::Click => "click",
        Site::MouseDown => "mouse_down",
        Site::Measured => "measured",
        Site::Drag => "drag",
        Site::KeyDown => "key_down",
        Site::KeyUp => "key_up",
        Site::WindowKey => "window_key",
        Site::SecondaryClick => "secondary_click",
        Site::Hover => "hover",
        Site::PointerMove => "pointer_move",
        Site::Wheel => "wheel",
        Site::FocusOnPress => "focus_on_press",
        Site::PressFocuses => "press_focuses",
        Site::LongPress => "long_press",
        Site::Release => "release",
        Site::Touch => "touch",
        Site::Ime => "ime",
        Site::Dismiss => "dismiss",
        Site::Reveal => "reveal",
        Site::ScrollLayout => "scroll_layout",
        Site::ListLayout => "list_layout",
        Site::LaidOut => "laid_out",
        Site::Callback => "callback",
        Site::Timer => "timer",
        Site::Mail => "mail",
        Site::AfterLayout => "after_layout",
        Site::Stage => "stage",
        Site::Effect => "effect",
        Site::Cleanup => "cleanup",
        Site::Derive => "derive",
        Site::Render => "render",
        Site::Binding => "binding",
    }
}

/// What the fixture's sites read and the script drives.
#[derive(Clone)]
struct Cx {
    rows: Signal<Vec<u32>>,
    /// What row 2's deferred work reads: written in each pass.
    tick: Signal<u32>,
    /// Row 2's scope, stashed as it renders.
    scope: Rc<Cell<Option<Scope>>>,
    /// The portal, built in row 2's scope once it exists.
    portal: Rc<RefCell<Option<Element>>>,
    shown: Signal<bool>,
    fa: FocusHandle,
    fb: FocusHandle,
    /// Made in row 2's scope with the portal.
    made: Rc<RefCell<Option<Made>>>,
    /// What the layer's dismiss answer runs besides logging (a test's).
    on_dismiss: Hook,
}

/// A test's code a handler runs besides logging, set and taken by the test.
type Hook = Rc<RefCell<Option<Box<dyn Fn()>>>>;

/// What the portal's build made in row 2's scope that the script calls.
struct Made {
    callback: Callback<u32, ()>,
    derive: Derive<bool, bool>,
    mail: gui::Sender<u32>,
    port: gui::Port<u32>,
}

fn leaving(d: Div) -> Div {
    d.duration_ms(EXIT_MS).exit_animation(Animation::exit().fade(0.0))
}

/// Row 2's body: a render, a binding and an effect reading `tick` (each
/// logs when it runs with `tick` set), and a cleanup. Row 1 is plain.
fn row(k: u32, cx: &Cx) -> Element {
    if k != 2 {
        return leaving(div()).width(100.0).height(10.0).into_element();
    }
    cx.scope.set(Some(Scope::new()));
    let tick = cx.tick;
    gui::on_cleanup(|| log("cleanup"));
    let _effect = Effect::new(move || {
        if tick.get() > 0 {
            log("effect");
        }
    });
    leaving(div())
        .on_stage(|_| log("stage"))
        .width(100.0)
        .height(10.0)
        .child(gui::component::show(
            move || {
                if tick.get() > 0 && !gui::engine::forking() {
                    log("render");
                }
                true
            },
            move || {
                div().size(1.0).opacity(move || {
                    if tick.get() > 0 && !gui::engine::forking() {
                        log("binding");
                    }
                    1.0
                })
            },
        ))
        .into_element()
}

/// The portal (built in row 2's scope, outside any render): A (0,40
/// 80×80) with A1 (40×40: drag, touch, long press) inside; B (100,40,
/// focusable, an IME target, measured, a member); S (200,40, a scroll
/// container with a keyed row far below); V (0,140, a virtual list); a
/// paragraph with a link (100,210); a layer at (250,200) taking every
/// dismiss. Its root takes the window's keys and focuses on press.
fn portal(cx: &Cx, members: &Members<u32>, scroll: &ScrollHandle, list: &ListState) -> Element {
    let tick = cx.tick;
    let a1 = div()
        .size(40.0)
        .on_drag(|_| log("drag"))
        .on_touch(|_| log("touch"))
        .on_long_press(|_| log("long_press"));
    let a = div()
        .aria_label("A")
        .track_focus(cx.fa)
        .position(Position::Absolute)
        .left(0.0)
        .top(40.0)
        .size(80.0)
        .on_hover(|_| log("hover"))
        .on_pointer_move(|_| log("pointer_move"))
        .on_mouse_down(|_| log("mouse_down"))
        .on_click(|_| log("click"))
        .on_release(|_| log("release"))
        .on_wheel(|_| {
            log("wheel");
            false
        })
        .focus_on_press(|_| {
            log("focus_on_press");
            false
        })
        .child(a1);
    let b = div()
        .aria_label("B")
        .track_focus(cx.fb)
        .position(Position::Absolute)
        .left(100.0)
        .top(40.0)
        .width(move || 80.0 + f32::from(u16::try_from(tick.get() % 8).unwrap_or(0)))
        .height(80.0)
        .member(members, 1)
        .on_secondary_click(|_| log("secondary_click"))
        .on_key_down(|_| {
            log("key_down");
            false
        })
        .on_key_up(|_| {
            log("key_up");
            false
        })
        .on_ime(|_: &ImeEvent| log("ime"))
        .on_measured(|_| log("measured"));
    let on_dismiss = Rc::clone(&cx.on_dismiss);
    let layer = Layer::new()
        .dismiss(DismissPolicy::DEFAULT.scroll(true))
        .on_dismiss(move |_| {
            log("dismiss");
            if let Some(f) = &*on_dismiss.borrow() {
                f();
            }
            Dismiss::Veto
        });
    let s = div()
        .track_scroll(scroll)
        .position(Position::Absolute)
        .left(200.0)
        .top(40.0)
        .width(80.0)
        .height(100.0)
        .overflow_y(Overflow::Scroll)
        .child(div().size(10.0).child(deferred(
            Positioning::At { x: 250.0, y: 200.0 },
            div().size(40.0).layer(layer),
        )))
        .child(div().height(300.0))
        .child(div().key(key_of("far")).aria_label("far").focusable().height(40.0));
    let v = virtual_each(
        list,
        || 100,
        |i| key_of(&format!("r{i}")),
        |row| {
            let i = row.index_untracked();
            div().height(20.0).child(gui::text(format!("row {i}"))).into_element()
        },
    )
    .position(Position::Absolute)
    .left(0.0)
    .top(140.0)
    .width(180.0)
    .height(60.0);
    let link = gui::element::text("")
        .key(key_of("para"))
        .span(gui::element::span("link").key(1).on_click(|_| log("span_click")));
    div()
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .width(300.0)
        .height(240.0)
        .on_window_key(|_| {
            log("window_key");
            false
        })
        .press_focuses(|| {
            log("press_focuses");
            None
        })
        .child(a)
        .child(b)
        .child(s)
        .child(v)
        .child(div().position(Position::Absolute).left(100.0).top(210.0).child(link))
        .into_element()
}

fn fixture() -> (Scenario, Cx) {
    let cx = Cx {
        rows: Signal::new(vec![1, 2]),
        tick: Signal::new(0),
        scope: Rc::default(),
        portal: Rc::default(),
        shown: Signal::new(false),
        fa: FocusHandle::new(),
        fb: FocusHandle::new(),
        made: Rc::default(),
        on_dismiss: Rc::default(),
    };
    let c = cx.clone();
    let mut s = Scenario::measuring(
        move || {
            let (c1, c2) = (c.clone(), c.clone());
            let rows = c.rows;
            div()
                .child(each(move || rows.get(), |r| *r, move |r| row(r.key(), &c1)))
                .child(show(move || c2.shown.get(), {
                    move || c.portal.borrow().clone().expect("built")
                }))
                .into_element()
        },
        400,
        300,
        1.0,
    )
    .expect("a scenario");
    // Class 12: every frame is checked cold; a cold frame releases and
    // runs nothing held, and shows what the live one does.
    s.check_cold(true);
    s.play_motion();
    s.settle().expect("settled");
    let members: Members<u32> = Members::new();
    let scroll = ScrollHandle::new();
    let list = ListState::new(20.0);
    let scope = cx.scope.get().expect("row 2's scope");
    let built = scope.run(|| {
        members.on_laid_out(|_| log("laid_out"));
        scroll.on_layout(|_| {
            log("scroll_layout");
            false
        });
        scroll.on_reveal(|_| {
            log("reveal");
            false
        });
        list.on_layout(|_| {
            log("list_layout");
            false
        });
        let made = Made {
            callback: Callback::new(|_| log("callback")),
            derive: Derive::new(|on: bool| {
                log("derive");
                on
            }),
            mail: gui::mailbox(|_: u32| log("mail")),
            port: gui::port(|_: u32| log("mail")),
        };
        (portal(&cx, &members, &scroll, &list), made)
    });
    *cx.portal.borrow_mut() = Some(built.0);
    *cx.made.borrow_mut() = Some(built.1);
    s.act("show the portal", || cx.shown.set(true));
    s.settle().expect("settled");
    assert!(take().contains(&"stage"), "the mounted row reported entry");
    (s, cx)
}

fn key(k: NamedKey) -> Input {
    Input::Key(KeyEvent::for_test(Key::Named(k), None, Modifiers::default()))
}

fn touch(phase: TouchPhase, x: f32, y: f32) -> Input {
    Input::Touch(TouchEvent::for_test(1, PointerKind::Touch, phase, x, y))
}

fn act_on(s: &mut Scenario, action: accesskit::Action, label: &str) {
    let mut ts = gui::text::TextSystem::new();
    let tree = gui::access::tree(s.last(), gui::focus::focused(), 1.0, "t", &mut ts);
    let target_node = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some(label))
        .map(|(id, _)| *id)
        .expect("a node by that label");
    drop(s.send(Input::Act(accesskit::ActionRequest {
        action,
        target_tree: accesskit::TreeId::ROOT,
        target_node,
        data: None,
    })));
}

/// Drive every input site of the portal once.
fn inputs(s: &mut Scenario) {
    for input in [
        Input::PointerMoved { x: 60.0, y: 100.0 },
        Input::MouseDown { x: 60.0, y: 100.0 },
        Input::MouseUp { x: 60.0, y: 100.0 },
        Input::MouseDown { x: 10.0, y: 50.0 },
        Input::PointerMoved { x: 30.0, y: 70.0 },
        Input::MouseUp { x: 30.0, y: 70.0 },
        Input::ButtonDown {
            x: 110.0,
            y: 50.0,
            button: gui::PointerButton::Secondary,
        },
        Input::MouseUp { x: 110.0, y: 50.0 },
        // Pressed on B, released over A: A's release.
        Input::MouseDown { x: 110.0, y: 50.0 },
        Input::PointerMoved { x: 60.0, y: 100.0 },
        Input::MouseUp { x: 60.0, y: 100.0 },
        Input::PointerMoved { x: 60.0, y: 100.0 },
        Input::Wheel { dx: 0.0, dy: 20.0 },
        touch(TouchPhase::Started, 20.0, 60.0),
        touch(TouchPhase::Ended, 20.0, 60.0),
    ] {
        drop(s.send(input));
    }
    drop(s.send(touch(TouchPhase::Started, 20.0, 60.0)));
    s.wait(ms(800));
    s.settle().expect("settled");
    drop(s.send(touch(TouchPhase::Ended, 20.0, 60.0)));
    act_on(s, accesskit::Action::Focus, "B");
    for input in [
        key(NamedKey::ArrowDown),
        Input::Ime(ImeEvent::Preedit(
            Preedit::default().text("a".to_owned()).cursor(Some((1, 1))),
        )),
        Input::Ime(ImeEvent::Commit("ab".to_owned())),
        key(NamedKey::Escape),
    ] {
        drop(s.send(input));
    }
    s.key_up(NamedKey::ArrowDown);
    act_on(s, accesskit::Action::ScrollIntoView, "far");
    // A press on the portal itself reaches its PressFocuses handler.
    drop(s.send(Input::MouseDown { x: 280.0, y: 10.0 }));
    drop(s.send(Input::MouseUp { x: 280.0, y: 10.0 }));
    if let Ok((x, y)) = s.locate("link") {
        drop(s.send(Input::PointerMoved { x, y }));
        drop(s.send(Input::MouseDown { x, y }));
        drop(s.send(Input::MouseUp { x, y }));
    }
    // A press outside the layer: its dismiss is asked.
    drop(s.send(Input::MouseDown { x: 390.0, y: 290.0 }));
    drop(s.send(Input::MouseUp { x: 390.0, y: 290.0 }));
    s.settle().expect("settled");
}

/// Drive every site once: input, layout (a resize and `tick`), the calls,
/// and the deferred work queued in row 2's scope.
fn drive(s: &mut Scenario, cx: &Cx, size: (u32, u32)) {
    inputs(s);
    let scope = cx.scope.get().expect("row 2's scope");
    {
        let made = cx.made.borrow();
        let made = made.as_ref().expect("made");
        made.callback.call(1);
        let _ = made.derive.call(true);
        // Refused once row 2 is torn down (its mailbox closed with it).
        made.mail.send(1).ok();
        made.port.post(1);
    }
    // Nothing can be queued for an owner gone (row 2 torn down).
    if scope.is_alive() {
        scope.run(|| {
            let _timer = gui::clock::after(ms(5), || log("timer"));
            gui::component::after_layout(|| log("after_layout"));
        });
    }
    let tick = cx.tick;
    s.act("tick", move || tick.set(tick.get().saturating_add(1)));
    s.resize(size.0, size.1).expect("resized");
    s.wait(ms(20));
    s.settle().expect("settled");
}

fn kinds(log: &[&'static str]) -> BTreeSet<&'static str> {
    log.iter().copied().collect()
}

/// Every site, in the pass the fixture is in: those whose rule `held`
/// holds that ran, and those it does not hold that did not (`None`:
/// either is right).
fn wrong(ran: &BTreeSet<&'static str>, held: impl Fn(HeldAs) -> Option<bool>) -> Vec<String> {
    Site::ALL
        .iter()
        .filter_map(|&site| {
            let k = kind(site);
            let rule = site.held_as();
            match (held(rule)?, ran.contains(k)) {
                (true, true) => Some(format!("{site:?} ({rule:?}) ran")),
                (false, false) => Some(format!("{site:?} ({rule:?}) did not run")),
                _ => None,
            }
        })
        .collect()
}

/// The passes: what went wrong in each, by site.
#[derive(Debug, Default)]
struct Passes {
    live: Vec<String>,
    frozen: Vec<String>,
    revived: Vec<String>,
    torn_down: Vec<String>,
}

fn passes() -> Passes {
    let (mut s, cx) = fixture();
    let mut out = Passes::default();
    // Live: every site runs but the cleanup.
    drive(&mut s, &cx, (380, 280));
    out.live = wrong(&kinds(&take()), |r| {
        (r != HeldAs::Lifecycle).then_some(r == HeldAs::Teardown)
    });
    // Frozen: row 2 leaves. Nothing of it runs but what is inline.
    let rows = cx.rows;
    s.act("row 2 leaves", || rows.set(vec![1]));
    s.settle().expect("settled");
    let closing = take();
    if !closing.contains(&"stage") {
        out.frozen.push("Stage did not report the frozen exit".into());
    }
    drive(&mut s, &cx, (400, 300));
    out.frozen.extend(wrong(&kinds(&take()), |r| Some(r != HeldAs::Inline)));
    // Revived: row 2 back before its exit ends. What was deferred runs;
    // nothing of the frozen pass's input or layout is answered late.
    s.act("row 2 back", || rows.set(vec![1, 2]));
    s.settle().expect("settled");
    // The clock's next tick: a timer that came due while held runs.
    s.wait(ms(1));
    s.settle().expect("settled");
    let revived = take();
    // What observes layout sees the revival's (it is no late answer).
    out.revived = wrong(&kinds(&revived), |r| match r {
        HeldAs::Observe => None,
        HeldAs::Lifecycle => Some(false),
        r => Some(r != HeldAs::Defer),
    });
    // Each deferred kind once (the mail twice: a mailbox's and a port's).
    for site in Site::ALL.iter().filter(|s| s.held_as() == HeldAs::Defer) {
        let k = kind(*site);
        let n = revived.iter().filter(|r| **r == k).count();
        let want = if *site == Site::Mail { 2 } else { 1 };
        if n > want {
            out.revived.push(format!("{site:?} ran {n} times"));
        }
    }
    // Torn down: row 2 leaves for good. Its cleanup runs once; nothing
    // else of it runs again, by any path.
    s.act("row 2 leaves again", || rows.set(vec![1]));
    s.rest(ms(5000)).expect("at rest");
    s.wait(ms(10));
    s.settle().expect("settled");
    let gone = take();
    if gone.iter().filter(|k| **k == "cleanup").count() != 1 {
        out.torn_down.push(format!("its cleanup ran {:?}", gone));
    }
    drive(&mut s, &cx, (380, 280));
    let after = kinds(&take());
    out.torn_down.extend(wrong(&after, |r| Some(r != HeldAs::Inline)));
    out
}

/// Every site the engine stores is a case here, and the live pass
/// reaches each one.
#[test]
fn every_site_is_a_case() {
    let p = passes();
    assert!(p.live.is_empty(), "the live pass misses sites: {:#?}", p.live);
    let stored = gui::engine::stored_kinds();
    let missing: Vec<_> = Site::ALL.iter().filter(|s| !stored.contains(s)).collect();
    assert!(missing.is_empty(), "sites the fixture stores none of: {missing:?}");
}

/// Each site does what its rule says, in every pass.
#[test]
fn every_site_is_held_by_its_rule() {
    let p = passes();
    assert!(p.live.is_empty(), "live: {:#?}", p.live);
    assert!(p.frozen.is_empty(), "frozen: {:#?}", p.frozen);
    assert!(p.revived.is_empty(), "revived: {:#?}", p.revived);
    assert!(p.torn_down.is_empty(), "torn down: {:#?}", p.torn_down);
}

/// Pending: row 2's parent's commit has not run (its source was written,
/// no frame since). Input and layout are answered; an effect notified
/// waits for the commit's end.
#[test]
fn a_pending_commit_answers_and_defers() {
    let (mut s, cx) = fixture();
    let (rows, tick) = (cx.rows, cx.tick);
    // The press's first answer (the layer's dismiss, a press outside it)
    // reorders the rows, row 2 kept, and writes what row 2's effect
    // reads: its commit is pending until the next frame. The press's
    // later answers (row 2's too) run in the same dispatch.
    *cx.on_dismiss.borrow_mut() = Some(Box::new(move || {
        rows.set(vec![2, 1]);
        tick.set(tick.get().saturating_add(1));
    }));
    drop(s.send(Input::MouseDown { x: 60.0, y: 100.0 }));
    cx.on_dismiss.borrow_mut().take();
    s.settle().expect("settled");
    let got = take();
    let at = |k: &str| got.iter().position(|g| *g == k);
    let (pressed, effect) = (at("mouse_down"), at("effect"));
    assert!(pressed.is_some(), "input is answered under a pending commit: {got:?}");
    assert!(
        effect.is_some_and(|e| pressed.is_some_and(|p| e > p)),
        "an effect notified under a pending commit runs after it, not in the dispatch: {got:?}"
    );
    assert_eq!(got.iter().filter(|k| **k == "effect").count(), 1, "once: {got:?}");
}

/// The broken switch: with the gate off, every arm it holds fails.
#[cfg(debug_assertions)]
#[test]
fn a_broken_gate_fails_every_arm() {
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            gui::engine::inject(None);
        }
    }
    gui::engine::inject(Some(gui::engine::GateFault::Gate));
    let _off = Off;
    let p = passes();
    let missed: Vec<Site> = Site::ALL
        .iter()
        .copied()
        .filter(|s| matches!(s.held_as(), HeldAs::Answer | HeldAs::Observe | HeldAs::Defer))
        .filter(|s| !p.frozen.iter().any(|w| w.starts_with(&format!("{s:?} "))))
        .collect();
    assert!(missed.is_empty(), "arms a broken gate does not fail: {missed:?}");
}

/// D045: the gate allocates nothing. Every site through it, owned by
/// nothing (the gate's own path), allocates nothing; and a frame with
/// nothing to do while a frozen row holds work allocates nothing.
#[test]
fn a_steady_frame_allocates_nothing() {
    // Warm: the thread's first call makes its thread-locals.
    for &site in Site::ALL {
        let _ = gui::engine::call_out(site, || ());
    }
    for &site in Site::ALL {
        let ((), heap) = gui::heap::measure(|| {
            let _ = gui::engine::call_out(site, || ());
        });
        let heap = heap.expect("counted");
        assert_eq!(
            (heap.allocations, heap.allocated),
            (0, 0),
            "{site:?} through the gate allocated"
        );
    }
    // Work of every deferred kind held: posts (mail, a port's, a hook
    // after layout), a timer, an effect and a render node.
    let (mut s, cx) = fixture();
    let rows = cx.rows;
    s.act("row 2 leaves", || rows.set(vec![1]));
    s.settle().expect("settled");
    drive(&mut s, &cx, (400, 300));
    s.settle().expect("settled");
    // What a frame asks of each queue that holds it: the posts, the
    // timers due and the next deadline, the runtime's flush. Warmed once.
    let ask = || {
        gui::component::run_post();
        let _ = gui::clock::advance_to(gui::clock::current_time());
        std::hint::black_box(gui::clock::next_deadline());
        gui::reactive::batch(|| ());
    };
    take();
    ask();
    let ((), heap) = gui::heap::measure(ask);
    let heap = heap.expect("counted");
    assert_eq!(
        (heap.allocations, heap.allocated),
        (0, 0),
        "a frame's asks of the queues holding work allocated"
    );
    assert!(take().is_empty(), "held work ran");
}

// ------------------------------------------------- failure classes

/// Rows `keys`, each with a port whose deliver runs `on(row, value)`;
/// every exit long. The scenario, the rows' signal and the ports by row.
type Ports = Rc<RefCell<Vec<(u32, gui::Port<u32>)>>>;

fn rows_with_ports(keys: Vec<u32>, on: impl Fn(u32, u32) + 'static) -> (Scenario, Signal<Vec<u32>>, Ports) {
    let rows = Signal::new(keys);
    let ports: Ports = Rc::default();
    let (p, on) = (Rc::clone(&ports), Rc::new(on));
    let mut s = Scenario::measuring(
        move || {
            let (p, on) = (Rc::clone(&p), Rc::clone(&on));
            div()
                .child(each(
                    move || rows.get(),
                    |r| *r,
                    move |r| {
                        let k = r.key();
                        let on = Rc::clone(&on);
                        p.borrow_mut().push((k, gui::port(move |v: u32| on(k, v))));
                        leaving(div()).width(100.0).height(10.0).into_element()
                    },
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.play_motion();
    s.settle().expect("settled");
    (s, rows, ports)
}

fn post(ports: &Ports, row: u32, v: u32) {
    let p = ports.borrow().iter().rev().find(|(k, _)| *k == row).map(|(_, p)| *p);
    p.expect("the row's port").post(v);
}

/// Class 13: what a frame asks of held work does not grow with it. Idle
/// frames while 10 or 1000 posts are held ask the gate as often.
#[cfg(debug_assertions)]
#[test]
fn idle_frames_ask_nothing_per_held_entry() {
    let asks = |n: u32| {
        let (mut s, rows, ports) = rows_with_ports(vec![1], |_, _| log("mail"));
        s.act("leave", || rows.set(vec![]));
        s.settle().expect("settled");
        for v in 0..n {
            post(&ports, 1, v);
        }
        s.wait(ms(16));
        s.settle().expect("settled");
        let before = gui::engine::held_asks();
        for _ in 0..5 {
            s.wait(ms(16));
            s.settle().expect("settled");
        }
        assert!(take().is_empty(), "held work ran");
        gui::engine::held_asks().saturating_sub(before)
    };
    let (few, many) = (asks(10), asks(1000));
    assert_eq!(
        few, many,
        "5 idle frames asked {few} times over 10 held posts, {many} over 1000"
    );
}

/// Class 16: reviving one row releases its own work alone; the other
/// row's stays held until it is revived.
#[test]
fn reviving_one_row_releases_only_its_own_work() {
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = Rc::clone(&got);
    let (mut s, rows, ports) = rows_with_ports(vec![1, 2], move |k, v| g.borrow_mut().push((k, v)));
    s.act("both leave", || rows.set(vec![]));
    s.settle().expect("settled");
    post(&ports, 1, 10);
    post(&ports, 2, 20);
    s.act("row 1 back", || rows.set(vec![1]));
    s.settle().expect("settled");
    assert_eq!(*got.borrow(), [(1, 10)], "row 2's work stays held");
    s.act("row 2 back", || rows.set(vec![1, 2]));
    s.settle().expect("settled");
    assert_eq!(*got.borrow(), [(1, 10), (2, 20)]);
}

/// Class 1: released work that panics is the arbiter's; the rest of
/// what was held runs after it, in order, and nothing runs twice.
#[test]
fn a_panic_in_released_work_runs_the_rest_in_order() {
    let got = Rc::new(RefCell::new(Vec::new()));
    let g = Rc::clone(&got);
    let (mut s, rows, ports) = rows_with_ports(vec![1], move |_, v| {
        g.borrow_mut().push(v);
        assert_ne!(v, 1, "the first released post panics");
    });
    s.act("leave", || rows.set(vec![]));
    s.settle().expect("settled");
    for v in [1, 2, 3] {
        post(&ports, 1, v);
    }
    let raised = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.act("back", || rows.set(vec![1]));
        s.settle().expect("settled");
    }));
    assert!(raised.is_err(), "the panic is raised, not swallowed");
    s.settle().expect("settled");
    assert_eq!(*got.borrow(), [1, 2, 3], "each once, in order");
}

/// Class 2: released work that makes its own row leave again holds the
/// rest of that row's work, which runs at the next revival.
#[test]
fn released_work_that_refreezes_its_row_holds_the_rest() {
    let rows = Rc::new(Cell::new(None::<Signal<Vec<u32>>>));
    let got = Rc::new(RefCell::new(Vec::new()));
    let (g, r) = (Rc::clone(&got), Rc::clone(&rows));
    let (mut s, rows_signal, ports) = rows_with_ports(vec![1], move |_, v| {
        g.borrow_mut().push(v);
        if v == 1 {
            r.get().expect("set").set(vec![]);
        }
    });
    rows.set(Some(rows_signal));
    s.act("leave", || rows_signal.set(vec![]));
    s.settle().expect("settled");
    post(&ports, 1, 1);
    post(&ports, 1, 2);
    s.act("back", || rows_signal.set(vec![1]));
    s.settle().expect("settled");
    assert_eq!(*got.borrow(), [1], "the row left again before 2 ran");
    s.act("back again", || rows_signal.set(vec![1]));
    s.settle().expect("settled");
    assert_eq!(*got.borrow(), [1, 2]);
}
