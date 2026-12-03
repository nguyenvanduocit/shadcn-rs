//! Runs elements, as a user meets them: the takeover banner, permission and approval modes, the approval inbox,
//! questionnaires, background runs and their inbox, agent notifications, agent lanes and the computer view.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

mod support;

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use chatcn::runs::*;
use gui::component::once;
use gui::prelude::*;
use gui::{NamedKey, Signal};
use support::*;

/// `make(signal)` mounted in a `width`×`height` window, with the signal of `initial` the test drives (the first
/// instance's: a cold rebuild runs the closure again).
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
            gui::div().width(600.0).child(make(v))
        })
    });
    let v = *keep.get().expect("mounted");
    (s, v)
}

/// A counter a handler bumps.
fn counter() -> (Rc<Cell<u32>>, Rc<Cell<u32>>) {
    let n = Rc::new(Cell::new(0));
    (n.clone(), n)
}

// --- takeover banner --------------------------------------------------------------------------------------------

#[test]
fn takeover_banner_offers_each_mode_its_buttons_and_announces_the_change() {
    let (mut s, mode) = rig(720, 200, TakeoverMode::Agent, |m| {
        takeover_banner(move || {
            TakeoverBannerProps::new(m.get())
                .target(Some("linear.app/harbor-goods".to_owned()))
                .on_take_over(move || m.set(TakeoverMode::User))
                .on_pause(move || m.set(TakeoverMode::Paused))
                .on_resume(move || m.set(TakeoverMode::Agent))
                .on_stop(|| {})
                .on_hand_back(move || m.set(TakeoverMode::Agent))
        })
    });
    assert!(shows(&s, "The agent is controlling the browser"));
    assert!(shows(&s, "linear.app/harbor-goods"));
    for b in ["takeover-pause", "takeover-stop", "takeover-take-over"] {
        assert!(has(&s, b), "{b} while the agent drives");
    }
    assert!(!has(&s, "takeover-resume") && !has(&s, "takeover-hand-back"));
    let region = with_role(&mut s, "Region");
    assert!(region.iter().any(|r| r.label.as_deref() == Some("Browser control")));
    click(&mut s, "takeover-pause");
    assert_eq!(s.read(|| mode.get()), TakeoverMode::Paused);
    assert!(shows(&s, "The agent is paused"));
    assert!(has(&s, "takeover-resume") && !has(&s, "takeover-pause"));
    click(&mut s, "takeover-take-over");
    assert!(shows(&s, "You are in control"));
    assert_eq!(count(&s, "takeover-hand-back"), 1);
    assert!(!has(&s, "takeover-stop"), "you drive: nothing to stop");
    let status = with_role(&mut s, "Status");
    assert!(
        status.iter().any(|h| h.label.as_deref() == Some("You are in control")),
        "the main line is a live region: {status:?}"
    );
    click(&mut s, "takeover-hand-back");
    assert_eq!(s.read(|| mode.get()), TakeoverMode::Agent);
}

#[test]
fn takeover_banner_inverts_only_while_the_agent_drives_and_keeps_its_height() {
    let (mut s, mode) = rig(720, 200, TakeoverMode::Agent, |m| {
        takeover_banner(move || TakeoverBannerProps::new(m.get()).on_take_over(|| {}).on_stop(|| {}))
    });
    let fill = |s: &gui::Scenario| {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some("takeover-banner"))
            .and_then(|n| n.look.background)
    };
    step(&mut s, 400);
    let agent = fill(&s);
    let tall = bounds(&s, "takeover-banner").expect("the bar").height;
    act(&mut s, || mode.set(TakeoverMode::Paused));
    step(&mut s, 400);
    assert_ne!(fill(&s), agent, "paused is not inverted");
    assert_eq!(bounds(&s, "takeover-banner").expect("the bar").height, tall);
}

#[test]
fn takeover_banner_calls_the_handler_its_props_hold_now() {
    let (first, seen_first) = counter();
    let (second, seen_second) = counter();
    let (mut s, which) = rig(720, 200, false, move |w| {
        let (first, second) = (first.clone(), second.clone());
        takeover_banner(move || {
            let (first, second) = (first.clone(), second.clone());
            let p = TakeoverBannerProps::new(TakeoverMode::Agent);
            if w.get() {
                p.on_take_over(move || second.set(second.get().saturating_add(1)))
            } else {
                p.on_take_over(move || first.set(first.get().saturating_add(1)))
            }
        })
    });
    act(&mut s, || which.set(true));
    click(&mut s, "takeover-take-over");
    assert_eq!((seen_first.get(), seen_second.get()), (0, 1));
}

#[test]
fn takeover_banner_floating_is_a_pill_without_the_description() {
    let mut s = mount(|| {
        takeover_banner(
            TakeoverBannerProps::new(TakeoverMode::Agent)
                .variant(TakeoverVariant::Floating)
                .on_take_over(|| {})
                .on_pause(|| {}),
        )
    });
    assert!(shows(&s, "The agent is controlling\u{2026}"));
    assert!(!has(&s, "takeover-banner-description"));
    assert!(!has(&s, "takeover-pause"), "the pill keeps Stop and Take over only");
    press(&mut s, NamedKey::Tab);
    assert!(has(&s, "takeover-take-over"));
}

// --- permission mode --------------------------------------------------------------------------------------------

fn full_modes() -> Vec<PermissionModeOption> {
    let mut m = permission_modes();
    m.push(full_access_mode());
    m
}

fn labels(s: &mut gui::Scenario, role: &str) -> Vec<String> {
    with_role(s, role).into_iter().filter_map(|h| h.label).collect()
}

#[test]
fn permission_mode_menu_lists_radio_modes_and_keys_pick_one() {
    let (heard, seen) = counter();
    let (mut s, mode) = rig(640, 400, "ask".to_owned(), move |m| {
        let heard = heard.clone();
        gui::div().padding_top(200.0).child(
            permission_mode(PermissionModeProps::default())
                .model(m)
                .on_change(move |_: String| heard.set(heard.get().saturating_add(1))),
        )
    });
    assert!(
        labels(&mut s, "Button")
            .iter()
            .any(|l| l == "Permissions: Ask before edits")
    );
    assert!(shows(&s, "Ask before edits"));
    click(&mut s, "permission-mode-trigger");
    assert_eq!(with_role(&mut s, "MenuItemRadio").len(), 3, "radio items");
    // The highlight starts on the first mode; the last is two rows down.
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 300);
    assert_eq!(s.read(move || mode.get()), "plan", "a key picks another mode");
    assert_eq!(seen.get(), 1, "one change per pick");
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Permissions: Plan only"));
}

#[test]
fn permission_mode_risky_mode_asks_once_and_escape_keeps_the_current_mode() {
    let (mut s, mode) = rig(640, 400, "ask".to_owned(), |m| {
        gui::div()
            .padding_top(240.0)
            .child(permission_mode(PermissionModeProps::default().modes(full_modes())).model(m))
    });
    click(&mut s, "permission-mode-trigger");
    for _ in 0..3 {
        press(&mut s, NamedKey::ArrowUp);
    }
    // Wherever the highlight is, walk to Full access (the last row).
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 300);
    assert!(has(&s, "permission-mode-confirm"), "a risky mode asks first");
    assert_eq!(s.read(move || mode.get()), "ask", "nothing changes before the answer");
    assert!(shows(&s, "Unsupervised") || shows(&s, "Turn on Full access?"));
    press(&mut s, NamedKey::Escape);
    step(&mut s, 300);
    assert!(!has(&s, "permission-mode-confirm"));
    assert_eq!(s.read(move || mode.get()), "ask", "Escape keeps the mode");
    click(&mut s, "permission-mode-trigger");
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 300);
    click(&mut s, "permission-mode-turn-on");
    assert_eq!(s.read(move || mode.get()), "full");
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Permissions: Full access"));
}

#[test]
fn permission_mode_confirm_risky_replaces_the_inline_question() {
    let asked = Rc::new(Cell::new(0_u32));
    let a = asked.clone();
    let (mut s, mode) = rig(640, 400, "ask".to_owned(), move |m| {
        let a = a.clone();
        gui::div().padding_top(240.0).child(
            permission_mode(PermissionModeProps::default().modes(full_modes()))
                .model(m)
                .confirm_risky(move |_| {
                    a.set(a.get().saturating_add(1));
                    false
                }),
        )
    });
    click(&mut s, "permission-mode-trigger");
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 300);
    assert_eq!(asked.get(), 1);
    assert!(!has(&s, "permission-mode-confirm"));
    assert_eq!(s.read(move || mode.get()), "ask", "a refusal keeps the mode");
}

#[test]
fn permission_mode_icon_only_keeps_its_name_and_disabled_does_not_open() {
    let mut s = mount(|| {
        gui::div()
            .padding_top(200.0)
            .display(gui::Display::Flex)
            .gap(40.0)
            .child(permission_mode(PermissionModeProps::default().icon_only(true)).default_value("plan"))
            .child(permission_mode(PermissionModeProps::default().disabled(true)))
    });
    assert!(!has(&s, "permission-mode-label") || count(&s, "permission-mode-label") == 1);
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Permissions: Plan only"));
    let disabled = with_role(&mut s, "Button")
        .into_iter()
        .find(|h| h.label.as_deref() == Some("Permissions: Ask before edits"))
        .expect("the disabled trigger");
    assert!(disabled.disabled);
}

// --- background run ---------------------------------------------------------------------------------------------

fn run_in(status: BackgroundRunStatus) -> BackgroundRunData {
    BackgroundRunData::new("r1", "Fix flaky checkout test", status)
        .context(Some("tallyline/web \u{b7} fix/checkout-flake".to_owned()))
        .step(Some("Running pnpm test:e2e --grep checkout".to_owned()))
        .request(Some("Approve pnpm db:migrate --env preview".to_owned()))
        .summary(Some("4 files changed.".to_owned()))
        .error(Some("Redis refused the connection.".to_owned()))
        .queue_position(Some(2))
}

fn all_handlers(run: BackgroundRunData) -> BackgroundRunProps {
    BackgroundRunProps::new(run)
        .on_open(|| {})
        .on_cancel(|| {})
        .on_retry(|| {})
        .on_respond(|| {})
}

#[test]
fn background_run_shows_each_state_its_line_and_actions() {
    use BackgroundRunStatus as S;
    let cases: [(S, &str, &[&str]); 6] = [
        (S::Queued, "Starts after 2 runs", &["background-run-cancel"]),
        (
            S::Running,
            "Running pnpm test:e2e --grep checkout",
            &["background-run-cancel", "background-run-open"],
        ),
        (
            S::NeedsInput,
            "Approve pnpm db:migrate --env preview",
            &["background-run-cancel", "background-run-respond"],
        ),
        (S::Done, "4 files changed.", &["background-run-open"]),
        (
            S::Failed,
            "Redis refused the connection.",
            &["background-run-retry", "background-run-open"],
        ),
        (S::Cancelled, "4 files changed.", &["background-run-open"]),
    ];
    let mut run = run_in(S::Queued);
    run.step = None;
    let (mut s, status) = rig(640, 300, S::Queued, move |st| {
        let run = run.clone();
        background_run(move || {
            let mut r = run.clone().status(st.get());
            if st.get() == S::Running {
                r = r.step(Some("Running pnpm test:e2e --grep checkout".to_owned()));
            }
            all_handlers(r)
        })
    });
    let every = [
        "background-run-cancel",
        "background-run-open",
        "background-run-respond",
        "background-run-retry",
    ];
    for (st, line, buttons) in cases {
        act(&mut s, || status.set(st));
        step(&mut s, 300);
        assert!(shows(&s, line), "{st:?} reads {line}");
        assert_eq!(text_in(&s, "background-run-status").as_deref(), Some(st.label()));
        for b in every {
            assert_eq!(has(&s, b), buttons.contains(&b), "{st:?}: {b}");
        }
        assert_eq!(has(&s, "background-run-progress"), st.is_live(), "{st:?}: the line");
        assert_eq!(has(&s, "background-run-request-bar"), st == S::NeedsInput);
    }
}

#[test]
fn background_run_is_an_article_with_a_live_status_and_a_progressbar() {
    let mut s = mount(|| {
        background_run(all_handlers(
            run_in(BackgroundRunStatus::Running).steps(Some(RunSteps::new(3, 7))),
        ))
    });
    let art = with_role(&mut s, "Article");
    assert_eq!(
        art.first().and_then(|h| h.label.clone()).as_deref(),
        Some("Fix flaky checkout test")
    );
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Running"))
    );
    assert_eq!(with_role(&mut s, "ProgressIndicator").len(), 1);
    assert_eq!(text_in(&s, "background-run-steps").as_deref(), Some("3 of 7"));
    assert!(has(&s, "background-run-fill"), "steps make the line determinate");
    assert!(!has(&s, "background-run-indeterminate"));
}

#[test]
fn background_run_without_progress_has_an_indeterminate_line_and_ticks_once_a_second() {
    let mut s = mount(|| {
        background_run(BackgroundRunProps::new(
            run_in(BackgroundRunStatus::Running).started_at(Some(std::time::Duration::ZERO)),
        ))
    });
    assert!(has(&s, "background-run-indeterminate"));
    step(&mut s, 2_100);
    assert_eq!(text_in(&s, "background-run-time").as_deref(), Some("2 s"));
    step(&mut s, 1_000);
    assert_eq!(text_in(&s, "background-run-time").as_deref(), Some("3 s"));
}

#[test]
fn background_run_progress_line_swaps_between_fill_and_indeterminate_with_its_run() {
    let (mut s, stepped) = rig(640, 300, true, |w| {
        background_run(move || {
            let run = run_in(BackgroundRunStatus::NeedsInput);
            BackgroundRunProps::new(if w.get() {
                run.steps(Some(RunSteps::new(3, 7)))
            } else {
                run
            })
        })
    });
    assert!(has(&s, "background-run-fill") && !has(&s, "background-run-indeterminate"));
    act(&mut s, move || stepped.set(false));
    assert!(!has(&s, "background-run-steps"), "the meta follows the run");
    assert!(!has(&s, "background-run-fill"), "no steps: no fill");
    assert!(has(&s, "background-run-indeterminate"), "no steps: the sliding segment");
}

#[test]
fn background_run_calls_the_handlers_its_props_hold_now() {
    let (first, seen_first) = counter();
    let (second, seen_second) = counter();
    let (mut s, which) = rig(640, 300, false, move |w| {
        let (first, second) = (first.clone(), second.clone());
        background_run(move || {
            let (first, second) = (first.clone(), second.clone());
            let p = BackgroundRunProps::new(run_in(BackgroundRunStatus::Done));
            if w.get() {
                p.on_open(move || second.set(second.get().saturating_add(1)))
            } else {
                p.on_open(move || first.set(first.get().saturating_add(1)))
            }
        })
    });
    click(&mut s, "background-run-open");
    act(&mut s, || which.set(true));
    click(&mut s, "background-run-open");
    assert_eq!((seen_first.get(), seen_second.get()), (1, 1));
}

// --- run inbox --------------------------------------------------------------------------------------------------

fn inbox_runs() -> Vec<BackgroundRunData> {
    use BackgroundRunStatus as S;
    vec![
        BackgroundRunData::new("a", "Fix flaky checkout test", S::NeedsInput)
            .request(Some("Approve pnpm db:migrate".to_owned()))
            .unread(true),
        BackgroundRunData::new("b", "Upgrade to Next.js 16.4", S::NeedsInput).unread(true),
        BackgroundRunData::new("c", "Research vector databases", S::Running),
        BackgroundRunData::new("d", "Add CSV export", S::Done),
        BackgroundRunData::new("e", "Migrate auth", S::Failed),
        BackgroundRunData::new("f", "Write the Q3 report", S::Queued),
    ]
}

#[test]
fn run_inbox_filters_by_state_with_pressed_toggles_and_counts() {
    let mut s = mount_sized(640, 640, || run_inbox(RunInboxProps::new(inbox_runs())));
    assert_eq!(count(&s, "run-inbox-row"), 6, "rows keep the order given");
    let pressed = labels(&mut s, "Button");
    assert!(pressed.iter().any(|l| l == "Needs input, 2"), "{pressed:?}");
    let filters: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("run-inbox-filter"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    let at = |b: &gui::Bounds| (b.x + b.width / 2.0, b.y + b.height / 2.0);
    let (x, y) = at(filters.get(1).expect("Needs input"));
    s.click(x, y);
    s.settle().expect("settled");
    assert_eq!(count(&s, "run-inbox-row"), 2, "needs input only");
    let (x, y) = at(filters.get(3).expect("Done"));
    s.click(x, y);
    s.settle().expect("settled");
    assert_eq!(count(&s, "run-inbox-row"), 2, "done and failed");
    let (x, y) = at(filters.get(2).expect("Running"));
    s.click(x, y);
    s.settle().expect("settled");
    assert_eq!(count(&s, "run-inbox-row"), 2, "running and queued");
}

#[test]
fn run_inbox_arrows_move_and_enter_opens_marking_unread_in_the_name() {
    let opened: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let o = opened.clone();
    let mut s = mount_sized(640, 640, move || {
        run_inbox(RunInboxProps::new(inbox_runs()).selected_id(Some("a".to_owned())))
            .on_open(move |r: BackgroundRunData| o.borrow_mut().push(r.id))
    });
    let items = with_role(&mut s, "ListItem");
    assert!(
        items
            .iter()
            .any(|h| h.label.as_deref() == Some("Fix flaky checkout test, Needs input, unread")),
        "{items:?}"
    );
    click(&mut s, "run-inbox-row");
    assert_eq!(opened.borrow().as_slice(), ["a"]);
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    press(&mut s, NamedKey::Home);
    press(&mut s, NamedKey::Enter);
    assert_eq!(opened.borrow().as_slice(), ["a", "b", "f", "a"]);
}

#[test]
fn run_inbox_mark_all_read_shows_only_while_something_is_unread() {
    let (marks, seen) = counter();
    let (mut s, runs) = rig(640, 640, inbox_runs(), move |r| {
        let marks = marks.clone();
        run_inbox(move || RunInboxProps::new(r.get()))
            .on_mark_all_read(move || marks.set(marks.get().saturating_add(1)))
    });
    assert_eq!(text_in(&s, "run-inbox-unread").as_deref(), Some("2 unread"));
    click(&mut s, "run-inbox-mark-all-read");
    assert_eq!(seen.get(), 1);
    act(&mut s, || {
        runs.update(|all| all.iter_mut().for_each(|r| r.unread = false))
    });
    assert!(!has(&s, "run-inbox-mark-all-read"));
    assert!(!has(&s, "background-run-unread"));
}

#[test]
fn run_inbox_shows_an_empty_state_and_skeleton_rows() {
    let (mut s, loading) = rig(640, 400, true, |l| {
        run_inbox(move || RunInboxProps::default().loading(l.get()))
    });
    assert_eq!(count(&s, "run-inbox-skeleton"), 3);
    act(&mut s, || loading.set(false));
    assert!(shows(&s, "No runs yet"));
}

// --- agent notification -----------------------------------------------------------------------------------------

/// A page holding a notifier and its viewport; the notifier the test drives (the first instance's).
fn notifier_rig() -> (gui::Scenario, AgentNotifier) {
    let slot: Rc<OnceCell<AgentNotifier>> = Rc::default();
    let keep = slot.clone();
    let s = mount_sized(800, 600, move || {
        once::component(move || {
            let n = AgentNotifier::new(AgentNotificationsProps::default());
            slot.get_or_init(|| n);
            gui::div().size(gui::pct(100.0)).child(n.viewport())
        })
    });
    let n = *keep.get().expect("mounted");
    (s, n)
}

#[test]
fn agent_notification_kinds_leave_on_their_own_timers_and_needs_input_stays() {
    let (mut s, n) = notifier_rig();
    act(&mut s, || {
        let _ = n.notify(AgentNotice::new(AgentNoticeKind::NeedsInput, "Needs your input"));
        let _ = n.notify(AgentNotice::new(AgentNoticeKind::Done, "Agent finished"));
        let _ = n.notify(AgentNotice::new(AgentNoticeKind::Failed, "Run failed"));
    });
    step(&mut s, 500);
    assert_eq!(count(&s, "agent-notification"), 3);
    step(&mut s, 5_400);
    assert_eq!(s.read(move || n.count()), 3, "done has not had its 6 s");
    step(&mut s, 700);
    assert_eq!(s.read(move || n.count()), 2, "done left after 6 s");
    step(&mut s, 2_000);
    assert_eq!(s.read(move || n.count()), 1, "failed left after 8 s");
    step(&mut s, 30_000);
    assert_eq!(s.read(move || n.count()), 1, "needs input stays until handled");
    let alerts = with_role(&mut s, "Alert");
    assert!(alerts.iter().any(|h| h.label.as_deref() == Some("Needs your input")));
}

#[test]
fn agent_notification_action_runs_and_dismisses_and_an_id_updates_in_place() {
    let (clicks, seen) = counter();
    let (mut s, n) = notifier_rig();
    act(&mut s, || {
        let _ = n.notify(
            AgentNotice::new(AgentNoticeKind::NeedsInput, "Needs your input")
                .id(Some("run-1".to_owned()))
                .description(Some("Wants to run pnpm db:migrate.".to_owned())),
        );
    });
    act(&mut s, move || {
        let clicks = clicks.clone();
        let _ = n.notify(
            AgentNotice::new(AgentNoticeKind::NeedsInput, "Still waiting")
                .id(Some("run-1".to_owned()))
                .action(Some(NoticeAction::new("Review", move || {
                    clicks.set(clicks.get().saturating_add(1))
                }))),
        );
    });
    step(&mut s, 500);
    assert_eq!(count(&s, "agent-notification"), 1, "the same id updates in place");
    assert!(shows(&s, "Still waiting"));
    click(&mut s, "agent-notification-action");
    step(&mut s, 500);
    assert_eq!(seen.get(), 1);
    assert_eq!(s.read(move || n.count()), 0, "an action dismisses");
}

#[test]
fn agent_notification_forgets_a_key_once_its_notice_is_gone() {
    let (mut s, n) = notifier_rig();
    let keyed = || AgentNotice::new(AgentNoticeKind::NeedsInput, "Needs your input").id(Some("run-1".to_owned()));
    let first = s.read(move || n.notify(keyed()));
    step(&mut s, 500);
    act(&mut s, || n.dismiss_key("run-1"));
    step(&mut s, 1_000);
    assert_eq!(s.read(move || n.count()), 0);
    let again = s.read(move || n.notify(keyed()));
    step(&mut s, 500);
    assert_ne!(first, again, "a key whose notice went names a fresh one");
    assert_eq!(count(&s, "agent-notification"), 1);
    // And dismiss_key on a forgotten key touches nothing else.
    act(&mut s, || n.dismiss(again));
    step(&mut s, 1_000);
    act(&mut s, || n.dismiss_key("run-1"));
    assert_eq!(s.read(move || n.count()), 0);
}

#[test]
fn agent_notification_region_names_the_configured_hotkey() {
    let s_default = notifier_rig().0;
    let mut s = s_default;
    assert!(labels(&mut s, "Region").iter().any(|l| l == "Notifications (Alt+T)"));
    let mut s = mount_sized(800, 600, || {
        once::component(|| {
            let props = AgentNotificationsProps::default().hotkey(primitives::toast::Hotkey::default());
            gui::div()
                .size(gui::pct(100.0))
                .child(AgentNotifier::new(props).viewport())
        })
    });
    assert!(
        labels(&mut s, "Region").iter().any(|l| l == "Notifications (F8)"),
        "{:?}",
        labels(&mut s, "Region")
    );
}

#[test]
fn agent_notification_dismiss_is_a_named_button() {
    let (mut s, n) = notifier_rig();
    act(&mut s, || {
        let _ = n.notify(AgentNotice::new(AgentNoticeKind::Info, "Run moved to the cloud"));
    });
    step(&mut s, 500);
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Dismiss"));
    click(&mut s, "agent-notification-dismiss");
    step(&mut s, 500);
    assert_eq!(s.read(move || n.count()), 0);
}

#[test]
fn agent_notification_card_reads_as_status_or_alert() {
    let mut s = mount(|| {
        gui::div()
            .child(agent_notification(AgentNotice::new(
                AgentNoticeKind::Done,
                "Agent finished",
            )))
            .child(agent_notification(AgentNotice::new(
                AgentNoticeKind::NeedsInput,
                "Needs your input",
            )))
    });
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Agent finished"))
    );
    assert!(
        with_role(&mut s, "Alert")
            .iter()
            .any(|h| h.label.as_deref() == Some("Needs your input"))
    );
}

// --- approval mode ----------------------------------------------------------------------------------------------

#[test]
fn approval_mode_is_a_radio_group_that_arrows_move_and_pick() {
    let (mut s, mode) = rig(640, 480, "manual".to_owned(), |m| {
        approval_mode(ApprovalModeProps::default()).model(m)
    });
    assert!(
        with_role(&mut s, "RadioGroup")
            .iter()
            .any(|h| h.label.as_deref() == Some("Approval mode"))
    );
    assert_eq!(with_role(&mut s, "RadioButton").len(), 3);
    click(&mut s, "approval-mode-option");
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(s.read(move || mode.get()), "auto", "an arrow moves and picks");
    press(&mut s, NamedKey::ArrowUp);
    assert_eq!(s.read(move || mode.get()), "manual");
}

#[test]
fn approval_mode_skip_asks_once_and_escape_returns_to_the_current_mode() {
    let (mut s, mode) = rig(640, 600, "auto".to_owned(), |m| {
        approval_mode(ApprovalModeProps::default()).model(m)
    });
    // A click picks Manual; two rows down is Skip.
    click(&mut s, "approval-mode-option");
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(s.read(move || mode.get()), "auto");
    press(&mut s, NamedKey::ArrowDown);
    assert!(has(&s, "approval-mode-confirm"), "a risky mode asks first");
    assert_eq!(s.read(move || mode.get()), "auto");
    assert!(shows(&s, "Unsupervised"), "the risky mode is marked with a word");
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "approval-mode-confirm"));
    assert_eq!(s.read(move || mode.get()), "auto", "Escape keeps the mode");
    press(&mut s, NamedKey::Space);
    assert!(has(&s, "approval-mode-confirm"), "focus went back to Skip");
    click(&mut s, "approval-mode-turn-on");
    assert_eq!(s.read(move || mode.get()), "skip");
}

#[test]
fn approval_mode_skip_confirm_turns_risky_modes_on_at_once() {
    let (mut s, mode) = rig(640, 600, "auto".to_owned(), |m| {
        approval_mode(ApprovalModeProps::default().skip_confirm(true)).model(m)
    });
    click(&mut s, "approval-mode-option");
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::ArrowDown);
    assert_eq!(s.read(move || mode.get()), "skip");
    assert!(!has(&s, "approval-mode-confirm"));
}

fn grants() -> Vec<ApprovalGrant> {
    vec![
        ApprovalGrant::new("gh", GrantKind::Site, "github.com"),
        ApprovalGrant::new("linear", GrantKind::Site, "linear.app").scope(GrantScope::Once),
        ApprovalGrant::new("fill", GrantKind::Tool, "fill_form").label(Some("Fill forms".to_owned())),
    ]
}

#[test]
fn approval_grants_revoke_folds_then_reports_and_focus_moves_on() {
    let revoked: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let r = revoked.clone();
    let (mut s, list) = rig(640, 480, grants(), move |g| {
        let r = r.clone();
        approval_grants(move || ApprovalGrantsProps::new(g.get())).on_revoke(move |x: ApprovalGrant| {
            r.borrow_mut().push(x.id.clone());
            g.update(|all| all.retain(|y| y.id != x.id));
        })
    });
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Revoke github.com"));
    assert!(shows(&s, "Always allowed") && shows(&s, "Allowed once"));
    click(&mut s, "approval-grant-revoke");
    assert!(revoked.borrow().is_empty(), "the row folds first");
    step(&mut s, 200);
    assert_eq!(revoked.borrow().as_slice(), ["gh"]);
    assert_eq!(s.read(move || list.get().len()), 2);
    assert_eq!(count(&s, "approval-grant"), 2);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 200);
    assert_eq!(
        revoked.borrow().as_slice(),
        ["gh", "linear"],
        "focus moved to the next Revoke, so Enter revokes it"
    );
}

#[test]
fn approval_grants_revoke_once_and_never_a_grant_withdrawn_while_folding() {
    let revoked: Rc<std::cell::RefCell<Vec<String>>> = Rc::default();
    let r = revoked.clone();
    // The app keeps the grant after the report (it revokes later).
    let (mut s, list) = rig(640, 480, grants(), move |g| {
        let r = r.clone();
        approval_grants(move || ApprovalGrantsProps::new(g.get()))
            .on_revoke(move |x: ApprovalGrant| r.borrow_mut().push(x.id.clone()))
    });
    click(&mut s, "approval-grant-revoke");
    step(&mut s, 200);
    assert_eq!(revoked.borrow().as_slice(), ["gh"]);
    // The folded row is inert: a click where Revoke was, or on the first Revoke node, reports nothing more.
    click(&mut s, "approval-grant-revoke");
    step(&mut s, 200);
    assert_eq!(
        revoked.borrow().iter().filter(|i| *i == "gh").count(),
        1,
        "{:?}",
        revoked.borrow()
    );
    // A grant withdrawn while its row folds is not reported.
    revoked.borrow_mut().clear();
    click_nth(&mut s, "approval-grant-revoke", 1);
    act(&mut s, || list.update(|l| l.retain(|g| g.id != "linear")));
    step(&mut s, 200);
    assert!(revoked.borrow().is_empty(), "{:?}", revoked.borrow());
}

#[test]
fn approval_grants_empty_and_hard_blocks_read_plainly() {
    let mut s = mount_sized(640, 480, || {
        gui::div()
            .child(approval_grants(ApprovalGrantsProps::default()))
            .child(approval_hard_blocks(Vec::new()))
            .child(hard_block_notice(
                HardBlockNoticeProps::new("Place order")
                    .target(Some("shop.harborgoods.co/checkout".to_owned()))
                    .on_take_over(|| {}),
            ))
    });
    assert!(shows(&s, "No saved permissions"));
    assert_eq!(count(&s, "approval-hard-block"), 4);
    assert!(has(&s, "hard-block-take-over"));
    assert!(
        with_role(&mut s, "Note")
            .iter()
            .any(|h| h.label.as_deref() == Some("Place order is blocked"))
    );
}

#[test]
fn background_run_unread_dot_is_static() {
    let s = mount(|| background_run(BackgroundRunProps::new(run_in(BackgroundRunStatus::Done).unread(true))));
    assert!(has(&s, "background-run-unread"));
}

// --- approval inbox ---------------------------------------------------------------------------------------------

fn pending() -> Vec<PendingApproval> {
    vec![
        PendingApproval::new("migrate", "checkout", "Fix checkout", "run_command", "Run")
            .detail(Some("pnpm db:migrate".to_owned()))
            .reason(Some("The test needs a new column".to_owned()))
            .input(Some(serde_json::json!({ "command": "pnpm db:migrate" }))),
        PendingApproval::new("delete", "next", "Upgrade Next", "delete_file", "Delete")
            .detail(Some("src/middleware.ts".to_owned())),
        PendingApproval::new("fetch", "vectors", "Research", "web_fetch", "Fetch"),
    ]
}

/// The checked state the reader hears on the node labelled `label`.
fn toggled(s: &mut gui::Scenario, label: &str) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(_, n)| n.label() == Some(label))
        .and_then(|(_, n)| n.toggled())
        .map(|t| format!("{t:?}"))
}

type Heard2 = Rc<std::cell::RefCell<Vec<(String, Vec<String>, String)>>>;

/// An inbox over a signal of `pending()` whose handlers record (verb, ids, scope or note) and drop the rows.
fn inbox_rig() -> (gui::Scenario, Signal<Vec<PendingApproval>>, Heard2) {
    inbox_rig_dropping(true)
}

/// `inbox_rig`, whose handlers drop the handled rows only when `drop` (else the requests stay pending).
fn inbox_rig_dropping(drop: bool) -> (gui::Scenario, Signal<Vec<PendingApproval>>, Heard2) {
    let heard: Heard2 = Rc::default();
    let h = heard.clone();
    let (s, list) = rig(720, 600, pending(), move |p| {
        let (a, d) = (h.clone(), h.clone());
        approval_inbox(move || ApprovalInboxProps::new(p.get()))
            .on_approve(move |ids: Vec<String>, scope| {
                a.borrow_mut()
                    .push(("allow".to_owned(), ids.clone(), format!("{scope:?}")));
                if drop {
                    p.update(|all| all.retain(|x| !ids.contains(&x.id)));
                }
            })
            .on_deny(move |ids: Vec<String>, note: Option<String>| {
                d.borrow_mut()
                    .push(("deny".to_owned(), ids.clone(), note.unwrap_or_default()));
                if drop {
                    p.update(|all| all.retain(|x| !ids.contains(&x.id)));
                }
            })
    });
    (s, list, heard)
}

#[test]
fn approval_inbox_reports_an_id_once_while_its_request_stays_pending() {
    let (mut s, list, heard) = inbox_rig_dropping(false);
    click(&mut s, "approval-inbox-allow");
    step(&mut s, 200);
    assert_eq!(heard.borrow().len(), 1);
    // The app has not removed the request yet: the row stays folded, and no route reports it again.
    click(&mut s, "approval-inbox-select-all");
    assert!(shows(&s, "2 selected"), "a handled row is not selectable");
    click(&mut s, "approval-inbox-allow-selected");
    step(&mut s, 200);
    s.type_text("a");
    s.settle().expect("settled");
    let reported: Vec<String> = heard.borrow().iter().flat_map(|h| h.1.clone()).collect();
    assert_eq!(
        reported.iter().filter(|i| *i == "migrate").count(),
        1,
        "migrate reported once: {reported:?}"
    );
    // Once the app removes it and sends it again, it is a new request.
    act(&mut s, || list.update(|l| l.retain(|a| a.id != "migrate")));
    act(&mut s, || list.update(|l| l.insert(0, pending().remove(0))));
    click(&mut s, "approval-inbox-allow");
    step(&mut s, 200);
    let reported: Vec<String> = heard.borrow().iter().flat_map(|h| h.1.clone()).collect();
    assert_eq!(reported.iter().filter(|i| *i == "migrate").count(), 2, "{reported:?}");
}

#[test]
fn approval_inbox_does_not_answer_a_request_withdrawn_while_its_row_folds() {
    let (mut s, list, heard) = inbox_rig();
    click(&mut s, "approval-inbox-allow");
    act(&mut s, || list.update(|l| l.retain(|a| a.id != "migrate")));
    step(&mut s, 200);
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}

#[test]
fn approval_inbox_filter_options_follow_the_approvals() {
    let (mut s, list, _) = inbox_rig();
    act(&mut s, || {
        list.update(|l| l.push(PendingApproval::new("lint", "docs", "Docs", "run_command", "Lint")));
    });
    click(&mut s, "approval-inbox-run-filter");
    assert_eq!(with_role(&mut s, "MenuItemRadio").len(), 5, "a new run is offered");
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 300);
    assert_eq!(count(&s, "approval-inbox-row"), 1, "only the Docs run");
    // The run's last request goes: the filter falls back to all runs.
    act(&mut s, || list.update(|l| l.retain(|a| a.id != "lint")));
    step(&mut s, 300);
    assert_eq!(count(&s, "approval-inbox-row"), 3);
}

#[test]
fn approval_inbox_allow_folds_then_reports_and_focus_moves_to_the_next_row() {
    let (mut s, list, heard) = inbox_rig();
    assert_eq!(count(&s, "approval-inbox-row"), 3);
    assert!(shows(&s, "3 waiting"));
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Allow Run"));
    click(&mut s, "approval-inbox-allow");
    assert!(heard.borrow().is_empty(), "the row folds first");
    step(&mut s, 200);
    assert_eq!(
        heard.borrow().as_slice(),
        [("allow".to_owned(), vec!["migrate".to_owned()], "Once".to_owned())]
    );
    assert_eq!(s.read(move || list.get().len()), 2);
    assert_eq!(count(&s, "approval-inbox-row"), 2);
    // Focus went to the next row: D denies it at once.
    s.type_text("d");
    s.settle().expect("settled");
    assert_eq!(heard.borrow()[1].0, "deny");
    assert_eq!(
        heard.borrow()[1].1,
        ["delete"],
        "focus moved to the row after the handled one"
    );
}

#[test]
fn approval_inbox_select_all_is_mixed_and_the_batch_acts_on_the_selection() {
    let (mut s, _, heard) = inbox_rig();
    assert!(has(&s, "approval-inbox-filters") && !has(&s, "approval-inbox-batch"));
    click(&mut s, "approval-inbox-select");
    assert!(
        has(&s, "approval-inbox-batch"),
        "a selection swaps in the batch actions"
    );
    assert!(shows(&s, "1 selected"));
    assert_eq!(toggled(&mut s, "Select all").as_deref(), Some("Mixed"));
    click(&mut s, "approval-inbox-select-all");
    assert!(shows(&s, "3 selected"));
    click(&mut s, "approval-inbox-deny-selected");
    step(&mut s, 200);
    assert_eq!(heard.borrow().len(), 1);
    assert_eq!(heard.borrow()[0].1, ["migrate", "delete", "fetch"]);
    assert!(has(&s, "approval-inbox-empty"));
    assert!(shows(&s, "Nothing waiting"));
}

#[test]
fn approval_inbox_expands_to_the_reason_and_input_and_a_note_rides_the_denial() {
    let (mut s, _, heard) = inbox_rig();
    assert!(!has(&s, "approval-inbox-details"));
    click(&mut s, "approval-inbox-expand");
    assert!(has(&s, "approval-inbox-details"));
    assert!(shows(&s, "The test needs a new column"));
    assert!(text_in(&s, "approval-inbox-input").is_some_and(|t| t.contains("\"command\": \"pnpm db:migrate\"")));
    click(&mut s, "approval-inbox-note");
    type_text(&mut s, "use staging");
    assert!(heard.borrow().is_empty(), "typing in the note is not a shortcut");
    click(&mut s, "approval-inbox-deny");
    step(&mut s, 200);
    assert_eq!(
        heard.borrow()[0],
        ("deny".to_owned(), vec!["migrate".to_owned()], "use staging".to_owned())
    );
}

#[test]
fn approval_inbox_filters_by_run_and_keys_select_and_expand() {
    let (mut s, _, heard) = inbox_rig();
    click(&mut s, "approval-inbox-run-filter");
    let radios = with_role(&mut s, "MenuItemRadio");
    assert_eq!(radios.len(), 4, "All runs and the three runs: {radios:?}");
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    step(&mut s, 300);
    assert_eq!(count(&s, "approval-inbox-row"), 1, "only the Research run");
    click(&mut s, "approval-inbox-title");
    s.type_text("x");
    s.settle().expect("settled");
    assert!(shows(&s, "1 selected"));
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "approval-inbox-details"));
    s.type_text("a");
    s.settle().expect("settled");
    assert_eq!(heard.borrow()[0].1, ["fetch"], "A allows at once from the keyboard");
}

#[test]
fn approval_inbox_empty_has_no_shortcut_footer() {
    let s = mount(|| approval_inbox(ApprovalInboxProps::default()));
    assert!(has(&s, "approval-inbox-empty") && !has(&s, "approval-inbox-shortcuts"));
    assert!(shows(&s, "0 waiting"));
}

// --- questionnaire ----------------------------------------------------------------------------------------------

fn questions() -> Vec<Question> {
    vec![
        Question::single(
            "scope",
            "Which runs?",
            vec![
                QuestionOption::new("filtered", "Filtered runs"),
                QuestionOption::new("page", "Visible page").description(Some("20 rows".to_owned())),
                QuestionOption::new("all", "Every run"),
            ],
        ),
        Question::multi(
            "columns",
            "Which columns?",
            vec![
                QuestionOption::new("status", "Status"),
                QuestionOption::new("cost", "Cost"),
            ],
        )
        .allow_other(true),
        Question::free_text("notes", "Anything else?"),
    ]
}

type Sent = Rc<std::cell::RefCell<Vec<QuestionnaireAnswers>>>;

/// A questionnaire over `questions()` keeping its answers in the returned signal; what it sends lands in `Sent`.
fn quiz_rig(dismiss: Option<Rc<Cell<u32>>>) -> (gui::Scenario, Signal<QuestionnaireAnswers>, Sent) {
    quiz_rig_over(questions(), dismiss)
}

/// `quiz_rig` asking `qs`.
fn quiz_rig_over(
    qs: Vec<Question>,
    dismiss: Option<Rc<Cell<u32>>>,
) -> (gui::Scenario, Signal<QuestionnaireAnswers>, Sent) {
    let sent: Sent = Rc::default();
    let out = sent.clone();
    let (s, answers) = rig(640, 520, QuestionnaireAnswers::new(), move |m| {
        let out = out.clone();
        let q = questionnaire(QuestionnaireProps::new(qs.clone()).title("Before I export".to_owned()))
            .model(m)
            .on_submit(move |a| out.borrow_mut().push(a));
        match dismiss.clone() {
            Some(n) => q.on_dismiss(move || n.set(n.get().saturating_add(1))),
            None => q,
        }
    });
    (s, answers, sent)
}

fn answer_of(s: &mut gui::Scenario, answers: Signal<QuestionnaireAnswers>, id: &'static str) -> Option<Answer> {
    s.read(move || answers.with(|a| a.get(id).cloned()))
}

#[test]
fn questionnaire_single_choice_is_a_radio_group_that_digits_and_keys_answer() {
    let (mut s, answers, _) = quiz_rig(None);
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("1 of 3"))
    );
    assert_eq!(with_role(&mut s, "RadioButton").len(), 3);
    assert!(labels(&mut s, "RadioGroup").iter().any(|l| l == "Which runs?"));
    assert!(shows(&s, "to pick"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.is_none() && b.disabled),
        "Next waits for an answer"
    );
    click(&mut s, "questionnaire-choice");
    assert_eq!(
        answer_of(&mut s, answers, "scope"),
        Some(Answer::Choice("filtered".to_owned()))
    );
    s.type_text("3");
    s.settle().expect("settled");
    assert_eq!(
        answer_of(&mut s, answers, "scope"),
        Some(Answer::Choice("all".to_owned())),
        "3 picks the third"
    );
    press(&mut s, NamedKey::End);
    press(&mut s, NamedKey::Enter);
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("2 of 3")),
        "Enter on the picked choice goes on"
    );
    assert_eq!(with_role(&mut s, "CheckBox").len(), 3, "two columns and Other");
}

#[test]
fn questionnaire_other_takes_typed_text_without_the_digits_picking() {
    let (mut s, answers, _) = quiz_rig(None);
    click(&mut s, "questionnaire-choice");
    click(&mut s, "questionnaire-next");
    step(&mut s, 300);
    click(&mut s, "questionnaire-choice");
    assert!(!has(&s, "questionnaire-other"));
    click(&mut s, "questionnaire-other-choice");
    assert!(has(&s, "questionnaire-other"), "Other opens its field");
    type_text(&mut s, "Owner 2");
    assert_eq!(
        answer_of(&mut s, answers, "columns"),
        Some(Answer::Choices {
            picked: vec!["status".to_owned()],
            other: Some("Owner 2".to_owned())
        }),
        "the 2 went into the field, not to Cost"
    );
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Question 1, answered"));
}

#[test]
fn questionnaire_skips_types_reviews_and_sends() {
    let (mut s, answers, sent) = quiz_rig(None);
    assert!(!has(&s, "questionnaire-skip-all"), "Skip all needs on_dismiss");
    click(&mut s, "questionnaire-skip");
    click(&mut s, "questionnaire-skip");
    step(&mut s, 300);
    assert_eq!(answer_of(&mut s, answers, "scope"), Some(Answer::Skipped));
    click(&mut s, "questionnaire-text");
    type_text(&mut s, "ISO dates");
    s.press(NamedKey::Enter, gui::Modifiers::default().shift(true));
    s.settle().expect("settled");
    assert!(has(&s, "questionnaire-text"), "Shift+Enter is a new line, not Next");
    press(&mut s, NamedKey::Enter);
    assert!(has(&s, "questionnaire-summary"));
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Review"))
    );
    assert_eq!(count(&s, "questionnaire-summary-row"), 3);
    assert!(
        labels(&mut s, "Button")
            .iter()
            .any(|l| l.starts_with("Which runs?: Skipped"))
    );
    click(&mut s, "questionnaire-submit");
    let got = sent.borrow().first().cloned().expect("sent");
    assert_eq!(got.get("notes").and_then(|a| a.is_given().then_some(())), Some(()));
    assert_eq!(describe_answer(&questions()[2], got.get("notes")), "ISO dates");
}

/// Click the `n`th node named `name`.
fn click_nth(s: &mut gui::Scenario, name: &str, n: usize) {
    let b = s
        .last()
        .nodes
        .iter()
        .filter(|x| x.name == Some(name))
        .nth(n)
        .map(|x| x.bounds(gui::inspect::OUTSIDE))
        .unwrap_or_else(|| panic!("a node {n} named {name}"));
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
}

fn counter_reads(s: &mut gui::Scenario, what: &str) -> bool {
    with_role(s, "Status").iter().any(|h| h.label.as_deref() == Some(what))
}

#[test]
fn questionnaire_send_waits_for_every_required_answer_however_you_get_there() {
    let qs: Vec<Question> = questions()
        .into_iter()
        .enumerate()
        .map(|(at, q)| if at == 0 { q.required(true) } else { q })
        .collect();
    let (mut s, _, sent) = quiz_rig_over(qs, None);
    assert!(!has(&s, "questionnaire-skip"), "a required question has no Skip");
    // The stepper jumps past it, and Skip on the last reaches the summary.
    click_nth(&mut s, "questionnaire-segment", 2);
    click(&mut s, "questionnaire-skip");
    step(&mut s, 300);
    assert!(has(&s, "questionnaire-summary"));
    assert!(
        has(&s, "questionnaire-missing"),
        "the summary points to what is missing"
    );
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("Question 1 needs an answer. Answer it"))
    );
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.disabled && b.label.as_deref() == Some("Send answers")),
        "Send is unavailable"
    );
    click(&mut s, "questionnaire-submit");
    step(&mut s, 300);
    assert!(
        sent.borrow().is_empty(),
        "nothing is sent with a required answer missing"
    );
    // Enter on it (the press focused it) goes to the missing question.
    press(&mut s, NamedKey::Enter);
    step(&mut s, 300);
    assert!(sent.borrow().is_empty());
    assert!(
        counter_reads(&mut s, "1 of 3"),
        "Send from the keyboard went to the missing question"
    );
    // The summary's pointer goes there too.
    click_nth(&mut s, "questionnaire-segment", 2);
    click(&mut s, "questionnaire-skip");
    step(&mut s, 300);
    click(&mut s, "questionnaire-missing");
    step(&mut s, 300);
    assert!(counter_reads(&mut s, "1 of 3"));
    click(&mut s, "questionnaire-choice");
    click_nth(&mut s, "questionnaire-segment", 2);
    click(&mut s, "questionnaire-skip");
    step(&mut s, 300);
    assert!(!has(&s, "questionnaire-missing"));
    click(&mut s, "questionnaire-submit");
    assert_eq!(sent.borrow().len(), 1, "answered, it sends");
}

#[test]
fn questionnaire_a_controlled_text_answer_flows_into_the_open_field() {
    let (mut s, answers, _) = quiz_rig(None);
    click(&mut s, "questionnaire-skip");
    click(&mut s, "questionnaire-skip");
    step(&mut s, 300);
    assert!(has(&s, "questionnaire-text"));
    act(&mut s, || {
        answers.update(|a| {
            a.insert("notes".to_owned(), Answer::Text("From the app".to_owned()));
        });
    });
    assert_eq!(field_value(&mut s, "Anything else?").as_deref(), Some("From the app"));
    // And Other, on the multiple-choice step.
    click_nth(&mut s, "questionnaire-segment", 1);
    step(&mut s, 300);
    click(&mut s, "questionnaire-other-choice");
    act(&mut s, || {
        answers.update(|a| {
            a.insert(
                "columns".to_owned(),
                Answer::Choices {
                    picked: Vec::new(),
                    other: Some("Owner".to_owned()),
                },
            );
        });
    });
    assert_eq!(field_value(&mut s, "Other").as_deref(), Some("Owner"));
}

#[test]
fn questionnaire_stays_on_its_question_when_one_is_added_before_it() {
    let (mut s, qs) = rig(640, 520, questions(), |qs| {
        questionnaire(move || QuestionnaireProps::new(qs.get()))
    });
    click(&mut s, "questionnaire-skip");
    step(&mut s, 300);
    assert!(counter_reads(&mut s, "2 of 3"));
    act(&mut s, move || {
        qs.update(|all| all.insert(0, Question::free_text("why", "Why export?")));
    });
    assert!(counter_reads(&mut s, "3 of 4"), "still on Which columns?");
    assert!(labels(&mut s, "Group").iter().any(|l| l == "Which columns?"));
}

/// The value the reader hears in the text field labelled `label`.
fn field_value(s: &mut gui::Scenario, label: &str) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .filter(|(_, n)| n.label() == Some(label))
        .find_map(|(_, n)| n.value().map(str::to_owned))
}

#[test]
fn questionnaire_submitted_reads_each_answer_and_skipped() {
    let mut answers = QuestionnaireAnswers::new();
    answers.insert("scope".to_owned(), Answer::Choice("page".to_owned()));
    answers.insert(
        "columns".to_owned(),
        Answer::Choices {
            picked: vec!["cost".to_owned(), "status".to_owned()],
            other: Some("Owner".to_owned()),
        },
    );
    let mut s =
        mount(move || questionnaire(QuestionnaireProps::new(questions()).submitted(true)).default_value(answers));
    assert!(shows(&s, "Answered 2 of 3 questions"));
    assert!(shows(&s, "Visible page") && shows(&s, "Status, Cost, Owner") && shows(&s, "Skipped"));
    assert_eq!(count(&s, "questionnaire-answer"), 3);
    assert!(!has(&s, "questionnaire-choice"), "read only");
    assert!(labels(&mut s, "Group").iter().any(|l| l == "Answered 2 of 3 questions"));
}

#[test]
fn questionnaire_skip_all_and_the_stepper_go_where_they_say() {
    let (n, seen) = counter();
    let (mut s, _, _) = quiz_rig(Some(n));
    click(&mut s, "questionnaire-skip-all");
    assert_eq!(seen.get(), 1);
    assert_eq!(count(&s, "questionnaire-segment"), 3);
    let b = bounds(&s, "questionnaire-segment").expect("segment");
    s.click(b.x + b.width * 2.5 + 8.0, b.y + b.height / 2.0);
    s.settle().expect("settled");
    step(&mut s, 300);
    assert!(
        has(&s, "questionnaire-text"),
        "the third segment goes to the third question"
    );
}

// --- agent lanes ------------------------------------------------------------------------------------------------

fn lanes() -> Vec<AgentLane> {
    let m = |secs: f64, sources: f64| {
        vec![
            LaneMetric::new("Duration", format!("{secs} s")).score(Some(secs)),
            LaneMetric::new("Sources", format!("{sources}"))
                .score(Some(sources))
                .better(Better::Higher),
        ]
    };
    vec![
        AgentLane::new("fast", "Fast model", LaneStatus::Done)
            .output(Some("Short answer.".to_owned()))
            .metrics(m(14.0, 6.0)),
        AgentLane::new("deep", "Deep model", LaneStatus::Done)
            .output(Some("Long answer.".to_owned()))
            .metrics(m(96.0, 23.0)),
        AgentLane::new("retry", "Retry model", LaneStatus::Failed)
            .error(Some("The race is still there.".to_owned()))
            .metrics(m(185.0, 2.0)),
    ]
}

#[test]
fn agent_lanes_are_articles_with_status_tally_and_their_actions() {
    let mut s = mount_sized(1024, 600, || {
        agent_lanes(AgentLanesProps::new(lanes()).title(Some("Which store?".to_owned())))
            .on_pick(|_| {})
            .on_retry(|_| {})
    });
    let articles = labels(&mut s, "Article");
    for name in ["Fast model", "Deep model", "Retry model"] {
        assert!(articles.iter().any(|a| a == name), "{name} in {articles:?}");
    }
    assert!(shows(&s, "2 done \u{b7} 1 failed"));
    assert!(shows(&s, "Short answer.") && shows(&s, "The race is still there."));
    assert_eq!(count(&s, "agent-lane-use"), 2, "done lanes offer Use this one");
    assert_eq!(count(&s, "agent-lane-retry"), 1, "the failed lane offers Retry");
    assert_eq!(
        texts(&s)
            .iter()
            .filter(|t| t.as_str() == "F" || t.as_str() == "D")
            .count(),
        2,
        "monograms"
    );
    let h = bounds(&s, "agent-lane").expect("lane").height;
    assert!((h - 416.0).abs() < 0.5, "lanes keep their height: {h}");
}

#[test]
fn agent_lanes_compare_marks_the_best_of_each_row() {
    let (mut s, on) = rig(1024, 600, false, |m| {
        gui::div()
            .width(1000.0)
            .child(agent_lanes(AgentLanesProps::new(lanes())).compare_model(m))
    });
    assert!(!has(&s, "agent-lane-metrics"));
    assert!(has(&s, "agent-lane-meta"), "the values sit in the footer until Compare");
    click(&mut s, "agent-lanes-compare");
    assert!(s.read(move || on.get()));
    assert_eq!(count(&s, "agent-lane-metrics"), 3);
    assert!(!has(&s, "agent-lane-meta"));
    assert_eq!(count(&s, "agent-lane-best"), 2, "fastest and most sources, one each");
    assert!(shows(&s, "Best: "), "a reader hears Best");
    let pressed = with_role(&mut s, "Button");
    assert!(pressed.iter().any(|b| b.label.as_deref() == Some("Compare")));
}

#[test]
fn agent_lanes_pick_rings_the_winner_and_undo_takes_it_back() {
    let picked = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let p = picked.clone();
    let (mut s, winner) = rig(1024, 600, None::<String>, move |w| {
        let p = p.clone();
        gui::div().width(1000.0).child(
            agent_lanes(move || AgentLanesProps::new(lanes()).winner_id(w.get()))
                .on_pick(move |id| {
                    p.borrow_mut().push(id.clone());
                    w.set(Some(id));
                })
                .on_undo_pick(move || w.set(None)),
        )
    });
    click(&mut s, "agent-lane-use");
    assert_eq!(picked.borrow().as_slice(), ["fast"]);
    assert_eq!(s.read(move || winner.get()), Some("fast".to_owned()));
    assert!(!has(&s, "agent-lane-use"), "one winner: the others no longer offer it");
    assert_eq!(count(&s, "agent-lane-undo"), 1);
    click(&mut s, "agent-lane-undo");
    assert_eq!(s.read(move || winner.get()), None);
    assert_eq!(count(&s, "agent-lane-use"), 2);
}

// --- computer view ----------------------------------------------------------------------------------------------

fn shots(n: usize) -> Vec<ComputerFrame> {
    (0..n)
        .map(|i| {
            ComputerFrame::new(format!("f{i}"), Screen::view(gui::div))
                .url(Some(format!("preview.dev/step-{i}")))
                .action(Some(ComputerAction::new(
                    ComputerActionKind::Click,
                    format!("Click {i}"),
                    0.5,
                    0.5,
                )))
                .at(Some(std::time::Duration::from_secs(u64::try_from(i).unwrap_or(0))))
        })
        .collect()
}

fn slider_value(s: &mut gui::Scenario) -> Option<String> {
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "chatcn", &mut gui::text::TextSystem::new());
    tree.nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Replay timeline"))
        .and_then(|(_, n)| n.value().map(str::to_owned))
}

#[test]
fn computer_view_follows_new_frames_until_scrubbed_back() {
    let (mut s, frames) = rig(900, 900, shots(3), |f| {
        computer_view(move || ComputerViewProps::new(f.get(), ComputerViewStatus::Live)).on_take_over(|| {})
    });
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Live"))
    );
    assert_eq!(slider_value(&mut s).as_deref(), Some("Step 3 of 3: Click 2"));
    assert!(has(&s, "computer-view-take-over"));
    assert_eq!(count(&s, "computer-view-thumb"), 3);
    act(&mut s, move || frames.update(|f| *f = shots(4)));
    assert_eq!(
        slider_value(&mut s).as_deref(),
        Some("Step 4 of 4: Click 3"),
        "live follows the new frame"
    );
    click(&mut s, "computer-view-previous");
    assert!(has(&s, "computer-view-back-to-live"), "scrubbed back, it lets go");
    act(&mut s, move || frames.update(|f| *f = shots(5)));
    assert_eq!(
        slider_value(&mut s).as_deref(),
        Some("Step 3 of 5: Click 2"),
        "the playhead stays put"
    );
    click(&mut s, "computer-view-back-to-live");
    assert_eq!(slider_value(&mut s).as_deref(), Some("Step 5 of 5: Click 4"));
    assert!(!has(&s, "computer-view-back-to-live"));
}

#[test]
fn computer_view_timeline_keys_and_thumbnails_move_the_playhead() {
    let (mut s, index) = rig(900, 900, 0usize, |i| {
        computer_view(ComputerViewProps::new(shots(8), ComputerViewStatus::Ended)).index_model(i)
    });
    assert_eq!(slider_value(&mut s).as_deref(), Some("Step 1 of 8: Click 0"));
    click(&mut s, "computer-view-timeline");
    press(&mut s, NamedKey::Home);
    press(&mut s, NamedKey::ArrowRight);
    assert_eq!(s.read(move || index.get()), 1);
    press(&mut s, NamedKey::PageDown);
    assert_eq!(s.read(move || index.get()), 6);
    press(&mut s, NamedKey::End);
    assert_eq!(s.read(move || index.get()), 7);
    let thumbs = labels(&mut s, "Button");
    assert!(thumbs.iter().any(|l| l == "Step 3: Click 2"), "{thumbs:?}");
    let b = bounds(&s, "computer-view-thumb").expect("thumb");
    s.click(b.x + b.width / 2.0, b.y + 10.0);
    s.settle().expect("settled");
    assert_eq!(s.read(move || index.get()), 0);
    assert!(shows(&s, "0:00 / 0:07"));
}

#[test]
fn computer_view_replay_plays_a_frame_each_hold_and_stops_at_the_end() {
    let (mut s, index) = rig(900, 900, 0usize, |i| {
        computer_view(
            ComputerViewProps::new(shots(3), ComputerViewStatus::Ended)
                .frame_duration(std::time::Duration::from_millis(1000)),
        )
        .index_model(i)
    });
    click(&mut s, "computer-view-play");
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Pause"));
    step(&mut s, 1100);
    assert_eq!(s.read(move || index.get()), 1);
    step(&mut s, 1000);
    assert_eq!(s.read(move || index.get()), 2);
    step(&mut s, 2000);
    assert_eq!(s.read(move || index.get()), 2, "it stops on the last frame");
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Play"));
}

#[test]
fn computer_view_pause_cancels_the_hold_so_play_again_waits_a_full_one() {
    let (mut s, index) = rig(900, 900, 0usize, |i| {
        computer_view(
            ComputerViewProps::new(shots(4), ComputerViewStatus::Ended)
                .frame_duration(std::time::Duration::from_millis(1000)),
        )
        .index_model(i)
    });
    click(&mut s, "computer-view-play");
    step(&mut s, 600);
    click(&mut s, "computer-view-play");
    assert!(labels(&mut s, "Button").iter().any(|l| l == "Play"), "paused");
    click(&mut s, "computer-view-play");
    step(&mut s, 600);
    assert_eq!(
        s.read(move || index.get()),
        0,
        "the hold paused away does not fire after resuming"
    );
    step(&mut s, 500);
    assert_eq!(s.read(move || index.get()), 1, "a full hold after Play");
}

#[test]
fn computer_view_controlled_back_to_live_only_asks() {
    let asked: Rc<std::cell::RefCell<Vec<usize>>> = Rc::default();
    let out = asked.clone();
    let (mut s, owner) = rig(900, 900, 0usize, move |i| {
        let out = out.clone();
        computer_view(ComputerViewProps::new(shots(3), ComputerViewStatus::Live))
            .index(move || i.get())
            .on_index_change(move |to: usize| out.borrow_mut().push(to))
    });
    assert_eq!(slider_value(&mut s).as_deref(), Some("Step 1 of 3: Click 0"));
    click(&mut s, "computer-view-back-to-live");
    assert_eq!(asked.borrow().as_slice(), [2], "the owner hears the request");
    assert_eq!(
        slider_value(&mut s).as_deref(),
        Some("Step 1 of 3: Click 0"),
        "the owner decides: it kept 0"
    );
    assert!(has(&s, "computer-view-back-to-live"));
    act(&mut s, || owner.set(2));
    assert_eq!(slider_value(&mut s).as_deref(), Some("Step 3 of 3: Click 2"));
    assert!(!has(&s, "computer-view-back-to-live"));
}

#[test]
fn computer_view_uncontrolled_playhead_keeps_its_frame_when_earlier_frames_go() {
    let (mut s, frames) = rig(900, 900, shots(5), |f| {
        computer_view(move || ComputerViewProps::new(f.get(), ComputerViewStatus::Ended)).default_index(2)
    });
    assert_eq!(slider_value(&mut s).as_deref(), Some("Step 3 of 5: Click 2"));
    act(&mut s, move || frames.update(|f| drop(f.remove(0))));
    assert_eq!(
        slider_value(&mut s).as_deref(),
        Some("Step 2 of 4: Click 2"),
        "still on the frame it showed"
    );
    act(&mut s, move || frames.update(|f| f.insert(0, shots(1).remove(0))));
    assert_eq!(slider_value(&mut s).as_deref(), Some("Step 3 of 5: Click 2"));
    // The held frame itself goes: the playhead stays where it was, within the frames.
    act(&mut s, move || frames.update(|f| f.retain(|x| x.id != "f2")));
    assert_eq!(slider_value(&mut s).as_deref(), Some("Step 3 of 4: Click 3"));
}

#[test]
fn computer_view_states_show_their_words_and_buttons() {
    let (mut s, status) = rig(900, 900, ComputerViewStatus::Connecting, |st| {
        computer_view(move || {
            let frames = if st.get() == ComputerViewStatus::Connecting {
                Vec::new()
            } else {
                shots(2)
            };
            ComputerViewProps::new(frames, st.get())
                .paused_reason(Some("Enter the password yourself.".to_owned()))
                .error_text(Some("Check the sandbox.".to_owned()))
        })
        .on_take_over(|| {})
        .on_hand_back(|| {})
        .on_reconnect(|| {})
    });
    assert!(shows(&s, "Connecting to the browser\u{2026}") && !has(&s, "computer-view-scrubber"));
    // The props closure builds its frames (and their screens) again on every read.
    act(&mut s, move || status.set(ComputerViewStatus::Paused));
    assert!(shows(&s, "Enter the password yourself.") && has(&s, "computer-view-paused-take-over"));
    assert!(
        with_role(&mut s, "Status")
            .iter()
            .any(|h| h.label.as_deref() == Some("Waiting for you"))
    );
    act(&mut s, move || status.set(ComputerViewStatus::User));
    assert!(has(&s, "computer-view-hand-back") && !has(&s, "computer-view-take-over"));
    assert!(
        !has(&s, "computer-view-cursor"),
        "the agent's cursor hides while you drive"
    );
    act(&mut s, move || status.set(ComputerViewStatus::Error));
    assert!(has(&s, "computer-view-reconnect") && shows(&s, "Check the sandbox."));
    assert!(
        with_role(&mut s, "Alert")
            .iter()
            .any(|h| h.label.as_deref() == Some("Lost the connection to the browser"))
    );
}

// --- gallery ----------------------------------------------------------------------------------------------------

#[test]
fn runs_gallery_pages_play_their_scripts() {
    for page in chatcn::gallery::runs::PAGES {
        let mut s = mount_sized(960, 1_200, page.render);
        (page.script)(&mut s).unwrap_or_else(|e| panic!("runs / {}: {e}", page.name));
    }
}
