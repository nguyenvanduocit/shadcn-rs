//! Gallery pages for the Billing category.

use super::Page;

pub mod action_cost_hint;
pub mod api_key_setup;
pub mod byok_keys;
pub mod cancel_flow;
pub mod capability_card;
pub mod checkout_success;
pub mod connect_first_source;
pub mod cost_odometer;
pub mod credit_balance;
pub mod credit_top_up;
pub mod first_run_tour;
pub mod in_app_plan_picker;
pub mod limit_paywall;
pub mod low_credit_banner;
pub mod mobile_paywall;
pub mod model_upsell;
pub mod persona_onboarding;
pub mod training_consent;
pub mod trial_countdown;
pub mod usage_forecast;
pub mod whats_new;

/// Billing demos in batch order.
pub const PAGES: &[Page] = &[
    Page::new("first-run-tour", first_run_tour::render, first_run_tour::script),
    Page::new("usage-forecast", usage_forecast::render, usage_forecast::script),
    Page::new(
        "low-credit-banner",
        low_credit_banner::render,
        low_credit_banner::script,
    ),
    Page::new("api-key-setup", api_key_setup::render, api_key_setup::script),
    Page::new("byok-keys", byok_keys::render, byok_keys::script),
    Page::new("trial-countdown", trial_countdown::render, trial_countdown::script),
    Page::new(
        "persona-onboarding",
        persona_onboarding::render,
        persona_onboarding::script,
    ),
    Page::new("capability-card", capability_card::render, capability_card::script),
    Page::new(
        "connect-first-source",
        connect_first_source::render,
        connect_first_source::script,
    ),
    Page::new("training-consent", training_consent::render, training_consent::script),
    Page::new("mobile-paywall", mobile_paywall::render, mobile_paywall::script),
    Page::new("checkout-success", checkout_success::render, checkout_success::script),
    Page::new("cancel-flow", cancel_flow::render, cancel_flow::script),
    Page::new("whats-new", whats_new::render, whats_new::script),
    Page::new("cost-odometer", cost_odometer::render, cost_odometer::script),
    Page::new("credit-balance", credit_balance::render, credit_balance::script),
    Page::new("credit-top-up", credit_top_up::render, credit_top_up::script),
    Page::new("limit-paywall", limit_paywall::render, limit_paywall::script),
    Page::new("model-upsell", model_upsell::render, model_upsell::script),
    Page::new(
        "in-app-plan-picker",
        in_app_plan_picker::render,
        in_app_plan_picker::script,
    ),
    Page::new("action-cost-hint", action_cost_hint::render, action_cost_hint::script),
];
