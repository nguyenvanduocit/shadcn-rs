//! Billing scenario coverage.

#![expect(
    clippy::disallowed_types,
    reason = "a rig's `RefCell` records what its callbacks heard; only that rig and its test touch it"
)]

use chatcn::billing as m;

use crate::support::{act, click, has, mount, press, shows, step, texts};
use std::cell::{Cell, OnceCell};
use std::rc::Rc;

#[test]
fn first_run_tour_moves_between_pages() {
    let mut s = mount(|| {
        m::first_run_tour(m::FirstRunTourProps::default().steps(vec![
            m::TourStep {
                title: "Ask your first question".to_owned(),
                body: "Start with a short prompt.".to_owned(),
                ..m::TourStep::default()
            },
            m::TourStep {
                title: "Choose a model".to_owned(),
                ..m::TourStep::default()
            },
        ]))
    });
    assert!(shows(&s, "Ask your first question"));
    click(&mut s, "first-run-tour-next");
    assert!(shows(&s, "Choose a model"));
}

#[test]
fn usage_forecast_shows_early_state() {
    let s = mount(|| m::usage_forecast(m::UsageForecastProps::default().limit(100.0)));
    assert!(shows(&s, "Too early to forecast"));
}

#[test]
fn low_credit_banner_shows_exhaustion() {
    let s = mount(|| m::low_credit_banner(m::LowCreditBannerProps::default()));
    assert!(shows(&s, "Out of credits"));
}

#[test]
fn api_key_setup_shows_key_entry() {
    let s = mount(|| m::api_key_setup(m::ApiKeySetupProps::default()));
    assert!(shows(&s, "Connect with an API key"));
}

#[test]
fn byok_keys_shows_heading() {
    let s = mount(|| m::byok_keys(m::ByokKeysProps::default()));
    assert!(shows(&s, "Provider keys"));
}

#[test]
fn trial_countdown_shows_missing_deadline() {
    let s = mount(|| m::trial_countdown(m::TrialCountdownProps::default()));
    assert!(shows(&s, "Pro trial · end date unavailable"));
}

#[test]
fn persona_onboarding_shows_empty_setup() {
    let s = mount(|| m::persona_onboarding(m::PersonaOnboardingProps::default()));
    assert!(shows(&s, "Set up your assistant"));
}

#[test]
fn capability_card_shows_its_scope() {
    let s = mount(|| m::capability_card(m::CapabilityCardProps::default()));
    assert!(shows(&s, "Can help with"));
}

#[test]
fn connect_first_source_shows_provider_selection() {
    let s = mount(|| m::connect_first_source(m::ConnectFirstSourceProps::default()));
    assert!(shows(&s, "Connect a source"));
}

#[test]
fn training_consent_shows_no_optional_sharing() {
    let s = mount(|| m::training_consent(m::TrainingConsentProps::default()));
    assert!(shows(&s, "No optional data sharing"));
}

#[test]
fn mobile_paywall_shows_offering() {
    let s = mount(|| m::mobile_paywall(m::MobilePaywallProps::default()));
    assert!(shows(&s, "Upgrade to Pro"));
}

#[test]
fn checkout_success_shows_confirmation_pending() {
    let s = mount(|| m::checkout_success(m::CheckoutSuccessProps::default()));
    assert!(shows(&s, "Confirming payment"));
}

#[test]
fn cancel_flow_shows_optional_reason() {
    let s = mount(|| m::cancel_flow(m::CancelFlowProps::default()));
    assert!(shows(&s, "Why are you leaving? (Optional)"));
}

#[test]
fn whats_new_moves_between_pages() {
    let mut s = mount(|| {
        m::whats_new(m::WhatsNewProps::default().items(vec![
            m::WhatsNewItem {
                title: "Ask your first question".to_owned(),
                body: "Start with a short prompt.".to_owned(),
                ..m::WhatsNewItem::default()
            },
            m::WhatsNewItem {
                title: "Choose a model".to_owned(),
                ..m::WhatsNewItem::default()
            },
        ]))
    });
    assert!(shows(&s, "Ask your first question"));
    click(&mut s, "whats-new-next");
    assert!(shows(&s, "Choose a model"));
}

#[test]
fn cost_odometer_shows_cap() {
    let s = mount(|| m::cost_odometer(m::CostOdometerProps::default().value(0.5).cap(Some(0.5))));
    assert!(shows(&s, "Spend cap reached"));
}

#[test]
fn credit_balance_shows_empty() {
    let s = mount(|| m::credit_balance(m::CreditBalanceProps::default()));
    assert!(shows(&s, "Empty"));
}

#[test]
fn usage_forecast_renders_the_day_where_the_limit_is_reached() {
    let s = mount(|| {
        m::usage_forecast(
            m::UsageForecastProps::default()
                .daily(vec![20.0, 20.0, 20.0])
                .limit(100.0)
                .period_end(30),
        )
    });
    assert!(shows(&s, "At this pace, you reach the limit on 1970-01-05"));
}

#[test]
fn forecast_pace_has_no_answer_for_empty_or_invalid_samples() {
    assert_eq!(m::days_left_at_pace(100.0, &[]), None);
    assert_eq!(m::days_left_at_pace(100.0, &[0.0, 0.0]), None);
    assert_eq!(m::days_left_at_pace(100.0, &[10.0, f64::NAN]), None);
    assert_eq!(m::days_left_at_pace(100.0, &[10.0, 30.0]), Some(5.0));
}

#[test]
fn action_cost_hint_updates_eligibility_with_the_live_balance() {
    let account = Rc::new(OnceCell::new());
    let slot = account.clone();
    let runs = Rc::new(Cell::new(0_u32));
    let recorded = runs.clone();
    let mut s = mount(move || {
        gui::component::once::component(move || {
            let balance = gui::Signal::new(Some(5.0));
            slot.get_or_init(|| balance);
            m::action_cost_hint(
                m::ActionCostHintProps::default()
                    .cost(8.0)
                    .balance(balance)
                    .on_action(move || recorded.set(recorded.get().saturating_add(1))),
            )
        })
    });
    assert!(shows(&s, "3 more credits needed"));
    click(&mut s, "action-cost-hint-action");
    assert_eq!(runs.get(), 0);
    if let Some(balance) = account.get() {
        act(&mut s, || balance.set(Some(8.0)));
    }
    assert!(!shows(&s, "3 more credits needed"));
    click(&mut s, "action-cost-hint-action");
    assert_eq!(runs.get(), 1);
}

#[test]
fn checkout_success_waits_for_app_confirmation() {
    let control = Rc::new(OnceCell::new());
    let kept = control.clone();
    let mut s = mount(move || {
        gui::component::once::component(move || {
            let status = gui::Signal::new(m::CheckoutStatus::Confirming);
            kept.get_or_init(|| status);
            m::checkout_success(
                m::CheckoutSuccessProps::default()
                    .status(status)
                    .amount("$20.00".to_owned())
                    .on_done(|| {}),
            )
        })
    });
    assert!(!has(&s, "checkout-success-done"));
    if let Some(status) = control.get() {
        act(&mut s, || status.set(m::CheckoutStatus::Success));
    }
    assert!(has(&s, "checkout-success-done"));
    assert!(shows(&s, "$20.00"));
}

#[test]
fn unlockable_removes_the_gate_only_after_its_delay() {
    let lock = Rc::new(OnceCell::new());
    let kept = lock.clone();
    let mut s = mount(move || {
        gui::component::once::component(move || {
            let locked = gui::Signal::new(true);
            kept.get_or_init(|| locked);
            m::unlockable(
                m::UnlockableProps::default()
                    .locked(locked)
                    .delay(std::time::Duration::from_millis(140))
                    .on_locked_click(|| {}),
                gui::text("Paid feature"),
            )
        })
    });
    assert!(has(&s, "unlockable-badge"));
    if let Some(locked) = lock.get() {
        act(&mut s, || locked.set(false));
    }
    step(&mut s, 100);
    assert!(has(&s, "unlockable-badge"));
    step(&mut s, 300);
    assert!(!has(&s, "unlockable-badge"));
}

#[test]
fn mobile_paywall_holds_duplicate_presses_until_payment_changes_state() {
    let status_slot = Rc::new(OnceCell::new());
    let kept = status_slot.clone();
    let starts = Rc::new(Cell::new(0_u32));
    let recorded = starts.clone();
    let mut s = mount(move || {
        gui::component::once::component(move || {
            let status = gui::Signal::new(m::BillingStatus::Idle);
            kept.get_or_init(|| status);
            m::mobile_paywall(
                m::MobilePaywallProps::default()
                    .plans(vec![m::PaywallPlan {
                        id: "monthly".to_owned(),
                        label: "Monthly".to_owned(),
                        price: "$20".to_owned(),
                        period: "per month".to_owned(),
                        ..m::PaywallPlan::default()
                    }])
                    .status(status)
                    .on_purchase(move |_| recorded.set(recorded.get().saturating_add(1))),
            )
        })
    });
    click(&mut s, "mobile-paywall-buy");
    click(&mut s, "mobile-paywall-buy");
    assert_eq!(starts.get(), 1);
    if let Some(status) = status_slot.get() {
        act(&mut s, || status.set(m::BillingStatus::Failed));
    }
    click(&mut s, "mobile-paywall-buy");
    assert_eq!(starts.get(), 2);
}

#[test]
fn cancel_flow_goes_straight_to_confirmation_when_no_offer_fits() {
    let mut s = mount(|| {
        m::cancel_flow(
            m::CancelFlowProps::default()
                .ends_at("March 31".to_owned())
                .on_cancel(|_| {}),
        )
    });
    click(&mut s, "cancel-flow-next");
    assert!(shows(&s, "Access ends March 31"));
    assert!(!has(&s, "cancel-flow-downgrade"));
    assert!(has(&s, "cancel-flow-confirm"));
}

#[test]
fn byok_keys_escape_cancels_removal_without_reporting_it() {
    let removals = Rc::new(Cell::new(0_u32));
    let reported = removals.clone();
    let mut s = mount(move || {
        m::byok_keys(
            m::ByokKeysProps::default()
                .providers(vec![m::ByokProvider {
                    id: "provider".to_owned(),
                    name: "Provider".to_owned(),
                    has_key: true,
                    ..m::ByokProvider::default()
                }])
                .on_remove(move |_| reported.set(reported.get().saturating_add(1))),
        )
    });
    click(&mut s, "byok-keys-remove");
    assert!(has(&s, "byok-keys-keep"));
    press(&mut s, gui::NamedKey::Escape);
    assert!(!has(&s, "byok-keys-keep"));
    assert_eq!(removals.get(), 0);
}

#[test]
fn api_key_setup_tests_the_initial_key_without_rendering_it() {
    let calls = Rc::new(Cell::new(0_u32));
    let recorded = calls.clone();
    let mut s = mount(move || {
        m::api_key_setup(
            m::ApiKeySetupProps::default()
                .providers(vec![m::ApiKeyProvider {
                    id: "provider".to_owned(),
                    name: "Provider".to_owned(),
                    ..m::ApiKeyProvider::default()
                }])
                .default_key("synthetic-example-key".to_owned())
                .on_test(move |_, _, _, _| recorded.set(recorded.get().saturating_add(1))),
        )
    });
    step(&mut s, 1);
    assert_eq!(calls.get(), 1);
    assert!(texts(&s).iter().all(|entry| !entry.contains("synthetic-example-key")));
}

#[test]
fn api_key_setup_ignores_success_from_a_disposed_instance() {
    let handles = Rc::new(OnceCell::new());
    let slot = handles.clone();
    let attempts = Rc::new(std::cell::RefCell::new(Vec::new()));
    let recorded = attempts.clone();
    let saved = Rc::new(std::cell::RefCell::new(Vec::new()));
    let submissions = saved.clone();
    let mut s = mount(move || {
        let instance = gui::Signal::new(1_u8);
        let result = gui::Signal::new(None::<m::ApiKeyTestResult>);
        slot.get_or_init(|| (instance, result));
        gui::component::dynamic_view(
            move || instance.get(),
            move |instance| {
                let key = match *instance {
                    1 => "example-old",
                    2 => "example-new",
                    _ => return gui::IntoElement::into_element(gui::div()),
                };
                let recorded = recorded.clone();
                let submissions = submissions.clone();
                m::api_key_setup(
                    m::ApiKeySetupProps::default()
                        .providers(vec![m::ApiKeyProvider {
                            id: "example".into(),
                            name: "Example".into(),
                            ..Default::default()
                        }])
                        .default_key(key.to_owned())
                        .result(result)
                        .on_test(move |attempt, _, _, _| recorded.borrow_mut().push(attempt))
                        .on_save(move |submission| submissions.borrow_mut().push(submission.key)),
                )
            },
        )
    });
    assert!(handles.get().is_some());
    if let Some(&(instance, result)) = handles.get() {
        assert_eq!(attempts.borrow().len(), 1);
        act(&mut s, || instance.set(0));
        assert!(!has(&s, "api-key-setup-save"));
        act(&mut s, || instance.set(2));
        assert_eq!(attempts.borrow().len(), 2);
        let &[old, new] = attempts.borrow().as_slice() else {
            return;
        };
        let answer = |attempt| {
            Some(m::ApiKeyTestResult {
                attempt,
                ok: true,
                models: vec![m::ApiKeyModel {
                    id: "model".into(),
                    name: "Model".into(),
                    ..Default::default()
                }],
                ..Default::default()
            })
        };
        act(&mut s, || result.set(answer(old)));
        click(&mut s, "api-key-setup-save");
        assert!(saved.borrow().is_empty());
        act(&mut s, || result.set(answer(new)));
        click(&mut s, "api-key-setup-save");
        assert_eq!(saved.borrow().as_slice(), ["example-new"]);
    }
}

#[test]
fn training_consent_saves_current_switch_choices() {
    let confirmed = Rc::new(Cell::new(false));
    let recorded = confirmed.clone();
    let mut s = mount(move || {
        m::training_consent(
            m::TrainingConsentProps::default()
                .choices(vec![m::ConsentChoice {
                    id: "training".to_owned(),
                    title: "Training".to_owned(),
                    ..m::ConsentChoice::default()
                }])
                .on_confirm(move |chosen| recorded.set(chosen.get("training").copied().unwrap_or(false))),
        )
    });
    click(&mut s, "training-consent-choice");
    assert!(shows(&s, "Sharing enabled: Training"));
    click(&mut s, "training-consent-confirm");
    assert!(confirmed.get());
}

#[test]
fn limit_paywall_unlock_restores_the_same_children() {
    let lock = Rc::new(OnceCell::new());
    let kept = lock.clone();
    let mut s = mount(move || {
        gui::component::once::component(move || {
            let locked = gui::Signal::new(true);
            kept.get_or_init(|| locked);
            m::limit_paywall(
                m::LimitPaywallProps::default()
                    .locked(locked)
                    .children(Some(gui::IntoElement::into_element(gui::text("Original result")))),
            )
        })
    });
    assert!(has(&s, "limit-paywall-offer"));
    if let Some(locked) = lock.get() {
        act(&mut s, || locked.set(false));
    }
    step(&mut s, 500);
    assert!(!has(&s, "limit-paywall-offer"));
    assert!(shows(&s, "Original result"));
}

#[test]
fn credit_top_up_shows_empty_choice() {
    let s = mount(|| m::credit_top_up(m::CreditTopUpProps::default()));
    assert!(shows(&s, "Choose an amount"));
}

#[test]
fn limit_paywall_shows_lock_reason() {
    let s = mount(|| m::limit_paywall(m::LimitPaywallProps::default()));
    assert!(shows(&s, "You reached your limit"));
}

#[test]
fn model_upsell_shows_picker() {
    let s = mount(|| m::model_upsell(m::ModelUpsellProps::default()));
    assert!(shows(&s, "Choose model"));
}

#[test]
fn in_app_plan_picker_shows_heading() {
    let s = mount(|| m::in_app_plan_picker(m::InAppPlanPickerProps::default()));
    assert!(shows(&s, "Choose a plan"));
}

#[test]
fn action_cost_hint_shows_shortfall() {
    let s = mount(|| m::action_cost_hint(m::ActionCostHintProps::default().cost(8.0).balance(Some(5.0))));
    assert!(shows(&s, "3 more credits needed"));
}

#[test]
fn mobile_paywall_arrows_change_the_plan_submitted_by_the_buy_button() {
    let selected = Rc::new(OnceCell::new());
    let purchase = selected.clone();
    let mut s = mount(move || {
        m::mobile_paywall(
            m::MobilePaywallProps::default()
                .plans(vec![
                    m::PaywallPlan {
                        id: "monthly".to_owned(),
                        label: "Monthly".to_owned(),
                        price: "$10".to_owned(),
                        ..m::PaywallPlan::default()
                    },
                    m::PaywallPlan {
                        id: "annual".to_owned(),
                        label: "Annual".to_owned(),
                        price: "$99".to_owned(),
                        ..m::PaywallPlan::default()
                    },
                ])
                .on_purchase(move |plan| {
                    purchase.get_or_init(|| plan.id);
                }),
        )
    });
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::ArrowDown);
    press(&mut s, gui::NamedKey::Tab);
    press(&mut s, gui::NamedKey::Enter);
    assert_eq!(selected.get().map(String::as_str), Some("annual"));
}

#[test]
fn forecast_localizes_dates_and_reorders_message_fields() {
    let s = mount(|| {
        m::usage_forecast(
            m::UsageForecastProps::default()
                .daily(vec![20.0, 20.0, 20.0])
                .limit(100.0)
                .period_end(30)
                .locale(m::BillingLocale::default().date(|day| Some(format!("Jour {}", day.saturating_add(1)))))
                .labels(m::BillingLabels::default().with(
                    "At this pace, you reach the limit on {date}",
                    "{date} — limite atteinte",
                )),
        )
    });
    assert!(shows(&s, "Jour 5 — limite atteinte"));
}

#[test]
fn persona_onboarding_uses_the_live_answers_for_its_preview() {
    let mut s = mount(|| {
        m::persona_onboarding(
            m::PersonaOnboardingProps::default()
                .questions(vec![m::PersonaQuestion {
                    id: "task".to_owned(),
                    title: "What do you do?".to_owned(),
                    options: vec![m::PersonaOption {
                        value: "report".to_owned(),
                        label: "Write reports".to_owned(),
                    }],
                    ..m::PersonaQuestion::default()
                }])
                .tailor(|answers| m::PersonaPreview {
                    greeting: if answers.contains_key("task") {
                        "Let’s outline your report"
                    } else {
                        "How can I help?"
                    }
                    .to_owned(),
                    ..m::PersonaPreview::default()
                }),
        )
    });
    assert!(shows(&s, "How can I help?"));
    click(&mut s, "persona-onboarding-choice");
    assert!(shows(&s, "Let’s outline your report"));
}

#[test]
fn whats_new_reports_the_seen_version_only_on_the_last_page() {
    let marked = Rc::new(Cell::new(0_u32));
    let recorded = marked.clone();
    let mut s = mount(move || {
        m::whats_new(
            m::WhatsNewProps::default()
                .version("April".to_owned())
                .storage_key(Some("announcements".to_owned()))
                .items(vec![
                    m::WhatsNewItem {
                        title: "Release notes".to_owned(),
                        ..m::WhatsNewItem::default()
                    },
                    m::WhatsNewItem {
                        title: "Project history".to_owned(),
                        ..m::WhatsNewItem::default()
                    },
                ])
                .on_seen(move |key, version| {
                    assert_eq!((key.as_str(), version.as_str()), ("announcements", "April"));
                    recorded.set(recorded.get().saturating_add(1));
                }),
        )
    });
    click(&mut s, "whats-new-next");
    assert_eq!(marked.get(), 0);
    click(&mut s, "whats-new-next");
    assert_eq!(marked.get(), 1);
    assert!(!has(&s, "whats-new-next"));
}

#[test]
fn credit_top_up_reports_one_purchase_and_renders_the_app_receipt() {
    let reply = Rc::new(OnceCell::new());
    let kept = reply.clone();
    let purchases = Rc::new(Cell::new(0_u32));
    let recorded = purchases.clone();
    let mut s = mount(move || {
        gui::component::once::component(move || {
            let status = gui::Signal::new(m::BillingStatus::Idle);
            let receipt = gui::Signal::new(None);
            kept.get_or_init(|| (status, receipt));
            m::credit_top_up(
                m::CreditTopUpProps::default()
                    .packs(vec![m::CreditPack {
                        id: "100".to_owned(),
                        credits: 100,
                        price: 1.0,
                        label: String::new(),
                    }])
                    .status(status)
                    .receipt(receipt)
                    .on_purchase(move |purchase| {
                        assert_eq!(purchase.credits, 100);
                        recorded.set(recorded.get().saturating_add(1));
                    }),
            )
        })
    });
    click(&mut s, "credit-top-up-buy");
    click(&mut s, "credit-top-up-buy");
    assert_eq!(purchases.get(), 1);
    if let Some((status, receipt)) = reply.get() {
        act(&mut s, || {
            receipt.set(Some(m::CreditReceipt {
                receipt_id: "demo".to_owned(),
                balance: 124.0,
                paid_at: "Today".to_owned(),
            }));
            status.set(m::BillingStatus::Success);
        });
    }
    assert!(shows(&s, "Payment complete · 124 credits"));
}

#[test]
fn in_app_plan_picker_discloses_models_lost_on_a_downgrade() {
    let s = mount(|| {
        m::in_app_plan_picker(
            m::InAppPlanPickerProps::default()
                .plans(vec![
                    m::PickerPlan {
                        id: "basic".to_owned(),
                        name: "Basic".to_owned(),
                        monthly: 5.0,
                        ..m::PickerPlan::default()
                    },
                    m::PickerPlan {
                        id: "advanced".to_owned(),
                        name: "Advanced".to_owned(),
                        monthly: 20.0,
                        models: vec!["Reasoning".to_owned()],
                        ..m::PickerPlan::default()
                    },
                ])
                .current_plan_id("advanced".to_owned())
                .default_value("basic".to_owned())
                .period_end("June 30".to_owned()),
        )
    });
    assert!(shows(&s, "Downgrade to Basic on June 30. Models removed: Reasoning"));
}
