Status: CODED

All 21 inventory entries have an unwired element file and gallery page. The Billing integration file contains 38 scenarios and calculation checks. Rustfmt parsed the new Rust files. D252 leaves compilation, scenario execution and rendered comparison to the verifier.

## Wiring

Append to `crates/chatcn/src/billing/mod.rs`.

```rust
mod first_run_tour;
pub use first_run_tour::{TourStep, tour_target, FirstRunTourProps, first_run_tour};
mod usage_forecast;
pub use usage_forecast::{days_left_at_pace, UsageForecastProps, usage_forecast};
mod low_credit_banner;
pub use low_credit_banner::{LowCreditVariant, LowCreditBannerProps, low_credit_banner};
mod api_key_setup;
pub use api_key_setup::{ApiKeyProvider, ApiKeyModel, ApiKeyTestResult, ApiKeyValidation, ApiKeySetupSubmission, ApiKeySetupProps, api_key_setup};
mod byok_keys;
pub use byok_keys::{ByokKeyStatus, ByokProvider, ByokKeysProps, byok_keys};
mod trial_countdown;
pub use trial_countdown::{TrialVariant, TrialAfter, TrialCountdownProps, trial_countdown};
mod persona_onboarding;
pub use persona_onboarding::{PersonaAnswers, PersonaQuestion, PersonaOption, PersonaPreview, PersonaOnboardingProps, persona_onboarding};
mod capability_card;
pub use capability_card::{BillingLabels, BillingLocale, Capability, CapabilityCardProps, capability_card};
mod connect_first_source;
pub use connect_first_source::{FirstSourceStatus, FirstSourceProvider, FirstSourceProgress, ConnectFirstSourceProps, connect_first_source};
mod training_consent;
pub use training_consent::{ConsentValues, ConsentChoice, TrainingConsentProps, training_consent};
mod mobile_paywall;
pub use mobile_paywall::{BillingStatus, PaywallFeature, PaywallPlan, MobilePaywallProps, mobile_paywall};
mod checkout_success;
pub use checkout_success::{CheckoutStatus, UnlockedFeature, UnlockableProps, unlockable, CheckoutSuccessProps, checkout_success};
mod cancel_flow;
pub use cancel_flow::{CancelOffer, CancelStage, CancelReason, CancelDowngrade, CancelResponse, CancelFlowProps, cancel_flow};
mod whats_new;
pub use whats_new::{WhatsNewItem, WhatsNewMedia, WhatsNewAction, WhatsNewProps, whats_new};
mod cost_odometer;
pub use cost_odometer::{CostStatus, CostSize, CostCharge, CostOdometerProps, cost_odometer, cost_breakdown};
mod credit_balance;
pub use credit_balance::{CreditBalanceSize, CreditSpend, CreditRenewal, CreditBalanceProps, credit_balance};
mod credit_top_up;
pub use credit_top_up::{CreditPack, CustomCredits, AutoTopUp, CreditReceipt, CreditPurchase, CreditTopUpProps, credit_top_up};
mod limit_paywall;
pub use limit_paywall::{LimitTreatment, LimitStatus, LimitPlan, LimitPaywallProps, limit_paywall};
mod model_upsell;
pub use model_upsell::{UpsellModel, UpsellProvider, ModelUpsellProps, model_upsell};
mod in_app_plan_picker;
pub use in_app_plan_picker::{PlanBilling, PickerPlan, InAppPlanPickerProps, in_app_plan_picker};
mod action_cost_hint;
pub use action_cost_hint::{ActionCostLine, ActionCostHintProps, action_cost_hint};
```

The new `crates/chatcn/src/gallery/billing/mod.rs` already declares the pages and `PAGES`. Add `pub mod billing;` to `crates/chatcn/src/gallery/mod.rs` and add the following entry to its category array.

```rust
Category {
    title: "Billing",
    pages: billing::PAGES,
},
```

Add `mod billing;` to `crates/chatcn/tests/it/main.rs`.

## Inventory

Element files are under `crates/chatcn/src/billing`. The matching gallery files are under `crates/chatcn/src/gallery/billing`. The scenarios are in `crates/chatcn/tests/it/billing.rs`.

| File | Public items | Scenario |
| --- | --- | --- |
| `first_run_tour.rs` | `TourStep`, `tour_target`, `FirstRunTourProps`, `first_run_tour` | `first_run_tour_moves_between_pages` |
| `usage_forecast.rs` | `days_left_at_pace`, `UsageForecastProps`, `usage_forecast` | `usage_forecast_shows_early_state`, `usage_forecast_renders_the_day_where_the_limit_is_reached`, `forecast_pace_has_no_answer_for_empty_or_invalid_samples`, `forecast_localizes_dates_and_reorders_message_fields` |
| `low_credit_banner.rs` | `LowCreditVariant`, `LowCreditBannerProps`, `low_credit_banner` | `low_credit_banner_shows_exhaustion` |
| `api_key_setup.rs` | `ApiKeyProvider`, `ApiKeyModel`, `ApiKeyTestResult`, `ApiKeyValidation`, `ApiKeySetupSubmission`, `ApiKeySetupProps`, `api_key_setup` | `api_key_setup_shows_key_entry`, `api_key_setup_tests_the_initial_key_without_rendering_it` |
| `byok_keys.rs` | `ByokKeyStatus`, `ByokProvider`, `ByokKeysProps`, `byok_keys` | `byok_keys_shows_heading`, `byok_keys_escape_cancels_removal_without_reporting_it` |
| `trial_countdown.rs` | `TrialVariant`, `TrialAfter`, `TrialCountdownProps`, `trial_countdown` | `trial_countdown_shows_missing_deadline` |
| `persona_onboarding.rs` | `PersonaAnswers`, `PersonaQuestion`, `PersonaOption`, `PersonaPreview`, `PersonaOnboardingProps`, `persona_onboarding` | `persona_onboarding_shows_empty_setup`, `persona_onboarding_uses_the_live_answers_for_its_preview` |
| `capability_card.rs` | `BillingLabels`, `BillingLocale`, `Capability`, `CapabilityCardProps`, `capability_card` | `capability_card_shows_its_scope` |
| `connect_first_source.rs` | `FirstSourceStatus`, `FirstSourceProvider`, `FirstSourceProgress`, `ConnectFirstSourceProps`, `connect_first_source` | `connect_first_source_shows_provider_selection` |
| `training_consent.rs` | `ConsentValues`, `ConsentChoice`, `TrainingConsentProps`, `training_consent` | `training_consent_shows_no_optional_sharing`, `training_consent_saves_current_switch_choices` |
| `mobile_paywall.rs` | `BillingStatus`, `PaywallFeature`, `PaywallPlan`, `MobilePaywallProps`, `mobile_paywall` | `mobile_paywall_shows_offering`, `mobile_paywall_holds_duplicate_presses_until_payment_changes_state`, `mobile_paywall_arrows_change_the_plan_submitted_by_the_buy_button` |
| `checkout_success.rs` | `CheckoutStatus`, `UnlockedFeature`, `UnlockableProps`, `unlockable`, `CheckoutSuccessProps`, `checkout_success` | `checkout_success_shows_confirmation_pending`, `checkout_success_waits_for_app_confirmation`, `unlockable_removes_the_gate_only_after_its_delay` |
| `cancel_flow.rs` | `CancelOffer`, `CancelStage`, `CancelReason`, `CancelDowngrade`, `CancelResponse`, `CancelFlowProps`, `cancel_flow` | `cancel_flow_shows_optional_reason`, `cancel_flow_goes_straight_to_confirmation_when_no_offer_fits` |
| `whats_new.rs` | `WhatsNewItem`, `WhatsNewMedia`, `WhatsNewAction`, `WhatsNewProps`, `whats_new` | `whats_new_moves_between_pages`, `whats_new_reports_the_seen_version_only_on_the_last_page` |
| `cost_odometer.rs` | `CostStatus`, `CostSize`, `CostCharge`, `CostOdometerProps`, `cost_odometer`, `cost_breakdown` | `cost_odometer_shows_cap` |
| `credit_balance.rs` | `CreditBalanceSize`, `CreditSpend`, `CreditRenewal`, `CreditBalanceProps`, `credit_balance` | `credit_balance_shows_empty` |
| `credit_top_up.rs` | `CreditPack`, `CustomCredits`, `AutoTopUp`, `CreditReceipt`, `CreditPurchase`, `CreditTopUpProps`, `credit_top_up` | `credit_top_up_shows_empty_choice`, `credit_top_up_reports_one_purchase_and_renders_the_app_receipt` |
| `limit_paywall.rs` | `LimitTreatment`, `LimitStatus`, `LimitPlan`, `LimitPaywallProps`, `limit_paywall` | `limit_paywall_unlock_restores_the_same_children`, `limit_paywall_shows_lock_reason` |
| `model_upsell.rs` | `UpsellModel`, `UpsellProvider`, `ModelUpsellProps`, `model_upsell` | `model_upsell_shows_picker` |
| `in_app_plan_picker.rs` | `PlanBilling`, `PickerPlan`, `InAppPlanPickerProps`, `in_app_plan_picker` | `in_app_plan_picker_shows_heading`, `in_app_plan_picker_discloses_models_lost_on_a_downgrade` |
| `action_cost_hint.rs` | `ActionCostLine`, `ActionCostHintProps`, `action_cost_hint` | `action_cost_hint_updates_eligibility_with_the_live_balance`, `action_cost_hint_shows_shortfall` |

## Integration notes

- The credit balance, action cost hint, plan picker and cost odometer use the shared rolling figure from `commerce::parts`. Wire B27's Commerce exports first.
- First run tour takes named `tour_target` wrappers. Initial resume state comes from `default_step` or `step`. `on_remember` reports the storage key and page to the app. What's new reports the seen version through `on_seen` and accepts it through `seen_version`. Persistent storage belongs to the caller.
- Payment and upgrade components receive application-owned status signals. A callback should publish its processing state and then the final result. In-flight guards also cover the interval before the app writes processing. API key test results carry the attempt returned to `on_test`. Validation results carry the provider and input revision. Keys use password inputs and the setup readout masks the current key in provider messages.
- Usage forecast dates use UTC day offsets from 1970-01-01. Trial deadlines use `SystemTime`. Receipt and other product dates that arrive as formatted strings are shown verbatim.

## Keyboard, localization and previews

- Plan and credit-pack selectors and the cancellation reasons and pause controls use the existing radio-group primitive. Pause duration selection is separate from the action that submits it. Model search groups results by provider order and scrolls its keyboard highlight into view. The forecast exposes a slider range and localized value text.
- Each element accepts `BillingLabels` and `BillingLocale`. The label keys are the default strings and message templates in the element source. Formatter callbacks take numbers in display units, ISO currency codes and UTC day offsets. Caller-provided strings such as model names, descriptions and formatted external dates remain app data.
- Reviewed the saved preview PNGs for layout direction. The source now uses grouped consent rows, responsive plan comparison cards, outlined radio tiles, a narrow mobile footer, a taller forecast plot and layered release notes.
- The source gallery connects and reads a provider, then streams its first answer. The mobile gallery drives checkout from selection through processing to confirmation using the GUI clock.

## For the verifier

- Wire B28 using the lines above and compile. Run only the Billing scenarios and the Billing gallery scripts, including cold checks. The new scenarios cover keyboard purchase selection and reordered localized forecast copy.
- Check arrow navigation across the virtual-list viewport boundary, focus on dialog open and close, spotlight placement under scroll, and state changes while mounted. Actual frames are required to validate geometry and focus routing.
- Capture light and dark Billing renders against the reference PNGs. Compare text wrapping, plan grid breakpoints, summary and footer alignment, contrast, stage transitions and reduced-motion timing.

## Engine gaps

- Limit paywall provides a deterministic dotted treatment and an opaque fallback for blur. The available node filters expose brightness and grayscale, so live blur of the retained result still needs a renderer capability.
- What's new accepts decoded images or posters for release clips. Clip playback needs a supplied media surface or engine support.

## Self-check

- Reviewed all 21 element and gallery pairs, the gallery module, and the integration scenarios against the local GUI, primitives, shadcn, and chatcn definitions. Checked imports, exports, prop types, closure captures, match arms, and scenario helper signatures. Cross-checked the handoff exports and scenario imports against the source.
- Made the credit top-up setter's `AutoTopUp` argument explicit before cloning it, moved single-use props into their run-once setups, and removed unnecessary mutable bindings from read-only scenarios.
- Rustfmt passed on all 44 owned Rust files. Compilation and scenario execution remain with the verifier under D252.
