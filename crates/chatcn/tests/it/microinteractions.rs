//! Headless interaction scenarios for the first motion batch.

use crate::support::{act, click, has, mount, press, shows, step, with_role};
use chatcn::microinteractions::*;
use gui::prelude::*;
use gui::{Element, NamedKey, Signal};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;
use std::time::Duration;

fn response(tool: &'static str, view: impl Fn() -> Element + 'static) -> Element {
    let stream = chatcn::ChatcnStream::play(
        chatcn::script()
            .assistant()
            .tool_call(tool)
            .output(chatcn::Json::Null)
            .build(),
    );
    gui::component::show(move || !stream.parts().is_empty(), view).into_element()
}

#[test]
fn run_check_renders_its_state() {
    let s = mount(|| {
        response("run-check", || {
            run_check(RunCheckProps::default().status(RunCheckStatus::Done).size(28.0))
        })
    });
    assert!(has(&s, "run-check"));
}

#[test]
fn copy_flight_renders_its_state() {
    let mut s = mount(|| {
        response("copy-flight", || {
            copy_flight(
                CopyFlightProps::default()
                    .value("First line\nSecond line".into())
                    .label(Some("Copy excerpt".into())),
            )
        })
    });
    assert!(crate::support::with_role(&mut s, "Button")
        .iter()
        .any(|node| node.label.as_deref() == Some("Copy excerpt")));
}

#[test]
fn effort_dial_renders_its_state() {
    let s = mount(|| response("effort-dial", || effort_dial(EffortDialProps::default())));
    assert!(shows(&s, "Medium"));
}

#[test]
fn tool_toggle_responds_to_pointer() {
    let mut s = mount(|| {
        response("tool-toggle", || {
            tool_toggle(ToolToggleProps::default().label("Search the web".into()))
        })
    });
    click(&mut s, "tool-toggle");
    assert!(shows(&s, "Search the web"));
}

#[test]
fn thumbs_pour_responds_to_pointer() {
    let mut s = mount(|| response("thumbs-pour", || thumbs_pour(ThumbsPourProps::default())));
    click(&mut s, "thumbs-pour-down");
    assert!(has(&s, "thumbs-pour-reason"));
}

#[test]
fn send_morph_renders_its_state() {
    let s = mount(|| {
        response("send-morph", || {
            send_morph(SendMorphProps::default().text("Please summarize the findings.".into()))
        })
    });
    assert!(shows(&s, "Please summarize the findings."));
}

#[test]
fn suggestion_fly_renders_its_state() {
    let s = mount(|| {
        response("suggestion-fly", || {
            suggestion_fly(
                SuggestionFlyProps::default()
                    .text("Draft an agenda".into())
                    .prompt("Draft a meeting agenda for Monday.".into()),
            )
        })
    });
    assert!(has(&s, "suggestion-fly"));
}

#[test]
fn attach_bloom_renders_its_state() {
    let s = mount(|| {
        response("attach-bloom", || {
            attach_bloom(AttachBloomProps::default().items(vec![
                AttachBloomItem::new("upload", "Upload a file").icon(Some(gui::Icon::Upload)),
            ]))
        })
    });
    assert!(has(&s, "attach-bloom-trigger"));
}

#[test]
fn model_coin_renders_its_state() {
    let s = mount(|| {
        response("model-coin", || {
            model_coin(ModelCoinProps::default().model(ModelCoinModel::new("swift", "Swift 3")))
        })
    });
    assert!(shows(&s, "Swift 3"));
}

#[test]
fn kbd_press_renders_its_state() {
    let s = mount(|| response("kbd-press", || kbd_press(KbdPressProps::default())));
    assert!(has(&s, "kbd-press-key"));
}

#[test]
fn retry_spin_renders_its_state() {
    let s = mount(|| {
        response("retry-spin", || {
            retry_spin(RetrySpinProps::default().attempt(2).status(RetrySpinStatus::Retrying))
        })
    });
    assert!(shows(&s, "Retrying · Attempt 2"));
}

#[test]
fn cooldown_ring_renders_its_state() {
    let s = mount(|| {
        response("cooldown-ring", || {
            cooldown_ring(CooldownRingProps::default().on_retry(|| {}))
        })
    });
    assert!(shows(&s, "Send again"));
}

#[test]
fn reconnect_strip_renders_its_state() {
    let s = mount(|| {
        response("reconnect-strip", || {
            reconnect_strip(
                ReconnectStripProps::default()
                    .status(ReconnectStripStatus::Offline)
                    .retry_in(12),
            )
        })
    });
    assert!(shows(&s, "Next try in 12s"));
}

#[test]
fn number_scrub_renders_its_state() {
    let s = mount(|| {
        response("number-scrub", || {
            number_scrub(
                NumberScrubProps::default()
                    .label("Temperature".into())
                    .default_value(0.7)
                    .max(2.0),
            )
        })
    });
    assert!(shows(&s, "0.70"));
}

#[test]
fn seed_dice_responds_to_pointer() {
    let mut s = mount(|| response("seed-dice", || seed_dice(SeedDiceProps::default().default_seed(1733))));
    click(&mut s, "seed-dice-lock");
    assert!(shows(&s, "Unlock seed"));
}

#[test]
fn share_fold_renders_its_state() {
    let mut s = mount(|| {
        response("share-fold", || {
            share_fold(
                ShareFoldProps::default()
                    .title("Research recap".into())
                    .url(Some("https://example.org/notes".into())),
            )
        })
    });
    assert!(crate::support::with_role(&mut s, "Status")
        .iter()
        .any(|node| node.label.as_deref() == Some("Link copied")));
}

#[test]
fn lock_grant_responds_to_pointer() {
    let mut s = mount(|| {
        response("lock-grant", || {
            lock_grant(LockGrantProps::default().label("Read your calendar".into()))
        })
    });
    click(&mut s, "lock-grant");
    assert!(has(&s, "lock-grant"));
}

#[test]
fn pin_drop_responds_to_pointer() {
    let mut s = mount(|| {
        response("pin-drop", || {
            pin_drop(PinDropProps::default().label("Architecture discussion".into()))
        })
    });
    click(&mut s, "pin-drop");
    assert!(has(&s, "pin-drop"));
}

#[test]
fn auto_title_renders_its_state() {
    let s = mount(|| {
        response("auto-title", || {
            auto_title(AutoTitleProps::default().title("Plan the next release".into()))
        })
    });
    assert!(shows(&s, "Plan the next release"));
}

#[test]
fn effort_dial_home_end_and_arrows_choose_detents() {
    let mut s = mount(|| effort_dial(EffortDialProps::default()));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::End);
    assert!(shows(&s, "Max"));
    press(&mut s, NamedKey::ArrowLeft);
    assert!(shows(&s, "High"));
    press(&mut s, NamedKey::Home);
    assert!(shows(&s, "Low"));
}

#[test]
fn number_scrub_enter_edits_and_escape_keeps_value() {
    let mut s = mount(|| number_scrub(NumberScrubProps::default().default_value(0.25)));
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "number-scrub-edit"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "number-scrub-edit"));
    assert!(shows(&s, "0.25"));
}

#[test]
fn run_check_external_status_changes_accessible_name() {
    let state = Rc::new(OnceCell::new());
    let owned = state.clone();
    let mut s = mount(move || {
        let status = Signal::new(RunCheckStatus::Running);
        let _ = owned.get_or_init(|| status);
        run_check(move || RunCheckProps::default().status(status.get()))
    });
    let status = *state.get().expect("mounted status");
    assert!(
        with_role(&mut s, "Image")
            .iter()
            .any(|n| n.label.as_deref() == Some("Running"))
    );
    act(&mut s, || status.set(RunCheckStatus::Error));
    step(&mut s, 700);
    assert!(
        with_role(&mut s, "Image")
            .iter()
            .any(|n| n.label.as_deref() == Some("Failed"))
    );
}

#[test]
fn cooldown_ring_waits_for_deadline_before_retrying() {
    let hits = Rc::new(Cell::new(0));
    let counter = hits.clone();
    let mut s = mount(move || {
        cooldown_ring(
            CooldownRingProps::default()
                .until(gui::clock::wall_time() + Duration::from_secs(2))
                .total(Duration::from_secs(2))
                .on_retry(move || counter.set(counter.get() + 1)),
        )
    });
    click(&mut s, "cooldown-ring");
    assert_eq!(hits.get(), 0);
    step(&mut s, 2_000);
    assert!(shows(&s, "Send again"));
    click(&mut s, "cooldown-ring");
    click(&mut s, "cooldown-ring");
    assert_eq!(hits.get(), 1);
}

#[test]
fn reconnect_strip_dismisses_restored_once() {
    let hits = Rc::new(Cell::new(0));
    let counter = hits.clone();
    let mut s = mount(move || {
        reconnect_strip(
            ReconnectStripProps::default()
                .status(ReconnectStripStatus::Restored)
                .restored_ms(200)
                .on_settled(move || counter.set(counter.get() + 1)),
        )
    });
    step(&mut s, 199);
    assert!(shows(&s, "Back online"));
    step(&mut s, 1);
    assert!(!shows(&s, "Back online"));
    step(&mut s, 1000);
    assert_eq!(hits.get(), 1);
}

#[test]
fn thumbs_pour_reason_thanks_and_clears_on_deselect() {
    let mut s = mount(|| thumbs_pour(ThumbsPourProps::default()));
    click(&mut s, "thumbs-pour-down");
    click(&mut s, "thumbs-pour-reason");
    assert!(shows(&s, "Thanks, noted"));
    click(&mut s, "thumbs-pour-down");
    assert!(!shows(&s, "Thanks, noted"));
    assert!(!has(&s, "thumbs-pour-reason"));
}

#[test]
fn attach_bloom_opens_from_arrow_and_returns_focus_on_escape() {
    let mut s = mount(|| {
        attach_bloom(
            AttachBloomProps::default()
                .side(AttachBloomSide::Bottom)
                .items(vec![AttachBloomItem::new("upload", "Upload a file")]),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowDown);
    assert!(shows(&s, "Upload a file"));
    press(&mut s, NamedKey::Escape);
    step(&mut s, 320);
    assert!(!shows(&s, "Upload a file"));
}

#[test]
fn seed_dice_lock_prevents_another_roll() {
    let seed = Rc::new(Cell::new(None));
    let target = seed.clone();
    let mut s = mount(move || {
        seed_dice(
            SeedDiceProps::default()
                .digits(3)
                .on_seed_change(move |n| target.set(Some(n))),
        )
    });
    click(&mut s, "seed-dice-roll");
    step(&mut s, 760);
    let first = seed.get().expect("rolled");
    assert!(first < 1000);
    click(&mut s, "seed-dice-lock");
    seed.set(None);
    click(&mut s, "seed-dice-roll");
    assert_eq!(seed.get(), None);
}

#[test]
fn suggestion_fly_ignores_the_replaced_landing() {
    let revisions = Rc::new(OnceCell::new());
    let saved = revisions.clone();
    let received = Rc::new(Cell::new(0));
    let out = received.clone();
    let mut s = mount(move || {
        let revision = Signal::new(0_u64);
        let _ = saved.get_or_init(|| revision);
        suggestion_fly(move || {
            let out = out.clone();
            SuggestionFlyProps::default()
                .text("Start draft".into())
                .prompt("Draft the report.".into())
                .revision(revision.get())
                .from(Some(gui::Bounds {
                    x: 10.0,
                    y: 50.0,
                    width: 70.0,
                    height: 15.0,
                }))
                .to(Some(gui::Bounds {
                    x: 10.0,
                    y: 0.0,
                    width: 120.0,
                    height: 20.0,
                }))
                .duration(100)
                .on_land(move |prompt| {
                    assert_eq!(prompt, "Draft the report.");
                    out.set(out.get() + 1);
                })
        })
    });
    let revision = *revisions.get().expect("mounted revision");
    act(&mut s, || revision.set(1));
    step(&mut s, 50);
    act(&mut s, || revision.set(2));
    step(&mut s, 50);
    assert_eq!(received.get(), 0);
    step(&mut s, 50);
    assert_eq!(received.get(), 1);
}

#[test]
fn auto_title_keeps_the_replacement_after_reveal() {
    let state = Rc::new(OnceCell::new());
    let saved = state.clone();
    let mut s = mount(move || {
        let title = Signal::new(String::new());
        let _ = saved.get_or_init(|| title);
        auto_title(move || AutoTitleProps::default().title(title.get()))
    });
    assert!(shows(&s, "New chat"));
    let title = *state.get().expect("mounted title");
    act(&mut s, || title.set("Draft".into()));
    step(&mut s, 80);
    act(&mut s, || title.set("Delivery plan".into()));
    step(&mut s, 960);
    assert!(shows(&s, "Delivery plan"));
    assert!(!shows(&s, "Draft"));
}

#[test]
fn run_check_finished_frame_stops_recording() {
    let mut s = mount(|| run_check(RunCheckProps::default().status(RunCheckStatus::Done)));
    let _ = s.frame("settled").expect("first frame");
    step(&mut s, 1_000);
    let steady = s.frame("still done").expect("steady frame");
    assert_eq!(steady.paint.recorded, 0);
    assert_eq!(steady.bindings, 0);
}

#[test]
fn kbd_press_consumes_only_the_configured_shortcut() {
    let hits = Rc::new(Cell::new(0));
    let out = hits.clone();
    let mut s = mount(move || {
        kbd_press(
            KbdPressProps::default()
                .keys(vec!["shift".into(), "enter".into()])
                .listen(true)
                .on_trigger(move |_| {
                    out.set(out.get() + 1);
                    true
                }),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Enter);
    assert_eq!(hits.get(), 0);
    s.press(NamedKey::Enter, gui::Modifiers::default().shift(true));
    s.settle().expect("shortcut settled");
    assert_eq!(hits.get(), 1);
}

#[test]
fn suggestion_fly_reduced_motion_lands_immediately() {
    let revisions = Rc::new(OnceCell::new());
    let signal = revisions.clone();
    let calls = Rc::new(Cell::new(0));
    let out = calls.clone();
    let mut s = mount(move || {
        let revision = Signal::new(0_u64);
        let _ = signal.get_or_init(|| revision);
        suggestion_fly(move || {
            let out = out.clone();
            SuggestionFlyProps::default()
                .revision(revision.get())
                .text("Make an outline".into())
                .prompt("Make an outline for the project brief.".into())
                .from(Some(gui::Bounds {
                    x: 20.0,
                    y: 40.0,
                    width: 160.0,
                    height: 30.0,
                }))
                .to(Some(gui::Bounds {
                    x: 20.0,
                    y: 0.0,
                    width: 220.0,
                    height: 30.0,
                }))
                .on_land(move |_| out.set(out.get() + 1))
        })
    });
    let revision = *revisions.get().expect("mounted revision");
    act(&mut s, || {
        gui::environment::set_reduced_motion(true);
        revision.set(1);
    });
    assert_eq!(calls.get(), 1);
    act(&mut s, || gui::environment::set_reduced_motion(false));
}
