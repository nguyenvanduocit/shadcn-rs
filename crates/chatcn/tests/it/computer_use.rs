//! Computer use elements, as a user meets them: the agent's cursor, the marks the model sees, the browser frame,
//! the filmstrip, parallel tabs, the form review, the sensitive action gate, the sign-in handoff and the action log.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use chatcn::computer_use::*;
use gui::component::once;
use gui::prelude::*;
use gui::{NamedKey, Signal};
use support::*;

/// `make` mounted with a signal the test drives, in a `width`×`height` window.
fn rig<T: Clone + PartialEq + 'static, E: IntoElement>(
    width: u32,
    height: u32,
    initial: T,
    make: impl Fn(Signal<T>) -> E + Clone + 'static,
) -> (gui::Scenario, Signal<T>) {
    let slot: Rc<OnceCell<Signal<T>>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(width, height, move || {
        once::component(move || {
            let v = Signal::new(initial.clone());
            slot.get_or_init(|| v);
            gui::div().width(pct(100.0)).padding(16.0).child(make(v))
        })
    });
    let v = *keep.get().expect("mounted");
    (s, v)
}

/// What a callback heard, shared with the test.
type Log<T> = Rc<RefCell<Vec<T>>>;

/// A positioned 400×250 box for an overlay.
fn stage(child: impl IntoElement) -> gui::Div {
    gui::div()
        .named("stage")
        .position(Position::Relative)
        .width(400.0)
        .height(250.0)
        .child(child)
}

// --- agent cursor ------------------------------------------------------------------------------------------------

#[test]
fn agent_cursor_glides_by_distance_and_tells_arrival_once_it_lands() {
    let arrived: Log<()> = Rc::default();
    let heard = arrived.clone();
    let (mut s, x) = rig(640, 400, 0.1_f32, move |x| {
        let heard = heard.clone();
        stage(agent_cursor(move || {
            let heard = heard.clone();
            AgentCursorProps::default()
                .at(x.get(), 0.5)
                .on_arrive(move || heard.borrow_mut().push(()))
        }))
    });
    assert!(arrived.borrow().is_empty(), "nothing lands at mount");
    act(&mut s, || x.set(0.9));
    let ms = glide_ms(0.8, 1.0);
    assert_eq!(ms, 720);
    step(&mut s, ms - 20);
    assert!(arrived.borrow().is_empty(), "still gliding");
    step(&mut s, 30);
    assert_eq!(arrived.borrow().len(), 1);
    let tip = bounds(&s, "agent-cursor-pointer").expect("pointer");
    let box_ = bounds(&s, "stage").expect("stage");
    assert!(
        (tip.x - (box_.x + 0.9 * box_.width)).abs() < 1.0,
        "the tip sits at its fraction"
    );
    assert_eq!(glide_ms(0.0, 1.0), 280);
    assert_eq!(glide_ms(0.8, 2.0), 360);
    assert_eq!(glide_ms(0.8, 0.0), 720, "a speed of zero counts as one");
}

#[test]
fn agent_cursor_rings_each_click_id_once_after_landing() {
    let (mut s, action) = rig(640, 400, ("a".to_owned(), 0.2_f32), move |action| {
        stage(agent_cursor(move || {
            let (id, x) = action.get();
            AgentCursorProps::default()
                .at(x, 0.5)
                .action(Some(CursorAction::new(ActionKind::Click, "Click Buy").id(id)))
        }))
    });
    assert!(has(&s, "agent-cursor-ring"), "a click present at mount rings");
    step(&mut s, RING_MS + 10);
    assert!(!has(&s, "agent-cursor-ring"));
    act(&mut s, || action.set(("a".to_owned(), 0.8)));
    step(&mut s, 1_000);
    assert!(!has(&s, "agent-cursor-ring"), "the same id never rings twice");
    act(&mut s, || action.set(("b".to_owned(), 0.2)));
    assert!(!has(&s, "agent-cursor-ring"), "a new click waits for the landing");
    step(&mut s, glide_ms(0.6, 1.0));
    assert!(has(&s, "agent-cursor-ring"));
}

#[test]
fn agent_cursor_names_the_action_to_the_reader_and_hides_the_drawing() {
    let s = mount(|| {
        stage(agent_cursor(
            AgentCursorProps::default()
                .name(Some("Agent".to_owned()))
                .action(Some(CursorAction::new(ActionKind::Type, "Type 12 in Amount"))),
        ))
    });
    assert_eq!(
        text_in(&s, "agent-cursor-status").as_deref(),
        Some("Agent: Type 12 in Amount")
    );
    assert!(
        text_in(&s, "agent-cursor-label")
            .expect("label")
            .contains("Type 12 in Amount")
    );
    let mut s = s;
    let status = with_role(&mut s, "Status");
    assert_eq!(status.len(), 1);
    assert!(
        heard(&mut s)
            .iter()
            .all(|h| h.label.as_deref() != Some("Type 12 in Amount") || h.role == "Status"),
        "the label itself is drawing only"
    );
}

#[test]
fn agent_cursor_idle_dims_and_folds_the_label_its_props_closure_switches_to() {
    let (mut s, state) = rig(640, 400, CursorState::Active, move |state| {
        stage(agent_cursor(move || {
            AgentCursorProps::default()
                .state(state.get())
                .action(Some(CursorAction::new(ActionKind::Click, "Click Pay")))
        }))
    });
    assert!(has(&s, "agent-cursor-label"));
    act(&mut s, || state.set(CursorState::Idle));
    assert!(
        !has(&s, "agent-cursor-label"),
        "idle with no idle label folds the label"
    );
    act(&mut s, || state.set(CursorState::Active));
    assert!(has(&s, "agent-cursor-label"));
}

#[test]
fn agent_cursor_flips_its_label_to_stay_inside_near_the_right_edge() {
    let s = mount(|| {
        stage(agent_cursor(
            AgentCursorProps::default()
                .at(0.95, 0.5)
                .action(Some(CursorAction::new(ActionKind::Click, "Click Cart, 1 item"))),
        ))
    });
    let label = bounds(&s, "agent-cursor-label").expect("label");
    let tip = bounds(&s, "agent-cursor-pointer").expect("pointer");
    assert!(label.x + label.width <= tip.x, "the label sits left of the tip");
}

// --- agent browser frame -----------------------------------------------------------------------------------------

#[test]
fn agent_browser_frame_types_a_new_address_within_a_second_while_the_agent_drives() {
    let (mut s, url) = rig(900, 700, "https://shop.example/".to_owned(), |url| {
        agent_browser_frame(move || AgentBrowserFrameProps::default().url(url.get()))
    });
    assert_eq!(
        text_in(&s, "agent-browser-frame-address").as_deref(),
        Some("shop.example ")
    );
    let next = "https://shop.example/search?q=trail".to_owned();
    let chars = next.chars().count();
    let step_ms = u64::from(type_step_ms(chars, TYPE_MS));
    assert_eq!(step_ms, 28);
    act(&mut s, || url.set(next));
    assert!(has(&s, "agent-browser-frame-caret"), "typing starts from nothing");
    step(&mut s, step_ms * 8);
    assert_eq!(text_in(&s, "agent-browser-frame-address").as_deref(), Some("https:// "));
    step(&mut s, 1_000 - step_ms * 8);
    assert!(!has(&s, "agent-browser-frame-caret"), "done within a second");
    assert_eq!(
        text_in(&s, "agent-browser-frame-address").as_deref(),
        Some("shop.example /search?q=trail")
    );
    assert_eq!(
        type_step_ms(100, 28),
        10,
        "a long address types faster to finish in a second"
    );
}

#[test]
fn agent_browser_frame_shows_an_address_at_once_while_you_drive() {
    let (mut s, url) = rig(900, 700, "https://a.example/".to_owned(), |url| {
        agent_browser_frame(move || AgentBrowserFrameProps::default().mode(BrowserMode::User).url(url.get()))
    });
    act(&mut s, || url.set("https://b.example/x".to_owned()));
    assert!(!has(&s, "agent-browser-frame-caret"));
    assert_eq!(
        text_in(&s, "agent-browser-frame-address").as_deref(),
        Some("b.example /x")
    );
}

#[test]
fn agent_browser_frame_shields_the_page_until_you_take_over_and_hand_back() {
    let heard: Log<&'static str> = Rc::default();
    let page_clicks: Log<()> = Rc::default();
    let (h, p) = (heard.clone(), page_clicks.clone());
    let (mut s, mode) = rig(900, 700, BrowserMode::Agent, move |mode| {
        let (h1, h2, p) = (h.clone(), h.clone(), p.clone());
        let screen = Screen::new(move || {
            let p = p.clone();
            gui::div()
                .named("page-target")
                .size(pct(100.0))
                .on_click(move |_| p.borrow_mut().push(()))
                .into_element()
        });
        agent_browser_frame(move || {
            let (h1, h2) = (h1.clone(), h2.clone());
            AgentBrowserFrameProps::default()
                .mode(mode.get())
                .url("https://shop.example/".to_owned())
                .screen(Some(screen.clone()))
                .on_take_over(move || h1.borrow_mut().push("take"))
                .on_hand_back(move || h2.borrow_mut().push("back"))
        })
    });
    assert_eq!(text_in(&s, "agent-browser-frame-status").as_deref(), Some("Watching"));
    click(&mut s, "page-target");
    assert!(page_clicks.borrow().is_empty(), "the shield holds off the pointer");
    assert!(has(&s, "agent-browser-frame-hint"));
    click(&mut s, "agent-browser-frame-take-over");
    click(&mut s, "agent-browser-frame-take-over");
    assert_eq!(*heard.borrow(), ["take"], "a double press asks once");
    act(&mut s, || mode.set(BrowserMode::User));
    assert_eq!(
        text_in(&s, "agent-browser-frame-status").as_deref(),
        Some("You are driving")
    );
    assert!(!has(&s, "agent-browser-frame-shield"));
    click(&mut s, "page-target");
    assert_eq!(page_clicks.borrow().len(), 1);
    click(&mut s, "agent-browser-frame-hand-back");
    click(&mut s, "agent-browser-frame-hand-back");
    assert_eq!(*heard.borrow(), ["take", "back"]);
    act(&mut s, || mode.set(BrowserMode::Agent));
    click(&mut s, "agent-browser-frame-take-over");
    assert_eq!(*heard.borrow(), ["take", "back", "take"], "a new mode asks again");
}

#[test]
fn agent_browser_frame_gives_you_back_forward_and_reload_only_while_yours() {
    let heard: Log<&'static str> = Rc::default();
    let h = heard.clone();
    let (mut s, mode) = rig(900, 700, BrowserMode::Agent, move |mode| {
        let h = h.clone();
        agent_browser_frame(move || {
            let h = h.clone();
            AgentBrowserFrameProps::default()
                .mode(mode.get())
                .pressed(Some(NavButton::Back))
                .on_back(move || h.borrow_mut().push("back"))
        })
    });
    let back = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("Back"))
        .expect("back");
    assert!(back.disabled);
    click(&mut s, "agent-browser-frame-back");
    assert!(heard.borrow().is_empty());
    act(&mut s, || mode.set(BrowserMode::Idle));
    click(&mut s, "agent-browser-frame-back");
    assert_eq!(*heard.borrow(), ["back"]);
}

#[test]
fn agent_browser_frame_paused_and_error_states_say_why_and_offer_the_way_on() {
    let heard: Log<&'static str> = Rc::default();
    let h = heard.clone();
    let (mut s, mode) = rig(900, 700, BrowserMode::Paused, move |mode| {
        let h = h.clone();
        agent_browser_frame(move || {
            let h = h.clone();
            AgentBrowserFrameProps::default()
                .mode(mode.get())
                .paused_reason(Some("Sign in to continue.".to_owned()))
                .error_text(Some("The session timed out.".to_owned()))
                .on_reconnect(move || h.borrow_mut().push("reconnect"))
        })
    });
    assert!(shows(&s, "Sign in to continue."));
    assert_eq!(
        text_in(&s, "agent-browser-frame-status").as_deref(),
        Some("Waiting for you")
    );
    act(&mut s, || mode.set(BrowserMode::Error));
    assert!(shows(&s, "The session timed out."));
    click(&mut s, "agent-browser-frame-reconnect");
    assert_eq!(*heard.borrow(), ["reconnect"]);
}

// --- action filmstrip --------------------------------------------------------------------------------------------

fn film(n: usize) -> Vec<FilmstripStep> {
    (1..=n)
        .map(|i| FilmstripStep::new(format!("f{i}"), ActionKind::Click, format!("Click item {i}")))
        .collect()
}

#[test]
fn action_filmstrip_steps_by_arrow_home_end_and_page_keys() {
    let told: Log<usize> = Rc::default();
    let heard = told.clone();
    let mut s = mount_sized(900, 700, move || {
        action_filmstrip(ActionFilmstripProps::default().steps(film(9)))
            .on_index_change(move |i| heard.borrow_mut().push(i))
    });
    assert_eq!(
        text_in(&s, "action-filmstrip-count").as_deref(),
        Some("9/9"),
        "it opens on the newest"
    );
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Home);
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("1/9"));
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::PageDown);
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("7/9"));
    press(&mut s, NamedKey::PageDown);
    assert_eq!(
        text_in(&s, "action-filmstrip-count").as_deref(),
        Some("9/9"),
        "clamped at the end"
    );
    press(&mut s, NamedKey::ArrowLeft);
    press(&mut s, NamedKey::End);
    assert_eq!(*told.borrow(), [0, 1, 6, 8, 7, 8]);
    assert!(
        text_in(&s, "action-filmstrip-caption")
            .expect("caption")
            .contains("Click item 9")
    );
    let frames = with_role(&mut s, "ListBoxOption");
    assert_eq!(frames.len(), 9);
    assert_eq!(
        frames.first().and_then(|f| f.label.clone()).as_deref(),
        Some("Step 1, Click item 1, done")
    );
}

#[test]
fn action_filmstrip_follows_new_steps_on_the_newest_and_offers_back_to_latest() {
    let (mut s, steps) = rig(900, 700, film(3), |steps| {
        action_filmstrip(move || ActionFilmstripProps::default().steps(steps.get()).live(true))
    });
    act(&mut s, || steps.update(|v| v.extend(film(4).into_iter().skip(3))));
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("4/4"));
    assert!(!has(&s, "action-filmstrip-latest"));
    click(&mut s, "action-filmstrip-prev");
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("3/4"));
    assert!(has(&s, "action-filmstrip-latest"));
    act(&mut s, || steps.update(|v| v.extend(film(5).into_iter().skip(4))));
    assert_eq!(
        text_in(&s, "action-filmstrip-count").as_deref(),
        Some("3/5"),
        "scrolled back, it stays"
    );
    click(&mut s, "action-filmstrip-latest");
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("5/5"));
    assert!(!has(&s, "action-filmstrip-latest"));
}

#[test]
fn action_filmstrip_stays_put_on_new_steps_unless_live() {
    let (mut s, steps) = rig(900, 700, film(3), |steps| {
        action_filmstrip(move || ActionFilmstripProps::default().steps(steps.get()))
    });
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("3/3"));
    act(&mut s, || steps.update(|v| v.extend(film(4).into_iter().skip(3))));
    assert_eq!(
        text_in(&s, "action-filmstrip-count").as_deref(),
        Some("3/4"),
        "not live: a new step does not move you"
    );

    let (mut s, steps) = rig(900, 700, Vec::new(), |steps| {
        action_filmstrip(move || ActionFilmstripProps::default().steps(steps.get()))
    });
    act(&mut s, || steps.set(film(2)));
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("2/2"));
    act(&mut s, || steps.set(film(3)));
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("2/3"));
}

#[test]
fn action_filmstrip_renders_screens_only_for_frames_near_the_view() {
    let mut s = mount_sized(900, 700, move || {
        let screen = Screen::new(|| gui::div().named("film-screen").size(pct(100.0)).into_element());
        let steps: Vec<FilmstripStep> = film(200)
            .into_iter()
            .map(|f| FilmstripStep {
                screen: Some(screen.clone()),
                ..f
            })
            .collect();
        action_filmstrip(ActionFilmstripProps::default().steps(steps))
    });
    let at_mount = count(&s, "film-screen");
    assert!(
        at_mount < 40,
        "a 200-step run mounts the stage and the frames in view, not 200 screens: {at_mount}"
    );
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Home);
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("1/200"));
    assert!(count(&s, "film-screen") < 40, "still only the frames near the view");
    let caption_frame = bounds(&s, "action-filmstrip-current").expect("the current frame in the strip");
    let strip = bounds(&s, "action-filmstrip-strip").expect("the strip");
    assert!(
        caption_frame.x >= strip.x - 1.0 && caption_frame.x + caption_frame.width <= strip.x + strip.width + 1.0,
        "the current frame is scrolled into view"
    );
}

#[test]
fn action_filmstrip_names_a_failed_step_and_shows_its_error() {
    let mut s = mount_sized(900, 700, || {
        let mut steps = film(2);
        if let Some(last) = steps.last_mut() {
            last.status = StepStatus::Failed;
            last.error = Some("The option was not in the list.".to_owned());
        }
        action_filmstrip(
            ActionFilmstripProps::default()
                .steps(steps)
                .layout(FilmstripLayout::Strip),
        )
    });
    assert!(!has(&s, "action-filmstrip-stage"), "the strip layout has no stage");
    assert_eq!(
        text_in(&s, "action-filmstrip-error").as_deref(),
        Some("The option was not in the list.")
    );
    let labels = with_role(&mut s, "ListBoxOption");
    assert_eq!(
        labels.last().and_then(|f| f.label.clone()).as_deref(),
        Some("Step 2, Click item 2, failed")
    );
}

#[test]
fn action_filmstrip_with_no_steps_says_so() {
    let s = mount(|| action_filmstrip(ActionFilmstripProps::default()));
    assert!(has(&s, "action-filmstrip-empty"));
    assert!(!has(&s, "action-filmstrip-strip"));
}

#[test]
fn action_filmstrip_scrubs_by_dragging_across_the_strip() {
    let mut s = mount_sized(900, 700, || {
        action_filmstrip(ActionFilmstripProps::default().steps(film(5))).default_index(0)
    });
    let strip = bounds(&s, "action-filmstrip-strip").expect("strip");
    let y = strip.y + strip.height / 2.0;
    s.drag((strip.x + 2.0, y), (strip.x + strip.width - 2.0, y));
    ok(s.settle());
    assert_eq!(text_in(&s, "action-filmstrip-count").as_deref(), Some("5/5"));
}

// --- parallel tabs -----------------------------------------------------------------------------------------------

fn four_tabs() -> Vec<ParallelTab> {
    vec![
        ParallelTab {
            result: Some("$118.00 in stock".to_owned()),
            ..ParallelTab::new("a", "Northtrail", "https://northtrail.example/p", TabStatus::Done)
        },
        ParallelTab {
            progress: Some(0.5),
            activity: Some("Checking stock".to_owned()),
            ..ParallelTab::new("b", "Switchyard", "https://switchyard.example/", TabStatus::Running)
        },
        ParallelTab {
            activity: Some("Member price needs a sign-in".to_owned()),
            ..ParallelTab::new("c", "Ridgepost", "https://ridgepost.example/", TabStatus::Waiting)
        },
        ParallelTab {
            error: Some("Not carried in 10.5".to_owned()),
            ..ParallelTab::new("d", "Pace & Co", "https://paceandco.example/", TabStatus::Failed)
        },
    ]
}

#[test]
fn parallel_tabs_names_each_tile_by_title_and_status_word() {
    let mut s = mount_sized(900, 900, || {
        parallel_tabs(ParallelTabsProps::default().tabs(four_tabs()))
    });
    let names: Vec<String> = with_role(&mut s, "Button")
        .into_iter()
        .filter_map(|b| b.label)
        .collect();
    for want in [
        "Northtrail, Done",
        "Switchyard, Working",
        "Ridgepost, Needs you",
        "Pace & Co, Failed",
    ] {
        assert!(names.iter().any(|n| n == want), "{want} in {names:?}");
    }
    assert!(shows(&s, "Needs you") && shows(&s, "Failed") && shows(&s, "Done"));
    assert_eq!(count(&s, "parallel-tabs-count"), 4);
}

#[test]
fn parallel_tabs_opens_a_tile_large_with_the_others_as_chips_and_escape_returns() {
    let opened: Log<Option<String>> = Rc::default();
    let heard = opened.clone();
    let mut s = mount_sized(900, 900, move || {
        parallel_tabs(ParallelTabsProps::default().tabs(four_tabs()))
            .on_focused_change(move |id| heard.borrow_mut().push(id))
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "parallel-tabs-expanded"));
    assert!(!has(&s, "parallel-tabs-grid"));
    assert_eq!(count(&s, "parallel-tabs-chip"), 3);
    assert!(shows(&s, "Not carried in 10.5"), "the fourth tile is open");
    press(&mut s, NamedKey::Escape);
    assert!(has(&s, "parallel-tabs-grid"));
    assert_eq!(*opened.borrow(), [Some("d".to_owned()), None]);
}

#[test]
fn parallel_tabs_take_over_and_retry_report_their_tab_once() {
    let heard: Log<(&'static str, String)> = Rc::default();
    let (h1, h2) = (heard.clone(), heard.clone());
    let mut s = mount_sized(900, 900, move || {
        let (h1, h2) = (h1.clone(), h2.clone());
        parallel_tabs(
            ParallelTabsProps::default()
                .tabs(four_tabs())
                .on_take_over(move |id| h1.borrow_mut().push(("take", id)))
                .on_retry(move |id| h2.borrow_mut().push(("retry", id))),
        )
    });
    click(&mut s, "parallel-tabs-take-over");
    click(&mut s, "parallel-tabs-retry");
    assert_eq!(*heard.borrow(), [("take", "c".to_owned()), ("retry", "d".to_owned())]);
}

#[test]
fn parallel_tabs_a_double_press_reports_once_until_the_tab_moves_on() {
    let heard: Log<(&'static str, String)> = Rc::default();
    let (h1, h2) = (heard.clone(), heard.clone());
    let (mut s, tabs) = rig(900, 900, four_tabs(), move |tabs| {
        let (h1, h2) = (h1.clone(), h2.clone());
        parallel_tabs(move || {
            let (h1, h2) = (h1.clone(), h2.clone());
            ParallelTabsProps::default()
                .tabs(tabs.get())
                .on_take_over(move |id| h1.borrow_mut().push(("take", id)))
                .on_retry(move |id| h2.borrow_mut().push(("retry", id)))
        })
    });
    click(&mut s, "parallel-tabs-take-over");
    click(&mut s, "parallel-tabs-take-over");
    click(&mut s, "parallel-tabs-retry");
    click(&mut s, "parallel-tabs-retry");
    assert_eq!(*heard.borrow(), [("take", "c".to_owned()), ("retry", "d".to_owned())]);
    let set = |status: TabStatus| {
        tabs.update(|t| {
            if let Some(t) = t.iter_mut().find(|t| t.id == "d") {
                t.status = status;
            }
        });
    };
    act(&mut s, || set(TabStatus::Running));
    act(&mut s, || set(TabStatus::Failed));
    click(&mut s, "parallel-tabs-retry");
    assert_eq!(heard.borrow().len(), 3, "the tab failed again: one more retry");
}

#[test]
fn parallel_tabs_keep_their_places_and_use_three_columns_for_five() {
    let (mut s, tabs) = rig(1200, 900, four_tabs(), |tabs| {
        parallel_tabs(move || ParallelTabsProps::default().tabs(tabs.get()))
    });
    let first = bounds(&s, "parallel-tabs-tile").expect("tile");
    act(&mut s, || {
        tabs.update(|t| {
            t.push(ParallelTab::new(
                "e",
                "Fifth",
                "https://fifth.example/",
                TabStatus::Queued,
            ));
            if let Some(b) = t.get_mut(1) {
                b.status = TabStatus::Done;
            }
        });
    });
    let tiles: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("parallel-tabs-tile"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    assert_eq!(tiles.len(), 5);
    assert!(
        tiles.get(3).is_some_and(|t| (t.x - first.x).abs() < 1.0),
        "the fourth wraps under the first"
    );
    assert!(tiles.get(2).is_some_and(|t| t.y == first.y), "three across");
    assert_eq!(tab_columns(5, None), 3);
    assert_eq!(tab_columns(5, Some(4)), 4);
    assert_eq!(tab_columns(5, Some(7)), 3);
}

// --- form fill review --------------------------------------------------------------------------------------------

fn expense() -> Vec<FilledField> {
    vec![
        FilledField {
            source: Some(FieldSource {
                kind: SourceKind::Email,
                label: "Receipt email".to_owned(),
                quote: Some("Thanks for shopping at Northtrail Running.".to_owned()),
                highlight: Some("Northtrail Running".to_owned()),
            }),
            ..FilledField::new("merchant", "Merchant", "Northtrail Running")
        },
        FilledField {
            confidence: Some(Confidence::Low),
            note: Some("Two categories could fit.".to_owned()),
            ..FilledField::new("category", "Category", "Wellness")
        },
        FilledField {
            confidence: Some(Confidence::Low),
            mono: true,
            ..FilledField::new("code", "Project code", "WS-118")
        },
        FilledField {
            secret: true,
            ..FilledField::new("card", "Card number", "4111 1111 1111 4417")
        },
    ]
}

#[test]
fn form_fill_review_blocks_submit_until_each_guess_is_checked_or_edited() {
    let sent: Log<Vec<(String, String)>> = Rc::default();
    let heard = sent.clone();
    let mut s = mount_sized(1000, 800, move || {
        form_fill_review(
            FormFillReviewProps::default()
                .fields(expense())
                .on_submit(move |v| heard.borrow_mut().push(v)),
        )
    });
    assert_eq!(text_in(&s, "form-fill-review-to-check").as_deref(), Some("2 to check"));
    assert_eq!(
        text_in(&s, "form-fill-review-hint").as_deref(),
        Some("Check 2 fields before submitting.")
    );
    click(&mut s, "form-fill-review-submit");
    assert!(sent.borrow().is_empty(), "two guesses unchecked");
    click(&mut s, "form-fill-review-check");
    assert_eq!(text_in(&s, "form-fill-review-to-check").as_deref(), Some("1 to check"));
    // Edit the project code: an edit counts as reviewed, and the old value is struck through.
    let values: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("form-fill-review-value"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    let code = *values.get(2).expect("the code's value");
    s.click(code.x + 4.0, code.y + code.height / 2.0);
    ok(s.settle());
    assert!(has(&s, "form-fill-review-input"));
    press(&mut s, NamedKey::End);
    type_text(&mut s, "9");
    press(&mut s, NamedKey::Enter);
    assert!(!has(&s, "form-fill-review-input"));
    assert!(shows(&s, "WS-1189"));
    assert_eq!(text_in(&s, "form-fill-review-was").as_deref(), Some("WS-118"));
    click(&mut s, "form-fill-review-submit");
    click(&mut s, "form-fill-review-submit");
    let got = sent.borrow();
    assert_eq!(got.len(), 1, "one submit until the status changes");
    let card = got.first().and_then(|v| v.iter().find(|(id, _)| id == "card").cloned());
    assert_eq!(card.map(|(_, v)| v).as_deref(), Some("4111 1111 1111 4417"));
    let code = got.first().and_then(|v| v.iter().find(|(id, _)| id == "code").cloned());
    assert_eq!(code.map(|(_, v)| v).as_deref(), Some("WS-1189"));
}

#[test]
fn form_fill_review_keeps_secrets_masked_and_read_only() {
    let mut s = mount_sized(1000, 800, || {
        form_fill_review(FormFillReviewProps::default().fields(expense()))
    });
    assert!(!texts(&s).iter().any(|t| t.contains("4417")), "the secret never shows");
    let card = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref() == Some("Card number, hidden, read only"))
        .expect("the card's value");
    assert!(card.disabled);
}

#[test]
fn form_fill_review_escape_cancels_an_edit_and_a_source_shows_its_passage() {
    let changes: Log<(String, String)> = Rc::default();
    let heard = changes.clone();
    let mut s = mount_sized(1000, 800, move || {
        form_fill_review(
            FormFillReviewProps::default()
                .fields(expense())
                .on_value_change(move |id, v| heard.borrow_mut().push((id, v))),
        )
    });
    click(&mut s, "form-fill-review-value");
    type_text(&mut s, "x");
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "form-fill-review-input"));
    assert!(changes.borrow().is_empty());
    assert!(shows(&s, "Northtrail Running"));
    click(&mut s, "form-fill-review-source-toggle");
    assert_eq!(
        text_in(&s, "form-fill-review-source").as_deref(),
        Some("Thanks for shopping at Northtrail Running.")
    );
}

#[test]
fn form_fill_review_lifts_the_one_submit_guard_when_the_site_rejects() {
    let sent: Log<()> = Rc::default();
    let heard = sent.clone();
    let (mut s, status) = rig(1000, 800, ReviewStatus::Review, move |status| {
        let heard = heard.clone();
        form_fill_review(move || {
            let heard = heard.clone();
            FormFillReviewProps::default()
                .fields(vec![FilledField::new("a", "Name", "Ada")])
                .status(status.get())
                .error(Some("The amount is over the limit.".to_owned()))
                .on_submit(move |_| heard.borrow_mut().push(()))
        })
    });
    click(&mut s, "form-fill-review-submit");
    act(&mut s, || status.set(ReviewStatus::Submitting));
    click(&mut s, "form-fill-review-submit");
    assert_eq!(sent.borrow().len(), 1);
    act(&mut s, || status.set(ReviewStatus::Error));
    assert!(shows(&s, "The amount is over the limit."));
    act(&mut s, || status.set(ReviewStatus::Review));
    click(&mut s, "form-fill-review-submit");
    assert_eq!(sent.borrow().len(), 2);
}

/// The fields and status a form test drives.
type FormState = Signal<(Vec<FilledField>, ReviewStatus)>;

/// A review over `fields` the test changes, with the status it sets, and what submit sent.
fn form_rig(fields: Vec<FilledField>, status: ReviewStatus) -> (gui::Scenario, FormState, Log<Vec<(String, String)>>) {
    let sent: Log<Vec<(String, String)>> = Rc::default();
    let heard = sent.clone();
    let (s, state) = rig(1000, 800, (fields, status), move |state| {
        let heard = heard.clone();
        form_fill_review(move || {
            let heard = heard.clone();
            let (fields, status) = state.get();
            FormFillReviewProps::default()
                .fields(fields)
                .status(status)
                .on_submit(move |v| heard.borrow_mut().push(v))
        })
    });
    (s, state, sent)
}

/// Open the editor on the value at `index`, type `extra` at its end and save.
fn edit_value(s: &mut gui::Scenario, index: usize, extra: &str) {
    let at = *s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("form-fill-review-value"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect::<Vec<_>>()
        .get(index)
        .expect("the value");
    s.click(at.x + 4.0, at.y + at.height / 2.0);
    ok(s.settle());
    press(s, NamedKey::End);
    type_text(s, extra);
    press(s, NamedKey::Enter);
}

fn sent_value(sent: &Log<Vec<(String, String)>>, id: &str) -> Option<String> {
    sent.borrow()
        .last()
        .and_then(|v| v.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone()))
}

#[test]
fn form_fill_review_a_check_does_not_carry_over_to_a_new_value() {
    let amount = FilledField {
        confidence: Some(Confidence::Low),
        ..FilledField::new("amount", "Amount", "42.00")
    };
    let (mut s, state, sent) = form_rig(vec![amount], ReviewStatus::Review);
    click(&mut s, "form-fill-review-check");
    assert_ne!(text_in(&s, "form-fill-review-to-check").as_deref(), Some("1 to check"));
    act(&mut s, || {
        state.update(|(f, _)| {
            if let Some(f) = f.first_mut() {
                f.value = "4200.00".to_owned();
            }
        });
    });
    assert_eq!(
        text_in(&s, "form-fill-review-to-check").as_deref(),
        Some("1 to check"),
        "the agent's new value is not the one you checked"
    );
    click(&mut s, "form-fill-review-submit");
    assert!(sent.borrow().is_empty(), "the new value is not sent unreviewed");
}

#[test]
fn form_fill_review_an_edit_gives_way_to_a_later_agent_value() {
    let (mut s, state, sent) = form_rig(vec![FilledField::new("name", "Name", "Ada")], ReviewStatus::Review);
    edit_value(&mut s, 0, "x");
    assert!(shows(&s, "Adax"));
    act(&mut s, || {
        state.update(|(f, _)| {
            if let Some(f) = f.first_mut() {
                f.value = "Grace".to_owned();
            }
        });
    });
    assert!(shows(&s, "Grace"), "the agent's later value shows");
    assert!(!has(&s, "form-fill-review-was"), "no stale edit over it");
    click(&mut s, "form-fill-review-submit");
    assert_eq!(sent_value(&sent, "name").as_deref(), Some("Grace"));
}

#[test]
fn form_fill_review_never_shows_a_secret_in_the_struck_value_or_its_source() {
    let (mut s, state, _) = form_rig(vec![FilledField::new("pin", "PIN", "1234")], ReviewStatus::Review);
    edit_value(&mut s, 0, "5");
    act(&mut s, || {
        state.update(|(f, _)| {
            if let Some(f) = f.first_mut() {
                f.value = "hunter2".to_owned();
                f.secret = true;
            }
        });
    });
    assert!(
        !texts(&s).iter().any(|t| t.contains("hunter2") || t.contains("12345")),
        "a field that turns secret shows neither its value nor the edit"
    );

    let pin = FilledField {
        secret: true,
        source: Some(FieldSource {
            kind: SourceKind::Email,
            label: "Bank email".to_owned(),
            quote: Some("Your new PIN is 4417.".to_owned()),
            highlight: Some("4417".to_owned()),
        }),
        ..FilledField::new("pin", "PIN", "4417")
    };
    let (mut s, _, _) = form_rig(vec![pin], ReviewStatus::Review);
    if has(&s, "form-fill-review-source-toggle") {
        click(&mut s, "form-fill-review-source-toggle");
    }
    assert!(
        !texts(&s).iter().any(|t| t.contains("4417")),
        "a secret's source passage stays hidden"
    );
}

#[test]
fn form_fill_review_submits_again_once_the_rejected_fields_are_fixed() {
    let date = FilledField {
        status: FieldStatus::Error,
        error: Some("The date is in the future.".to_owned()),
        ..FilledField::new("date", "Date", "2031-10-28")
    };
    let (mut s, _, sent) = form_rig(vec![FilledField::new("name", "Name", "Ada"), date], ReviewStatus::Error);
    assert_eq!(
        text_in(&s, "form-fill-review-hint").as_deref(),
        Some("Fix 1 field the site rejected.")
    );
    click(&mut s, "form-fill-review-submit");
    assert!(sent.borrow().is_empty(), "the rejected date is unchanged");
    edit_value(&mut s, 1, "1");
    click(&mut s, "form-fill-review-submit");
    click(&mut s, "form-fill-review-submit");
    assert_eq!(sent.borrow().len(), 1, "submits once more");
    assert_eq!(sent_value(&sent, "date").as_deref(), Some("2031-10-281"));
}

#[test]
fn form_fill_review_closes_the_editor_once_the_form_is_on_its_way() {
    let (mut s, state, _) = form_rig(vec![FilledField::new("name", "Name", "Ada")], ReviewStatus::Review);
    click(&mut s, "form-fill-review-value");
    assert!(has(&s, "form-fill-review-input"));
    act(&mut s, || state.update(|(_, st)| *st = ReviewStatus::Submitting));
    assert!(!has(&s, "form-fill-review-input"), "no edit that would never be sent");
}

#[test]
fn form_fill_review_an_open_editor_closes_when_the_agent_rewrites_or_hides_its_field() {
    for to_secret in [false, true] {
        let (mut s, state, sent) = form_rig(vec![FilledField::new("name", "Name", "Ada")], ReviewStatus::Review);
        click(&mut s, "form-fill-review-value");
        assert!(has(&s, "form-fill-review-input"));
        type_text(&mut s, "zz");
        act(&mut s, || {
            state.update(|(f, _)| {
                if let Some(f) = f.first_mut() {
                    f.value = "Grace".to_owned();
                    f.secret = to_secret;
                }
            });
        });
        assert!(
            !has(&s, "form-fill-review-input"),
            "the draft was of the old value (secret: {to_secret})"
        );
        assert!(!texts(&s).iter().any(|t| t.contains("zz")), "the draft is gone");
        click(&mut s, "form-fill-review-submit");
        assert_eq!(sent_value(&sent, "name").as_deref(), Some("Grace"));
    }
}

#[test]
fn form_fill_review_the_editor_opens_on_the_saved_edit() {
    let (mut s, _, sent) = form_rig(vec![FilledField::new("name", "Name", "Ada")], ReviewStatus::Review);
    edit_value(&mut s, 0, "x");
    edit_value(&mut s, 0, "y");
    click(&mut s, "form-fill-review-submit");
    assert_eq!(
        sent_value(&sent, "name").as_deref(),
        Some("Adaxy"),
        "the second edit starts from the first"
    );
}

// --- sensitive action gate ---------------------------------------------------------------------------------------

fn gate_rig(props: SensitiveActionGateProps) -> (gui::Scenario, Log<&'static str>) {
    let heard: Log<&'static str> = Rc::default();
    let h = heard.clone();
    let s = mount_sized(800, 700, move || {
        let (h1, h2) = (h.clone(), h.clone());
        sensitive_action_gate(
            props
                .clone()
                .on_confirm(move || h1.borrow_mut().push("confirm"))
                .on_deny(move || h2.borrow_mut().push("deny")),
        )
    });
    (s, heard)
}

fn hold_down(s: &mut gui::Scenario) -> (f32, f32) {
    let b = bounds(s, "sensitive-action-gate-confirm").expect("confirm");
    let (x, y) = (b.x + b.width / 2.0, b.y + b.height / 2.0);
    drop(s.send(gui::window::Input::PointerMoved { x, y }));
    drop(s.send(gui::window::Input::MouseDown { x, y }));
    ok(s.settle());
    (x, y)
}

fn let_go(s: &mut gui::Scenario, (x, y): (f32, f32)) {
    drop(s.send(gui::window::Input::MouseUp { x, y }));
    ok(s.settle());
}

#[test]
fn sensitive_action_gate_pays_only_after_a_full_hold() {
    let (mut s, heard) = gate_rig(SensitiveActionGateProps::default().title("Pay $12.00".to_owned()));
    let at = hold_down(&mut s);
    step(&mut s, 600);
    let_go(&mut s, at);
    step(&mut s, 1_000);
    assert!(heard.borrow().is_empty(), "let go early: nothing");
    let at = hold_down(&mut s);
    step(&mut s, HOLD_MS - 10);
    assert!(heard.borrow().is_empty());
    step(&mut s, 20);
    assert_eq!(*heard.borrow(), ["confirm"]);
    let_go(&mut s, at);
    click(&mut s, "sensitive-action-gate-confirm");
    assert_eq!(heard.borrow().len(), 1, "answered once");
    let confirm = with_role(&mut s, "Button")
        .into_iter()
        .find(|b| b.label.as_deref().is_some_and(|l| l.starts_with("Hold to pay")));
    assert_eq!(
        confirm.and_then(|b| b.label).as_deref(),
        Some("Hold to pay: press and hold for 1.2 seconds")
    );
}

/// Hold Enter on the focused confirm for `ms`: the first key-down, then the platform's auto-repeat after its initial
/// delay (gui reports no key release, only the repeats).
fn hold_enter(s: &mut gui::Scenario, ms: u64) {
    press(s, NamedKey::Enter);
    step(s, 300);
    for _ in (300..ms).step_by(40) {
        press(s, NamedKey::Enter);
        step(s, 40);
    }
}

#[test]
fn sensitive_action_gate_keyboard_confirms_only_while_the_key_is_held() {
    let (mut s, heard) = gate_rig(SensitiveActionGateProps::default().title("Pay $12.00".to_owned()));
    let at = hold_down(&mut s);
    let_go(&mut s, at);
    assert!(heard.borrow().is_empty(), "a click does not pay");
    press(&mut s, NamedKey::Enter);
    step(&mut s, 3_000);
    assert!(heard.borrow().is_empty(), "a tap of Enter, nothing held, does not pay");
    hold_enter(&mut s, 600);
    step(&mut s, 3_000);
    assert!(heard.borrow().is_empty(), "let go of Enter early: nothing");
    hold_enter(&mut s, HOLD_MS + 200);
    assert_eq!(*heard.borrow(), ["confirm"], "held through the hold: pays once");
}

#[test]
fn sensitive_action_gate_refuses_an_answer_past_its_deadline_before_the_tick() {
    let heard: Log<&'static str> = Rc::default();
    let h = heard.clone();
    let mut s = mount_sized(800, 700, move || {
        let h = h.clone();
        let at = gui::clock::wall_time() + std::time::Duration::from_millis(1_500);
        sensitive_action_gate(
            SensitiveActionGateProps::default()
                .kind(GateKind::Send)
                .title("Send".to_owned())
                .expires_at(Some(at))
                .on_confirm(move || h.borrow_mut().push("confirm")),
        )
    });
    step(&mut s, 1_900);
    if has(&s, "sensitive-action-gate-confirm") {
        click(&mut s, "sensitive-action-gate-confirm");
    }
    assert!(heard.borrow().is_empty(), "past the deadline nothing is sent");
    assert_eq!(
        text_in(&s, "sensitive-action-gate-line").as_deref(),
        Some("Timed out: Send")
    );
}

#[test]
fn sensitive_action_gate_retry_reports_once_per_failure() {
    let retried: Log<()> = Rc::default();
    let h = retried.clone();
    let (mut s, status) = rig(800, 700, GateStatus::Error, move |status| {
        let h = h.clone();
        sensitive_action_gate(move || {
            let h = h.clone();
            SensitiveActionGateProps::default()
                .title("Pay $12.00".to_owned())
                .status(status.get())
                .on_retry(move || h.borrow_mut().push(()))
        })
    });
    click(&mut s, "sensitive-action-gate-retry");
    click(&mut s, "sensitive-action-gate-retry");
    assert_eq!(retried.borrow().len(), 1, "a double press retries once");
    act(&mut s, || status.set(GateStatus::Confirming));
    act(&mut s, || status.set(GateStatus::Error));
    click(&mut s, "sensitive-action-gate-retry");
    assert_eq!(retried.borrow().len(), 2, "a new failure can be retried");
}

#[test]
fn sensitive_action_gate_sends_on_a_click_but_a_lookalike_site_forces_a_hold() {
    let props = SensitiveActionGateProps::default()
        .kind(GateKind::Send)
        .title("Send the message".to_owned())
        .url(Some("https://mail.example/compose".to_owned()))
        .expected_host(Some("mail.example".to_owned()));
    let (mut s, heard) = gate_rig(props.clone());
    assert_eq!(
        text_in(&s, "sensitive-action-gate-check").as_deref(),
        Some("Site from your task")
    );
    click(&mut s, "sensitive-action-gate-confirm");
    assert_eq!(*heard.borrow(), ["confirm"]);

    let (mut s, heard) = gate_rig(props.url(Some("https://mail-example.test/compose".to_owned())));
    assert_eq!(
        text_in(&s, "sensitive-action-gate-check").as_deref(),
        Some("Not mail.example, the site from your task")
    );
    click(&mut s, "sensitive-action-gate-confirm");
    assert!(heard.borrow().is_empty(), "a click is not enough on a lookalike");
}

#[test]
fn sensitive_action_gate_times_out_by_its_deadline_and_collapses_to_one_line() {
    let heard: Log<&'static str> = Rc::default();
    let h = heard.clone();
    let mut s = mount_sized(800, 700, move || {
        let h = h.clone();
        let at = gui::clock::wall_time() + std::time::Duration::from_secs(40);
        sensitive_action_gate(
            SensitiveActionGateProps::default()
                .kind(GateKind::Send)
                .title("Send".to_owned())
                .expires_at(Some(at))
                .on_confirm(move || h.borrow_mut().push("confirm")),
        )
    });
    assert_eq!(
        text_in(&s, "sensitive-action-gate-countdown").as_deref(),
        Some("0:40 left")
    );
    step(&mut s, 15_000);
    assert_eq!(
        text_in(&s, "sensitive-action-gate-countdown").as_deref(),
        Some("0:25 left")
    );
    step(&mut s, 26_000);
    assert!(!has(&s, "sensitive-action-gate-confirm"));
    assert_eq!(
        text_in(&s, "sensitive-action-gate-line").as_deref(),
        Some("Timed out: Send")
    );
    assert!(heard.borrow().is_empty());
}

#[test]
fn sensitive_action_gate_answered_states_say_what_happened_and_failures_retry() {
    let retried: Log<()> = Rc::default();
    let h = retried.clone();
    let (mut s, status) = rig(800, 700, GateStatus::Approved, move |status| {
        let h = h.clone();
        sensitive_action_gate(move || {
            let h = h.clone();
            SensitiveActionGateProps::default()
                .title("Pay $12.00".to_owned())
                .target(Some("to Northtrail".to_owned()))
                .status(status.get())
                .error_text(Some("The card was declined.".to_owned()))
                .on_retry(move || h.borrow_mut().push(()))
        })
    });
    assert_eq!(
        text_in(&s, "sensitive-action-gate-line").as_deref(),
        Some("Approved: Pay $12.00 to Northtrail")
    );
    act(&mut s, || status.set(GateStatus::Error));
    assert_eq!(
        text_in(&s, "sensitive-action-gate-line").as_deref(),
        Some("Failed: Pay $12.00 to Northtrail. The card was declined.")
    );
    click(&mut s, "sensitive-action-gate-retry");
    assert_eq!(retried.borrow().len(), 1);
}

// --- sign in handoff ---------------------------------------------------------------------------------------------

#[test]
fn sign_in_handoff_relay_names_the_holder_through_each_state() {
    let heard: Log<&'static str> = Rc::default();
    let (h1, h2, h3) = (heard.clone(), heard.clone(), heard.clone());
    let (mut s, state) = rig(800, 600, HandoffState::Needed, move |state| {
        let (h1, h2, h3) = (h1.clone(), h2.clone(), h3.clone());
        sign_in_handoff(move || {
            let (h1, h2, h3) = (h1.clone(), h2.clone(), h3.clone());
            SignInHandoffProps::default()
                .state(state.get())
                .site("Ledgerly".to_owned())
                .url(Some("https://app.ledgerly.example/login".to_owned()))
                .account(Some("ada@ledgerly.example".to_owned()))
                .next_step(Some("File the receipt".to_owned()))
                .on_take_over(move || h1.borrow_mut().push("take"))
                .on_hand_back(move || h2.borrow_mut().push("back"))
                .on_skip(move || h3.borrow_mut().push("skip"))
        })
    });
    let legs = |s: &mut gui::Scenario| -> Vec<String> {
        with_role(s, "ListItem").into_iter().filter_map(|h| h.label).collect()
    };
    assert_eq!(legs(&mut s), ["Agent, holds the browser", "You, next", "Agent, next"]);
    assert_eq!(
        text_in(&s, "sign-in-handoff-title").as_deref(),
        Some("Sign in to Ledgerly to continue")
    );
    click(&mut s, "sign-in-handoff-primary");
    click(&mut s, "sign-in-handoff-primary");
    assert_eq!(*heard.borrow(), ["take"], "one answer per state");
    act(&mut s, || state.set(HandoffState::User));
    assert_eq!(legs(&mut s), ["Agent, done", "You, holds the browser", "Agent, next"]);
    click(&mut s, "sign-in-handoff-primary");
    assert_eq!(*heard.borrow(), ["take", "back"]);
    act(&mut s, || state.set(HandoffState::Done));
    assert!(!has(&s, "sign-in-handoff-primary"));
    assert_eq!(
        text_in(&s, "sign-in-handoff-title").as_deref(),
        Some("Signed in as ada@ledgerly.example")
    );
    act(&mut s, || state.set(HandoffState::Failed));
    assert_eq!(
        legs(&mut s),
        ["Agent, done", "You, holds the browser", "Agent, could not go on"]
    );
    click(&mut s, "sign-in-handoff-skip");
    assert_eq!(*heard.borrow(), ["take", "back", "skip"]);
    assert_eq!(
        text_in(&s, "sign-in-handoff-status").as_deref(),
        Some("Still not signed in")
    );
}

#[test]
fn sign_in_handoff_counts_the_wait_live() {
    let mut s = mount(|| {
        sign_in_handoff(
            SignInHandoffProps::default()
                .site("Ledgerly".to_owned())
                .url(Some("https://app.ledgerly.example/login".to_owned()))
                .waiting_since(Some(gui::clock::wall_time() - std::time::Duration::from_secs(78))),
        )
    });
    assert_eq!(text_in(&s, "sign-in-handoff-waiting").as_deref(), Some("Waiting 1:18"));
    step(&mut s, 3_000);
    assert_eq!(text_in(&s, "sign-in-handoff-waiting").as_deref(), Some("Waiting 1:21"));
    assert_eq!(relay(HandoffState::Skipped).0, [Leg::Done, Leg::Skipped, Leg::Current]);
}

// --- dom action log ----------------------------------------------------------------------------------------------

fn run_log() -> Vec<DomAction> {
    vec![
        DomAction {
            at_ms: Some(0),
            ..DomAction::navigate("n1", "https://northtrail.example/")
        },
        DomAction {
            at_ms: Some(2_000),
            selector: Some("input[name=q]".to_owned()),
            frame: Some(1),
            ..DomAction::new("a1", ActionKind::Click, Some(DomTarget::new("Search", DomRole::Field)))
        },
        DomAction {
            at_ms: Some(3_000),
            value: Some("ridge runner".to_owned()),
            ..DomAction::new("a2", ActionKind::Type, Some(DomTarget::new("Search", DomRole::Field)))
        },
        DomAction {
            at_ms: Some(60_000),
            ..DomAction::navigate("n2", "https://app.ledgerly.example/login")
        },
        DomAction {
            at_ms: Some(69_000),
            value: Some("Wellness stipend".to_owned()),
            status: DomStatus::Failed,
            error: Some("No option named that.".to_owned()),
            ..DomAction::new(
                "a3",
                ActionKind::Select,
                Some(DomTarget::new("Category", DomRole::Select)),
            )
        },
    ]
}

#[test]
fn dom_action_log_groups_actions_by_page_and_names_failures_in_words() {
    let mut s = mount_sized(900, 700, || {
        dom_action_log(DomActionLogProps::default().actions(run_log()))
    });
    assert_eq!(count(&s, "dom-action-log-page"), 2);
    assert_eq!(count(&s, "dom-action-log-action"), 3);
    assert_eq!(text_in(&s, "dom-action-log-failed").as_deref(), Some(" · 1 failed"));
    assert_eq!(
        text_in(&s, "dom-action-log-error").as_deref(),
        Some("No option named that.")
    );
    let items: Vec<String> = with_role(&mut s, "ListItem")
        .into_iter()
        .filter_map(|h| h.label)
        .collect();
    assert_eq!(
        items,
        [
            "Click Search",
            "Type \"ridge runner\" in Search",
            "Failed: Select \"Wellness stipend\" in Category (failed: No option named that.)",
        ]
    );
    assert!(shows(&s, "0:09"), "times count from the page's start");
}

#[test]
fn dom_action_log_shows_selectors_on_demand_and_frame_links_when_heard() {
    let frames: Log<(usize, String)> = Rc::default();
    let heard = frames.clone();
    let mut s = mount_sized(900, 700, move || {
        dom_action_log(
            DomActionLogProps::default()
                .actions(run_log())
                .active_id(Some("a2".to_owned()))
                .on_open_frame(move |f, id| heard.borrow_mut().push((f, id))),
        )
    });
    assert!(!has(&s, "dom-action-log-selector"));
    click(&mut s, "dom-action-log-selectors");
    assert_eq!(count(&s, "dom-action-log-selector"), 1);
    assert!(shows(&s, "input[name=q]"));
    click(&mut s, "dom-action-log-frame");
    assert_eq!(*frames.borrow(), [(1, "a1".to_owned())]);
}

#[test]
fn dom_action_log_waits_for_the_first_action_then_streams_in() {
    let (mut s, actions) = rig(900, 700, Vec::<DomAction>::new(), |actions| {
        dom_action_log(move || DomActionLogProps::default().actions(actions.get()).loading(true))
    });
    assert!(shows(&s, "Waiting for the first action…"));
    act(&mut s, || actions.set(run_log()));
    assert!(!has(&s, "dom-action-log-empty"));
    assert_eq!(count(&s, "dom-action-log-action"), 3);
}

// --- set of marks ------------------------------------------------------------------------------------------------

fn three_marks() -> Vec<Mark> {
    vec![
        Mark::new("home", "link", "Store home", [0.02, 0.02, 0.15, 0.08]),
        Mark::new("search", "textbox", "Search", [0.3, 0.02, 0.4, 0.08]),
        Mark::new("buy", "button", "Add to cart", [0.55, 0.6, 0.4, 0.1]),
    ]
}

#[test]
fn set_of_marks_numbers_each_mark_and_names_the_chosen_one() {
    let mut s = mount_sized(900, 600, || {
        set_of_marks(
            SetOfMarksProps::default()
                .marks(three_marks())
                .chosen(Some("buy".to_owned()))
                .task(Some("Add the shoe to the cart.".to_owned())),
        )
    });
    assert_eq!(count(&s, "set-of-marks-box"), 3);
    assert_eq!(count(&s, "set-of-marks-item"), 3);
    assert_eq!(count(&s, "set-of-marks-chosen"), 1);
    assert_eq!(
        text_in(&s, "set-of-marks-chose").as_deref(),
        Some("Chose 3 Add to cart")
    );
    assert!(shows(&s, "Task: Add the shoe to the cart."));
    let options = with_role(&mut s, "ListBoxOption");
    assert_eq!(
        options.iter().filter_map(|h| h.label.clone()).collect::<Vec<_>>(),
        ["Store home, link", "Search, textbox", "Add to cart, button"]
    );
}

#[test]
fn set_of_marks_moves_the_spotlight_by_key_and_chooses_once_per_press() {
    let chosen: Log<String> = Rc::default();
    let heard = chosen.clone();
    let mut s = mount_sized(900, 600, move || {
        set_of_marks(
            SetOfMarksProps::default()
                .marks(three_marks())
                .on_choose(move |id| heard.borrow_mut().push(id)),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(chosen.borrow().is_empty(), "nothing spotlit, nothing chosen");
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    press(&mut s, NamedKey::Home);
    press(&mut s, NamedKey::Escape);
    press(&mut s, NamedKey::Enter);
    assert_eq!(*chosen.borrow(), ["search", "buy"]);
}

#[test]
fn set_of_marks_hidden_marks_are_not_walked_or_chosen() {
    let chosen: Log<String> = Rc::default();
    let heard = chosen.clone();
    let mut s = mount_sized(900, 600, move || {
        set_of_marks(
            SetOfMarksProps::default()
                .marks(three_marks())
                .on_choose(move |id| heard.borrow_mut().push(id)),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Tab);
    type_text(&mut s, "m");
    assert_eq!(count(&s, "set-of-marks-box"), 0);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert!(chosen.borrow().is_empty(), "hidden marks are not chosen");
    type_text(&mut s, "m");
    press(&mut s, NamedKey::Enter);
    assert!(chosen.borrow().is_empty(), "nothing was spotlit while hidden");
}

#[test]
fn set_of_marks_m_hides_and_shows_the_boxes_and_the_switch_follows() {
    let seen: Log<bool> = Rc::default();
    let heard = seen.clone();
    let mut s = mount_sized(900, 600, move || {
        set_of_marks(SetOfMarksProps::default().marks(three_marks()))
            .on_visible_change(move |on| heard.borrow_mut().push(on))
    });
    press(&mut s, NamedKey::Tab);
    type_text(&mut s, "m");
    assert_eq!(count(&s, "set-of-marks-box"), 0);
    type_text(&mut s, "M");
    assert_eq!(count(&s, "set-of-marks-box"), 3);
    click(&mut s, "set-of-marks-toggle");
    assert_eq!(count(&s, "set-of-marks-box"), 0);
    assert_eq!(*seen.borrow(), [false, true, false]);
}

#[test]
fn set_of_marks_labeling_and_unreadable_pages_draw_no_boxes() {
    let (mut s, status) = rig(900, 600, MarksStatus::Loading, |status| {
        set_of_marks(move || SetOfMarksProps::default().marks(three_marks()).status(status.get()))
    });
    assert_eq!(count(&s, "set-of-marks-box"), 0);
    assert!(shows(&s, "Labeling the page…"));
    act(&mut s, || status.set(MarksStatus::Error));
    assert!(shows(&s, "This page could not be read"));
    act(&mut s, || status.set(MarksStatus::Ready));
    assert_eq!(count(&s, "set-of-marks-box"), 3);
    assert!(!has(&s, "set-of-marks-status"));
}
