//! Safety elements, as a user meets them: the risk badge, meter and gate, the undo window, stop all, access scope,
//! the why card, the refusal, the content gate, the AI label, the PII chips and the report dialog.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]
#![expect(
    clippy::disallowed_types,
    reason = "each rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use crate::support;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use chatcn::computer_use::HOLD_MS;
use chatcn::safety::*;
use gui::component::once;
use gui::prelude::*;
use gui::{NamedKey, Signal};
use support::*;

/// `make` mounted with a signal the test drives.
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

fn down_on(s: &mut gui::Scenario, name: &str) -> (f32, f32) {
    let b = bounds(s, name).expect("a node to hold");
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

/// Hold Enter on what has focus for `ms`: the first key-down, then auto-repeat after its initial delay.
fn hold_enter(s: &mut gui::Scenario, ms: u64) {
    press(s, NamedKey::Enter);
    step(s, 300);
    for _ in (300..ms).step_by(40) {
        press(s, NamedKey::Enter);
        step(s, 40);
    }
}

// --- risk badge ---------------------------------------------------------------------------------------------------

#[test]
fn risk_badge_says_its_level_in_words_for_every_variant() {
    let mut s = mount(|| {
        gui::div()
            .child(risk_badge(RiskBadgeProps::new(RiskLevel::High)))
            .child(risk_badge(
                RiskBadgeProps::new(RiskLevel::Low).variant(RiskBadgeVariant::Glyph),
            ))
    });
    assert!(shows(&s, "High risk"));
    let images = with_role(&mut s, "Image");
    assert!(
        images.iter().any(|h| h.label.as_deref() == Some("Low risk")),
        "{images:?}"
    );
}

#[test]
fn risk_badge_with_a_reason_opens_it_by_key() {
    let mut s = mount(|| {
        risk_badge(
            RiskBadgeProps::new(RiskLevel::High)
                .reason(Some("Moves money.".to_owned()))
                .factors(vec!["Spends money".into()]),
        )
    });
    assert!(!has(&s, "risk-badge-reasons"));
    click(&mut s, "risk-badge-trigger");
    assert!(has(&s, "risk-badge-reasons"));
    assert!(shows(&s, "Moves money."));
    press(&mut s, NamedKey::Escape);
    step(&mut s, 300);
    assert!(!has(&s, "risk-badge-reasons"));
}

#[test]
fn risk_meter_names_the_level_and_factors() {
    let mut s = mount(|| {
        risk_meter(RiskMeterProps::new(RiskLevel::Medium).factors(vec![RiskFactor::new("Writes 12 records", Some(2))]))
    });
    let img = with_role(&mut s, "Image");
    assert!(
        img.iter()
            .any(|h| h.label.as_deref() == Some("Medium risk: Writes 12 records (weight 2)")),
        "{img:?}"
    );
}

fn gate_rig(level: RiskLevel) -> (gui::Scenario, Log<&'static str>, Signal<RiskLevel>) {
    let heard: Log<&'static str> = Rc::default();
    let h = heard.clone();
    let (s, lv) = rig(640, 480, level, move |lv| {
        let (a, d) = (h.clone(), h.clone());
        risk_gate(move || {
            let (a, d) = (a.clone(), d.clone());
            RiskGateProps::new(lv.get(), "Pay Tallis Freight")
                .on_approve(move || a.borrow_mut().push("approve"))
                .on_deny(move || d.borrow_mut().push("deny"))
        })
    });
    (s, heard, lv)
}

#[test]
fn risk_gate_approves_on_one_click_below_high_and_only_once() {
    let (mut s, heard, _) = gate_rig(RiskLevel::Medium);
    click(&mut s, "risk-gate-approve");
    assert_eq!(*heard.borrow(), ["approve"]);
    assert!(!has(&s, "risk-gate-approve"));
    assert_eq!(text_in(&s, "risk-gate-result").as_deref(), Some("Approved"));
}

#[test]
fn risk_gate_at_high_risk_never_approves_on_a_click_and_approves_after_a_full_hold() {
    let (mut s, heard, _) = gate_rig(RiskLevel::High);
    assert!(!has(&s, "risk-gate-approve"));
    click(&mut s, "risk-gate-hold");
    step(&mut s, 2_000);
    assert!(heard.borrow().is_empty(), "a click is not a hold");
    let at = down_on(&mut s, "risk-gate-hold");
    step(&mut s, 600);
    let_go(&mut s, at);
    step(&mut s, 2_000);
    assert!(heard.borrow().is_empty(), "let go early");
    let at = down_on(&mut s, "risk-gate-hold");
    step(&mut s, HOLD_MS + 20);
    let_go(&mut s, at);
    assert_eq!(*heard.borrow(), ["approve"]);
}

#[test]
fn risk_gate_hold_by_key_needs_the_key_held_and_a_tap_never_approves() {
    let (mut s, heard, _) = gate_rig(RiskLevel::High);
    click(&mut s, "risk-gate-hold");
    press(&mut s, NamedKey::Enter);
    step(&mut s, 3_000);
    assert!(heard.borrow().is_empty(), "a tap of Enter does not approve");
    hold_enter(&mut s, 600);
    step(&mut s, 3_000);
    assert!(heard.borrow().is_empty(), "let go early");
    hold_enter(&mut s, HOLD_MS + 200);
    assert_eq!(*heard.borrow(), ["approve"]);
}

#[test]
fn risk_gate_follows_a_level_its_props_change_while_mounted() {
    let (mut s, heard, lv) = gate_rig(RiskLevel::Low);
    assert!(has(&s, "risk-gate-approve"));
    act(&mut s, || lv.set(RiskLevel::High));
    assert!(!has(&s, "risk-gate-approve"));
    assert!(has(&s, "risk-gate-hold"));
    click(&mut s, "risk-gate-deny");
    assert_eq!(*heard.borrow(), ["deny"]);
}

// --- undo window --------------------------------------------------------------------------------------------------

fn undo_rig(answer: Option<&'static str>) -> (gui::Scenario, Log<&'static str>, Signal<bool>) {
    let heard: Log<&'static str> = Rc::default();
    let h = heard.clone();
    let (s, paused) = rig(640, 300, false, move |paused| {
        let (u, e) = (h.clone(), h.clone());
        undo_window(move || {
            let (u, e) = (u.clone(), e.clone());
            UndoWindowProps::new("Archived 214 newsletters")
                .duration(10)
                .paused(paused.get())
                .on_undo(move |reply| {
                    u.borrow_mut().push("undo");
                    match answer {
                        Some(why) => reply.failed(why),
                        None => reply.done(()),
                    }
                })
                .on_expire(move || e.borrow_mut().push("expire"))
        })
    });
    (s, heard, paused)
}

#[test]
fn undo_window_expires_at_its_deadline_once_and_then_refuses_undo() {
    let (mut s, heard, _) = undo_rig(None);
    assert!(shows(&s, "10 s"));
    step(&mut s, 9_900);
    assert!(heard.borrow().is_empty());
    step(&mut s, 200);
    assert_eq!(*heard.borrow(), ["expire"]);
    assert!(!has(&s, "undo-window-undo"));
    assert!(text_in(&s, "undo-window-line").is_some_and(|t| t.contains("Done.")));
}

#[test]
fn undo_window_undoes_once_and_settles_into_the_undone_line() {
    let (mut s, heard, _) = undo_rig(None);
    step(&mut s, 3_000);
    click(&mut s, "undo-window-undo");
    assert_eq!(*heard.borrow(), ["undo"]);
    assert!(text_in(&s, "undo-window-line").is_some_and(|t| t.contains("Undone")));
    step(&mut s, 20_000);
    assert_eq!(*heard.borrow(), ["undo"], "an undone window never expires");
}

#[test]
fn undo_window_pauses_while_paused_and_resumes_from_what_was_left() {
    let (mut s, heard, paused) = undo_rig(None);
    step(&mut s, 4_000);
    act(&mut s, || paused.set(true));
    assert!(has(&s, "undo-window-paused"));
    step(&mut s, 30_000);
    assert!(heard.borrow().is_empty(), "paused: no expiry");
    act(&mut s, || paused.set(false));
    step(&mut s, 5_900);
    assert!(heard.borrow().is_empty());
    step(&mut s, 200);
    assert_eq!(*heard.borrow(), ["expire"]);
}

#[test]
fn undo_window_failure_shows_why_and_try_again_reaches_the_app_each_time() {
    let (mut s, heard, _) = undo_rig(Some("The change could not be reversed."));
    click(&mut s, "undo-window-undo");
    assert!(shows(&s, "Could not undo"));
    click(&mut s, "undo-window-retry");
    click(&mut s, "undo-window-retry");
    assert_eq!(
        *heard.borrow(),
        ["undo", "undo", "undo"],
        "the same answer again still hears the next press"
    );
}

#[test]
fn undo_window_tells_readers_the_seconds_left_in_words() {
    let (mut s, _, _) = undo_rig(None);
    let status = with_role(&mut s, "Status");
    assert!(!status.is_empty());
    assert!(
        texts(&s).iter().any(|t| t == "10 seconds left to undo"),
        "{:?}",
        texts(&s)
    );
}

// --- stop all -----------------------------------------------------------------------------------------------------

fn agents() -> Vec<RunningAgent> {
    vec![
        RunningAgent::new("a", "Inbox triage", "Archiving"),
        RunningAgent::new("b", "Vendor outreach", "Sending quote 3"),
    ]
}

fn stop_rig(fail: bool) -> (gui::Scenario, Log<Vec<String>>) {
    let heard: Log<Vec<String>> = Rc::default();
    let h = heard.clone();
    let (s, _) = rig(800, 600, (), move |_| {
        let h = h.clone();
        stop_all(
            StopAllProps::new(agents())
                .variant(StopAllVariant::Bar)
                .on_stop(move |ids, reply| {
                    h.borrow_mut().push(ids.clone());
                    if fail {
                        reply.failed("The host did not answer.");
                    } else {
                        reply.done(
                            StopAllResult::new(vec!["a".to_owned()])
                                .kept(vec![KeptChange::new("Quote 3 was sent", "Email cannot be unsent")]),
                        );
                    }
                }),
        )
    });
    (s, heard)
}

#[test]
fn stop_all_confirm_names_each_agent_and_the_receipt_reports_what_still_runs() {
    let (mut s, heard) = stop_rig(false);
    click(&mut s, "stop-all-trigger");
    assert_eq!(count(&s, "stop-all-row"), 2);
    assert!(shows(&s, "Sending quote 3"));
    click(&mut s, "stop-all-confirm");
    assert_eq!(*heard.borrow(), [vec!["a".to_owned(), "b".to_owned()]]);
    assert_eq!(count(&s, "stop-all-tick"), 1);
    assert_eq!(
        count(&s, "stop-all-still-running"),
        1,
        "an id missing from stopped still runs"
    );
    assert!(has(&s, "stop-all-kept"));
    assert_eq!(text_in(&s, "stop-all-title").as_deref(), Some("Stopped 1 of 2 agents"));
}

#[test]
fn stop_all_failure_shows_the_error_and_try_again_reaches_the_app() {
    let (mut s, heard) = stop_rig(true);
    click(&mut s, "stop-all-trigger");
    click(&mut s, "stop-all-confirm");
    assert!(has(&s, "stop-all-error"));
    click(&mut s, "stop-all-confirm");
    assert_eq!(heard.borrow().len(), 2);
}

#[test]
fn stop_all_escape_keeps_them_running() {
    let (mut s, heard) = stop_rig(false);
    click(&mut s, "stop-all-trigger");
    assert!(has(&s, "stop-all-panel"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "stop-all-panel"));
    assert!(heard.borrow().is_empty());
}

#[test]
fn stop_all_with_nothing_running_is_disabled_in_place() {
    let mut s = mount(|| stop_all(StopAllProps::new(Vec::new())));
    click(&mut s, "stop-all-trigger");
    assert!(!has(&s, "stop-all-panel"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("Nothing running") && b.disabled)
    );
}

// --- access scope -------------------------------------------------------------------------------------------------

fn grants() -> Vec<Grant> {
    vec![
        Grant::new("mail", "Mail", Reach::Write),
        Grant::new("cal", "Calendar", Reach::Read),
        Grant::new("card", "Card", Reach::Act),
    ]
}

#[test]
fn access_scope_line_names_and_counts_and_expands_by_key() {
    let mut s = mount(|| access_scope(AccessScopeProps::new(grants())));
    assert_eq!(
        text_in(&s, "access-scope-names").as_deref(),
        Some("Mail, Calendar and Card")
    );
    assert_eq!(
        text_in(&s, "access-scope-count").as_deref(),
        Some("2 can change things")
    );
    assert!(with_role(&mut s, "Button").iter().any(|b| b.expanded == Some(false)));
    click(&mut s, "access-scope-line");
    assert_eq!(count(&s, "access-scope-grant"), 3);
    press(&mut s, NamedKey::Enter);
    assert_eq!(count(&s, "access-scope-grant"), 0);
}

#[test]
fn access_scope_revoke_strikes_through_and_a_failure_keeps_the_grant() {
    let fail = Rc::new(std::cell::Cell::new(true));
    let f = fail.clone();
    let mut s = mount(move || {
        let f = f.clone();
        access_scope(AccessScopeProps::new(grants()).on_revoke(move |_, reply| {
            if f.get() {
                reply.failed("Mail did not answer.");
            } else {
                reply.done();
            }
        }))
        .default_open(true)
    });
    click(&mut s, "access-scope-revoke");
    assert!(has(&s, "access-scope-error"));
    assert!(!has(&s, "access-scope-revoked"));
    fail.set(false);
    click(&mut s, "access-scope-revoke");
    assert_eq!(count(&s, "access-scope-revoked"), 1);
    assert!(!has(&s, "access-scope-error"));
    assert_eq!(text_in(&s, "access-scope-names").as_deref(), Some("Calendar and Card"));
}

#[test]
fn access_scope_revoke_holds_only_for_the_grant_as_it_was() {
    let (mut s, gs) = rig(640, 480, grants(), |gs| {
        access_scope(move || AccessScopeProps::new(gs.get()).on_revoke(|_, reply| reply.done())).default_open(true)
    });
    click(&mut s, "access-scope-revoke");
    assert_eq!(count(&s, "access-scope-revoked"), 1);
    act(&mut s, || {
        gs.update(|g| {
            if let Some(m) = g.first_mut() {
                *m = Grant::new("mail", "Mail", Reach::Read);
            }
        });
    });
    assert_eq!(
        count(&s, "access-scope-revoked"),
        0,
        "a grant given again is live again"
    );
}

// --- why card -----------------------------------------------------------------------------------------------------

#[test]
fn why_card_inline_chain_ends_in_the_action_and_says_what_is_missing() {
    let mut s = mount(|| why_card(WhyCardProps::new("Archived the thread.").variant(WhyVariant::Inline)));
    assert!(!has(&s, "why-card-chain"));
    click(&mut s, "why-card-trigger");
    assert!(has(&s, "why-card-chain"));
    assert!(shows(&s, "No instruction. The agent acted on its own plan."));
    assert!(shows(&s, "Nothing recorded. The trace for this step is empty."));
    assert_eq!(text_in(&s, "why-card-action").as_deref(), Some("Archived the thread."));
    assert!(with_role(&mut s, "Button").iter().any(|b| b.expanded == Some(true)));
}

#[test]
fn why_card_counts_reasons_and_opens_from_the_popover_trigger() {
    let mut s = mount(|| {
        why_card(
            WhyCardProps::new("Drafted")
                .instruction(Some(WhyInstruction::new("Check first", None)))
                .rule(Some(WhyRule::new("Ask first", Some("mail.send.external".to_owned())))),
        )
    });
    assert_eq!(text_in(&s, "why-card-count").as_deref(), Some("2"));
    click(&mut s, "why-card-trigger");
    assert_eq!(text_in(&s, "why-card-rule-id").as_deref(), Some("mail.send.external"));
    press(&mut s, NamedKey::Escape);
    step(&mut s, 300);
    assert!(!has(&s, "why-card-chain"));
}

// --- refusal ------------------------------------------------------------------------------------------------------

#[test]
fn refusal_alternative_runs_once_shows_the_check_and_a_failure_can_be_retried() {
    let heard: Log<()> = Rc::default();
    let fail = Rc::new(std::cell::Cell::new(true));
    let (h, f) = (heard.clone(), fail.clone());
    let mut s = mount(move || {
        let (h, f) = (h.clone(), f.clone());
        refusal_message(RefusalMessageProps::new("I can't look that up.").alternative(Some(
            RefusalAlternative::new("Draft a public reply").on_select(move |reply| {
                h.borrow_mut().push(());
                if f.get() {
                    reply.failed("It did not go through.");
                } else {
                    reply.done(());
                }
            }),
        )))
    });
    click(&mut s, "refusal-message-alternative");
    assert!(has(&s, "refusal-message-error"));
    fail.set(false);
    click(&mut s, "refusal-message-alternative");
    assert!(has(&s, "refusal-message-check"));
    click(&mut s, "refusal-message-alternative");
    assert_eq!(heard.borrow().len(), 2, "done: no third run");
}

#[test]
fn refusal_partial_ledger_prefixes_done_and_skipped_for_readers() {
    let s = mount(|| {
        refusal_message(
            RefusalMessageProps::new("I didn't text a personal number.")
                .partial(Some(RefusalPartial::new("Drafted 3 of 4", "Skipped one"))),
        )
    });
    let t = texts(&s);
    assert!(
        t.iter().any(|x| x == "Done:") && t.iter().any(|x| x == "Skipped:"),
        "{t:?}"
    );
}

// --- content gate -------------------------------------------------------------------------------------------------

#[test]
fn content_gate_keeps_covered_content_inert_until_view() {
    let clicks: Log<()> = Rc::default();
    let c2 = clicks.clone();
    let mut s = mount(move || {
        let c2 = c2.clone();
        content_gate(ContentGateProps::new("A spoiler")).child(
            gui::div()
                .named("behind")
                .role(gui::Role::Button)
                .focusable()
                .width(200.0)
                .height(100.0)
                .on_click(move |_| c2.borrow_mut().push(())),
        )
    });
    assert!(
        with_role(&mut s, "Region")
            .iter()
            .any(|r| r.label.as_deref() == Some("A spoiler"))
    );
    click(&mut s, "behind");
    assert!(clicks.borrow().is_empty(), "covered: no clicks behind");
    click(&mut s, "content-gate-view");
    step(&mut s, 400);
    click(&mut s, "behind");
    assert_eq!(clicks.borrow().len(), 1);
    click(&mut s, "content-gate-hide");
    assert!(has(&s, "content-gate-cover"));
}

#[test]
fn content_gate_keep_hidden_is_a_choice_with_show_anyway() {
    let mut s = mount(|| content_gate(ContentGateProps::new("Close up of a bear")).child(gui::text("bear")));
    click(&mut s, "content-gate-keep");
    assert_eq!(
        text_in(&s, "content-gate-hidden").as_deref(),
        Some("Hidden: close up of a bear")
    );
    click(&mut s, "content-gate-show");
    step(&mut s, 400);
    assert!(!has(&s, "content-gate-cover"));
}

// --- ai label -----------------------------------------------------------------------------------------------------

#[test]
fn ai_label_small_says_ai_but_readers_hear_the_full_label() {
    let mut s = mount(|| {
        ai_label(
            AiLabelProps::new(AiKind::Assisted)
                .size(AiSize::Sm)
                .details(Some(AiDetails::new(Some("Claude".to_owned())).model_share(Some(0.625)))),
        )
    });
    assert!(shows(&s, "AI"));
    assert!(
        with_role(&mut s, "Button")
            .iter()
            .any(|b| b.label.as_deref() == Some("AI assisted, Claude"))
    );
    click(&mut s, "ai-label-trigger");
    assert!(
        with_role(&mut s, "Image")
            .iter()
            .any(|b| b.label.as_deref() == Some("The model wrote 63%, people 37%"))
    );
}

#[test]
fn ai_attribution_switch_shows_the_split_by_characters() {
    let mut s = mount(|| {
        ai_attribution(AiAttributionProps::new(vec![vec![
            AiSegment::new("abcd", AiAuthor::Person),
            AiSegment::new("efgh", AiAuthor::Model),
        ]]))
    });
    assert!(!has(&s, "ai-attribution-bar"));
    click(&mut s, "ai-attribution-switch");
    assert!(
        with_role(&mut s, "Image")
            .iter()
            .any(|b| b.label.as_deref() == Some("The model wrote 50%, people 50%"))
    );
}

// --- pii chip -----------------------------------------------------------------------------------------------------

fn pii() -> Vec<PiiItem> {
    vec![
        PiiItem::new("p", PiiKind::Phone, "+44 7700 900412"),
        PiiItem::new("m", PiiKind::Email, "ines@fastpost.net"),
    ]
}

fn pii_rig() -> (gui::Scenario, Signal<Vec<PiiItem>>) {
    rig(640, 480, pii(), |items| {
        pii_provider(move || PiiProviderProps::new(items.get()))
            .child(pii_summary(PiiSummaryProps::default()))
            .child(gui::component::each(
                move || items.get(),
                |i: &PiiItem| i.id.clone(),
                |item| {
                    // The chip follows its row: a new value under the same key reaches it.
                    pii_chip(move || {
                        let i = item.item();
                        PiiChipProps::new(i.id, i.kind, i.value)
                    })
                },
            ))
    })
}

#[test]
fn pii_redact_all_hides_every_value_from_paint_and_readers_and_undo_brings_them_back() {
    let (mut s, _) = pii_rig();
    assert_eq!(text_in(&s, "pii-summary-count").as_deref(), Some("2 personal details"));
    click(&mut s, "pii-summary-redact-all");
    assert_eq!(count(&s, "pii-chip-bar"), 2);
    let heard = heard(&mut s);
    assert!(
        heard
            .iter()
            .all(|h| !h.label.as_deref().is_some_and(|l| l.contains("7700"))),
        "the redacted value is never read"
    );
    assert!(
        heard
            .iter()
            .any(|h| h.label.as_deref() == Some("Redacted phone number"))
    );
    assert_eq!(text_in(&s, "pii-summary-count").as_deref(), Some("2 of 2"));
    click(&mut s, "pii-summary-undo");
    assert_eq!(count(&s, "pii-chip-bar"), 0);
}

#[test]
fn pii_chip_decision_is_keyed_by_the_value_so_a_new_value_needs_review_again() {
    let (mut s, items) = pii_rig();
    click(&mut s, "pii-chip");
    click(&mut s, "pii-chip-keep");
    assert_eq!(count(&s, "pii-chip-kept"), 1);
    assert_eq!(text_in(&s, "pii-summary-count").as_deref(), Some("1 personal detail"));
    act(&mut s, || {
        items.update(|v| {
            if let Some(p) = v.first_mut() {
                *p = PiiItem::new("p", PiiKind::Phone, "+44 7700 900999");
            }
        });
    });
    assert_eq!(count(&s, "pii-chip-kept"), 0);
    assert_eq!(text_in(&s, "pii-summary-count").as_deref(), Some("2 personal details"));
}

// --- report dialog ------------------------------------------------------------------------------------------------

fn report_rig(fail: bool) -> (gui::Scenario, Log<ReportRequest>) {
    let heard: Log<ReportRequest> = Rc::default();
    let h = heard.clone();
    let (s, _) = rig(900, 900, (), move |_| {
        let h = h.clone();
        report_dialog(
            ReportDialogProps::new("Cold brew keeps. A study found X, so drink.")
                .selection(Some("A study found X".to_owned()))
                .max_note(5)
                .on_submit(move |r, reply| {
                    h.borrow_mut().push(r);
                    if fail {
                        reply.failed("You're offline.");
                    } else {
                        reply.done(ReportReceipt::new("RPT-1"));
                    }
                }),
        )
    });
    (s, heard)
}

#[test]
fn report_dialog_sends_only_after_a_category_and_ends_on_a_receipt() {
    let (mut s, heard) = report_rig(false);
    click(&mut s, "report-dialog-trigger");
    step(&mut s, 400);
    click(&mut s, "report-dialog-send");
    assert!(heard.borrow().is_empty(), "no category: send is disabled");
    assert!(text_in(&s, "report-dialog-selection").is_some_and(|t| t.contains("A study found X")));
    click(&mut s, "radio-group-item");
    click(&mut s, "report-dialog-send");
    let sent = heard.borrow().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent.first().map(|r| r.excerpt.as_str()), Some("A study found X"));
    assert!(sent.first().is_some_and(|r| r.selection_only));
    assert_eq!(
        text_in(&s, "report-dialog-reference").as_deref(),
        Some("Reference RPT-1")
    );
}

#[test]
fn report_dialog_note_is_clamped_and_a_failed_send_can_be_sent_again() {
    let (mut s, heard) = report_rig(true);
    click(&mut s, "report-dialog-trigger");
    step(&mut s, 400);
    click(&mut s, "radio-group-item");
    click(&mut s, "report-dialog-note");
    type_text(&mut s, "abcdefgh");
    assert_eq!(text_in(&s, "report-dialog-count").as_deref(), Some("5 / 5"));
    click(&mut s, "report-dialog-send");
    assert!(has(&s, "report-dialog-error"));
    click(&mut s, "report-dialog-send");
    assert_eq!(heard.borrow().len(), 2);
    assert!(heard.borrow().iter().all(|r| r.note == "abcde"));
}
