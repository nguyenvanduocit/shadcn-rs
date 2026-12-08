//! B31 Apps SDK scenarios. These use the shared headless widget harness.
use crate::support::{act, click, has, mount, mount_sized, press, shows, step, text_in};
use chatcn::apps_sdk::*;
use gui::prelude::*;
use gui::{NamedKey, Signal};
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
    time::{Duration, UNIX_EPOCH},
};

#[test]
fn stock_quote_scrubs_and_clears_the_measure() {
    let mut s = mount(|| {
        stock_quote(
            StockQuoteProps::default()
                .price(Some(12.0))
                .previous_close(Some(10.0))
                .series(std::collections::BTreeMap::from([(
                    "1D".to_owned(),
                    vec![StockPoint { t: 1, v: 10.0 }, StockPoint { t: 2, v: 12.0 }],
                )])),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::Home);
    assert!(shows(&s, "1 · 10.00"));
    press(&mut s, NamedKey::Escape);
    assert!(shows(&s, "↑ up +2.00 · +20.00%"));
}

#[test]
fn email_draft_undo_cancels_delivery_and_can_resend() {
    let sent = Rc::new(Cell::new(0_u32));
    let calls = sent.clone();
    let mut s = mount(move || {
        email_draft(
            EmailDraftProps::default()
                .undo_seconds(1)
                .value(gui::Bind::default_value(EmailDraftValue {
                    to: vec![EmailRecipient {
                        email: "lee@example.test".into(),
                        name: None,
                    }],
                    subject: "Notes".into(),
                    body: "Ready for review.".into(),
                    ..Default::default()
                }))
                .on_send(move |(_, reply)| {
                    calls.set(calls.get().saturating_add(1));
                    reply.done(None);
                }),
        )
    });
    click(&mut s, "email-send");
    click(&mut s, "email-undo");
    step(&mut s, 1200);
    assert_eq!(sent.get(), 0);
    click(&mut s, "email-send");
    step(&mut s, 1200);
    assert_eq!(sent.get(), 1);
    assert!(shows(&s, "Sent"));
}

#[test]
fn oauth_connect_submits_only_selected_and_required_scopes_once() {
    let sent = Rc::new(OnceCell::new());
    let record = sent.clone();
    let calls = Rc::new(Cell::new(0_u32));
    let count = calls.clone();
    let mut s = mount(move || {
        let record = record.clone();
        oauth_connect(
            OAuthConnectProps::default()
                .scopes(vec![
                    OAuthScope {
                        id: "read".into(),
                        label: "Read".into(),
                        required: true,
                        ..Default::default()
                    },
                    OAuthScope {
                        id: "write".into(),
                        label: "Write".into(),
                        ..Default::default()
                    },
                ])
                .value(Some(gui::Bind::default_value(Vec::new())))
                .on_connect(move |scopes| {
                    count.set(count.get().saturating_add(1));
                    record.get_or_init(|| scopes);
                }),
        )
    });
    click(&mut s, "oauth-connect-confirm");
    click(&mut s, "oauth-connect-confirm");
    assert_eq!(sent.get(), Some(&vec!["read".to_owned()]));
    assert_eq!(calls.get(), 1);
}

#[test]
fn kanban_widget_advance_moves_the_task_into_done() {
    let mut s = mount(|| {
        kanban_widget(
            KanbanWidgetProps::default()
                .columns(vec![
                    KanbanColumn {
                        id: "todo".into(),
                        title: "To do".into(),
                        limit: None,
                    },
                    KanbanColumn {
                        id: "done".into(),
                        title: "Done".into(),
                        limit: None,
                    },
                ])
                .tasks(gui::Bind::default_value(vec![KanbanTask {
                    id: "notes".into(),
                    title: "Write notes".into(),
                    column: "todo".into(),
                    ..Default::default()
                }])),
        )
    });
    assert!(shows(&s, "1 tasks · 0 done"));
    click(&mut s, "kanban-advance");
    assert!(shows(&s, "1 tasks · 1 done"));
}

#[test]
fn score_card_names_the_selected_event() {
    let mut s = mount(|| {
        score_card(
            ScoreCardProps::default()
                .home(ScoreTeam {
                    name: "Harbour".into(),
                    score: Some(1),
                    ..Default::default()
                })
                .away(ScoreTeam {
                    name: "Bay".into(),
                    score: Some(0),
                    ..Default::default()
                })
                .events(vec![ScoreEvent {
                    id: "open".into(),
                    minute: 21,
                    added: 0,
                    home: true,
                    kind: ScoreEventKind::Goal,
                    player: "Sam".into(),
                    detail: "Opening goal".into(),
                }]),
        )
    });
    click(&mut s, "score-event-mark");
    assert!(shows(&s, "21′ · Goal · Sam · Harbour Opening goal"));
}

#[test]
fn recipe_card_rescales_method_and_ingredients_together() {
    let mut s = mount(|| {
        recipe_card(
            RecipeCardProps::default()
                .ingredients(vec![RecipeIngredient {
                    id: "rice".into(),
                    name: "Rice".into(),
                    amount: Some(200.0),
                    unit: "g".into(),
                    ..Default::default()
                }])
                .steps(vec![RecipeStep {
                    id: "soak".into(),
                    text: "Rinse {rice}.".into(),
                    ..Default::default()
                }]),
        )
    });
    assert!(shows(&s, "Rinse 200 g."));
    click(&mut s, "recipe-more");
    assert!(shows(&s, "Rinse 250 g."));
    assert!(shows(&s, "Rice · 250 g"));
}

#[test]
fn countdown_widget_pauses_without_consuming_remaining_seconds() {
    let mut s = mount(|| countdown_widget(CountdownWidgetProps::default().duration(gui::Bind::default_value(60))));
    click(&mut s, "countdown-start");
    step(&mut s, 1100);
    click(&mut s, "countdown-start");
    let before = text_in(&s, "countdown-digits");
    assert_eq!(before.as_deref(), Some("00:59"));
    step(&mut s, 3000);
    assert_eq!(text_in(&s, "countdown-digits"), before);
}

#[test]
fn countdown_widget_reaches_a_changed_wall_clock_target_without_a_running_tape() {
    let time = Rc::new(OnceCell::new());
    let capture = time.clone();
    let mut s = mount(move || {
        let now = Signal::new(UNIX_EPOCH);
        capture.get_or_init(|| now);
        countdown_widget(
            CountdownWidgetProps::default()
                .mode(CountdownMode::Until)
                .target(UNIX_EPOCH.checked_add(Duration::from_secs(60)))
                .now(move || Some(now.get())),
        )
    });
    assert!(shows(&s, "0d 01:00"));
    assert!(time.get().is_some());
    let Some(now) = time.get().copied() else {
        return;
    };
    act(&mut s, || {
        if let Some(next) = UNIX_EPOCH.checked_add(Duration::from_secs(61)) {
            now.set(next);
        }
    });
    assert!(shows(&s, "Time arrived"));
}

#[test]
fn chess_board_plays_a_legal_suggestion_with_san() {
    let result = Rc::new(OnceCell::new());
    let capture = result.clone();
    let mut s = mount(move || {
        chess_board(
            ChessBoardProps::default()
                .suggestion(Some("e2e4".into()))
                .on_move(move |message| {
                    capture.get_or_init(|| message);
                }),
        )
    });
    click(&mut s, "chess-play-suggestion");
    assert_eq!(result.get().map(|m| m.san.as_str()), Some("e4"));
    assert!(shows(&s, "Black to move"));
}

#[test]
fn chess_board_replays_mate_and_refuses_illegal_history() {
    let s = mount(|| {
        chess_board(ChessBoardProps::default().moves(gui::Bind::default_value(
            ["f2f3", "e7e5", "g2g4", "d8h4", "e1e2"].map(str::to_owned).to_vec(),
        )))
    });
    assert!(shows(&s, "Checkmate · Black wins"));
    assert!(shows(&s, "Invalid move in history: e1e2"));
}

#[test]
fn seat_map_swaps_to_the_next_seat_at_a_cap_of_one() {
    let mut s = mount(|| {
        seat_map(
            SeatMapProps::default()
                .rows(vec![SeatMapRow {
                    id: "8".into(),
                    label: "8".into(),
                    exit: false,
                    seats: vec![
                        Some(SeatMapSeat {
                            id: "8A".into(),
                            label: "8A".into(),
                            tier: "standard".into(),
                            ..Default::default()
                        }),
                        None,
                        Some(SeatMapSeat {
                            id: "8C".into(),
                            label: "8C".into(),
                            tier: "standard".into(),
                            ..Default::default()
                        }),
                    ],
                }])
                .tiers(vec![SeatMapTier {
                    id: "standard".into(),
                    label: "Standard".into(),
                    price: 500,
                }])
                .value(gui::Bind::default_value(vec!["8A".into()])),
        )
    });
    press(&mut s, NamedKey::Tab);
    press(&mut s, NamedKey::ArrowRight);
    press(&mut s, NamedKey::Space);
    assert_eq!(text_in(&s, "seat-map-summary").as_deref(), Some("8C · 5.00 EUR"));
}

#[test]
fn instant_checkout_quotes_delivery_tax_and_rejects_overflow() {
    let coffee = CheckoutLine {
        id: "coffee".into(),
        title: "Coffee".into(),
        detail: String::new(),
        price: 999,
        quantity: 2,
        image: None,
    };
    let shipping = CheckoutShipping {
        id: "post".into(),
        price: 101,
        ..Default::default()
    };
    let result = quote_checkout(std::slice::from_ref(&coffee), &shipping, "cash", 2000, "EUR");
    assert_eq!(
        result.as_ref().map(|q| (q.subtotal, q.shipping, q.tax, q.total)),
        Some((1998, 101, 420, 2519))
    );
    assert_eq!(
        quote_checkout(
            &[CheckoutLine {
                price: u64::MAX,
                ..coffee
            }],
            &shipping,
            "cash",
            2000,
            "EUR"
        ),
        None
    );
}

#[test]
fn instant_checkout_confirm_is_held_until_the_status_changes() {
    let sent = Rc::new(Cell::new(0_u32));
    let capture = sent.clone();
    let mut s = mount(move || {
        instant_checkout(
            InstantCheckoutProps::default()
                .lines(vec![CheckoutLine {
                    id: "x".into(),
                    title: "Coffee".into(),
                    detail: String::new(),
                    price: 100,
                    quantity: 1,
                    image: None,
                }])
                .shipping_options(vec![CheckoutShipping {
                    id: "post".into(),
                    label: "Post".into(),
                    ..Default::default()
                }])
                .payments(vec![CheckoutPayment {
                    id: "card".into(),
                    label: "Card ending 9191".into(),
                    ..Default::default()
                }])
                .on_confirm(move |quote| {
                    assert_eq!(quote.total, 100);
                    capture.set(capture.get().saturating_add(1));
                }),
        )
    });
    click(&mut s, "checkout-pay");
    click(&mut s, "checkout-pay");
    assert_eq!(sent.get(), 1);
}

#[test]
fn delegated_payment_revoke_requires_a_second_press_before_expiry() {
    let revoked = Rc::new(Cell::new(0_u32));
    let capture = revoked.clone();
    let mut s = mount(move || {
        delegated_payment(
            DelegatedPaymentProps::default()
                .status(DelegatedStatus::Active)
                .token_id("full-token-1234".to_owned())
                .on_revoke(move |()| capture.set(capture.get().saturating_add(1))),
        )
    });
    assert!(!crate::support::texts(&s).iter().any(|text| text.contains("full-token")));
    click(&mut s, "delegated-revoke");
    step(&mut s, 4100);
    click(&mut s, "delegated-revoke");
    assert_eq!(revoked.get(), 0);
    click(&mut s, "delegated-revoke");
    assert_eq!(revoked.get(), 1);
}

#[test]
fn delegated_payment_token_replacement_disarms_revoke() {
    let token_slot = Rc::new(OnceCell::new());
    let slot = token_slot.clone();
    let revoked = Rc::new(Cell::new(0_u32));
    let capture = revoked.clone();
    let mut s = mount(move || {
        let token = Signal::new("token-1111".to_owned());
        slot.get_or_init(|| token);
        delegated_payment(
            DelegatedPaymentProps::default()
                .status(DelegatedStatus::Active)
                .grant(Signal::new(DelegatedGrant {
                    expiry: "future".into(),
                    ..Default::default()
                }))
                .expiries(vec![DelegatedExpiry {
                    id: "future".into(),
                    label: "Future".into(),
                    until: i64::MAX,
                }])
                .token_id(token)
                .on_revoke(move |()| capture.set(capture.get() + 1)),
        )
    });
    click(&mut s, "delegated-revoke");
    assert!(shows(&s, "Confirm revoke"));
    assert!(token_slot.get().is_some());
    if let Some(token) = token_slot.get() {
        act(&mut s, || token.set("token-2222".to_owned()));
    }
    click(&mut s, "delegated-revoke");
    assert_eq!(revoked.get(), 0);
    click(&mut s, "delegated-revoke");
    assert_eq!(revoked.get(), 1);
}

#[test]
fn list_map_widget_selects_and_clears_a_place() {
    let mut s = mount_sized(800, 500, || {
        list_map_widget(ListMapWidgetProps::default().places(vec![MapPlace {
            id: "park".into(),
            name: "North Park".into(),
            detail: "Quiet paths".into(),
            x: 0.2,
            y: 0.3,
            ..Default::default()
        }]))
    });
    click(&mut s, "list-map-place");
    assert!(has(&s, "list-map-place-detail"));
    assert!(shows(&s, "Selected North Park"));
    click(&mut s, "list-map-place");
    assert!(!has(&s, "list-map-place-detail"));
}

#[test]
fn simulation_widget_pure_models_preserve_their_known_limits() {
    let no_interest = compound(100.0, 25.0, 0.0, 12);
    assert_eq!(no_interest.as_ref().map(|run| run.total), Some(400.0));
    let throw = projectile(10.0, 45.0, 10.0);
    assert!(
        throw.is_some_and(|run| (run.total - 10.0).abs() < 0.0001 && run.points.last().is_some_and(|p| p.1 < 0.0001))
    );
    assert!(projectile(10.0, 45.0, 0.0).is_none());
}

#[test]
fn explorable_lesson_applies_a_step_to_its_live_explanation() {
    let mut s = mount(|| {
        explorable_lesson(
            ExplorableLessonProps::default()
                .params(vec![LessonParam {
                    id: "d".into(),
                    label: "Distance".into(),
                    min: 2.0,
                    max: 10.0,
                    step: 1.0,
                    format: None,
                }])
                .steps(vec![
                    LessonStep {
                        id: "start".into(),
                        title: "Start".into(),
                        text: gui::Derive::new(|_| "Starting".into()),
                        values: LessonValues::new(),
                        focus: vec![],
                    },
                    LessonStep {
                        id: "next".into(),
                        title: "Next".into(),
                        text: gui::Derive::new(|frame: LessonFrame| {
                            format!("Distance {}", frame.values.get("d").copied().unwrap_or(0.0))
                        }),
                        values: [("d".into(), 8.0)].into(),
                        focus: vec![],
                    },
                ]),
        )
    });
    click(&mut s, "lesson-next");
    assert!(shows(&s, "Distance 8"));
}

#[test]
fn widget_display_modes_keeps_its_child_when_mode_changes() {
    let setups = Rc::new(Cell::new(0_u32));
    let count = setups.clone();
    let mut s = mount(move || {
        gui::div().height(340.0).child(widget_display_modes(
            WidgetDisplayModesProps::default()
                .strategy(WidgetStrategy::Absolute)
                .coerce_pip(false)
                .content(Some(Rc::new(move || {
                    let count = count.clone();
                    gui::component::once::component(move || {
                        gui::on_mounted(move || count.set(count.get().saturating_add(1)));
                        gui::text("Persistent child")
                    })
                    .into_element()
                }))),
        ))
    });
    let count = setups.get();
    click(&mut s, "widget-mode-pip");
    assert!(has(&s, "widget-pip-grip"));
    assert_eq!(setups.get(), count);
}

#[test]
fn pip_widget_minimize_hides_the_body_but_keeps_a_summary() {
    let mut s = mount(|| {
        gui::div().height(300.0).child(pip_widget(
            PipWidgetProps::default()
                .strategy(WidgetStrategy::Absolute)
                .summary("Three minutes left".to_owned())
                .content(Some(Rc::new(|| {
                    gui::div()
                        .named("pip-widget-body")
                        .child(gui::text("Timer"))
                        .into_element()
                }))),
        ))
    });
    assert!(has(&s, "pip-widget-body"));
    click(&mut s, "pip-minimize");
    assert!(shows(&s, "Three minutes left"));
    click(&mut s, "pip-minimize");
    assert!(has(&s, "pip-widget-body"));
}

#[test]
fn fullscreen_widget_escape_closes_the_controlled_scene() {
    let mut s = mount(|| {
        gui::component::once::component(|| {
            let open = Signal::new(true);
            gui::div()
                .height(280.0)
                .child(gui::text_bound(move || {
                    if open.get() { "Scene open" } else { "Scene closed" }.to_owned()
                }))
                .child(fullscreen_widget(
                    FullscreenWidgetProps::default()
                        .open(open)
                        .strategy(WidgetStrategy::Absolute),
                ))
        })
    });
    press(&mut s, NamedKey::Escape);
    assert!(shows(&s, "Scene closed"));
}

#[test]
fn widget_host_simulator_logs_and_settles_a_tool_call() {
    let settled = Rc::new(OnceCell::new());
    let capture = settled.clone();
    // Tall enough that the widget's button sits inside the preview and the click reaches it.
    let mut s = mount_sized(640, 900, move || {
        widget_host_simulator(
            WidgetHostSimulatorProps::default()
                .viewport_height(400.0)
                .on_event(move |event| {
                    capture.get_or_init(|| event);
                })
                .content(Some(Rc::new(|| {
                    let host = use_widget_host();
                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Default)
                        .named("host-call-test")
                        .child(gui::text("Run"))
                        .on_click(move |_| {
                            if let Some(host) = &host {
                                let _result = host.call_tool("lookup", serde_json::json!({"room":3}));
                            }
                        })
                        .into_element()
                }))),
        )
    });
    click(&mut s, "host-call-test");
    assert_eq!(settled.get().map(|event| event.name.as_str()), Some("Tool: lookup"));
    assert_eq!(
        settled.get().and_then(|event| event.result.as_ref()),
        Some(&Ok(serde_json::json!({"ok":true})))
    );
}

#[test]
fn simulation_widget_playback_finishes_on_its_clock() {
    let mut s = mount(|| simulation_widget(SimulationWidgetProps::default()));
    click(&mut s, "simulation-play");
    assert!(shows(&s, "Pause"));
    step(&mut s, 4000);
    assert!(shows(&s, "Play"));
    assert!(has(&s, "simulation-result"));
}
