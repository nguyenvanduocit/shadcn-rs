Status: CODED

# CHATCN-B50 · Microinteractions 5

The batch contains 19 component modules, 19 gallery pages, and 40 headless scenarios. The repository API audit and direct `rustfmt --check` covered B48–B50. Compilation, scenario execution, gallery playback, and visual verdict are pending under D252.

## Wiring after B49

Append to `crates/chatcn/src/microinteractions/mod.rs`.

```rust
mod inbox_sweep;
pub use inbox_sweep::{inbox_sweep, InboxSweepProps, InboxSweepItem};
mod merge_line;
pub use merge_line::{merge_line, MergeLineProps, MergeLineCommit};
mod define_unfold;
pub use define_unfold::{define_unfold, DefineUnfoldProps};
mod focus_reader;
pub use focus_reader::{focus_reader, FocusReaderProps};
mod dust_delete;
pub use dust_delete::{dust_delete, DustDeleteProps, DustDeleteItem};
mod matrix_code;
pub use matrix_code::{matrix_code, MatrixCodeProps, MatrixCodeRequest};
mod password_decrypt;
pub use password_decrypt::{password_decrypt, PasswordDecryptProps, PasswordAutocomplete};
mod pixel_like;
pub use pixel_like::{pixel_like, PixelLikeProps};
mod hold_delete;
pub use hold_delete::{hold_delete, HoldDeleteProps};
mod card_flip_form;
pub use card_flip_form::{card_flip_form, CardFlipFormProps, CardFlipField, CardFlipValue};
mod presence_fan;
pub use presence_fan::{presence_fan, PresenceFanProps, PresenceFanPerson};
mod wave_volume;
pub use wave_volume::{wave_volume, WaveVolumeProps};
mod coupon_pricing;
pub use coupon_pricing::{coupon_pricing, CouponPricingProps, CouponPrice, CouponOffer, CouponBilled};
mod tick_countdown;
pub use tick_countdown::{tick_countdown, TickCountdownProps};
mod ink_range;
pub use ink_range::{ink_range, InkRangeProps, InkRangeValue, InkRangeLabels};
mod ink_checklist;
pub use ink_checklist::{ink_checklist, InkChecklistProps, InkChecklistItem};
mod feedback_face;
pub use feedback_face::{feedback_face, FeedbackFaceProps, FeedbackThanks};
mod acting_tab_bar;
pub use acting_tab_bar::{acting_tab_bar, ActingTabBarProps, ActingTab};
mod pendulum_bell;
pub use pendulum_bell::{pendulum_bell, PendulumBellProps};
```

Append to `crates/chatcn/src/gallery/microinteractions/mod.rs`.

```rust
pub mod inbox_sweep;
pub mod merge_line;
pub mod define_unfold;
pub mod focus_reader;
pub mod dust_delete;
pub mod matrix_code;
pub mod password_decrypt;
pub mod pixel_like;
pub mod hold_delete;
pub mod card_flip_form;
pub mod presence_fan;
pub mod wave_volume;
pub mod coupon_pricing;
pub mod tick_countdown;
pub mod ink_range;
pub mod ink_checklist;
pub mod feedback_face;
pub mod acting_tab_bar;
pub mod pendulum_bell;
```

Append these entries to `PAGES` in the same gallery category file.

```rust
    Page::new("inbox-sweep", inbox_sweep::render, inbox_sweep::script),
    Page::new("merge-line", merge_line::render, merge_line::script),
    Page::new("define-unfold", define_unfold::render, define_unfold::script),
    Page::new("focus-reader", focus_reader::render, focus_reader::script),
    Page::new("dust-delete", dust_delete::render, dust_delete::script),
    Page::new("matrix-code", matrix_code::render, matrix_code::script),
    Page::new("password-decrypt", password_decrypt::render, password_decrypt::script),
    Page::new("pixel-like", pixel_like::render, pixel_like::script),
    Page::new("hold-delete", hold_delete::render, hold_delete::script),
    Page::new("card-flip-form", card_flip_form::render, card_flip_form::script),
    Page::new("presence-fan", presence_fan::render, presence_fan::script),
    Page::new("wave-volume", wave_volume::render, wave_volume::script),
    Page::new("coupon-pricing", coupon_pricing::render, coupon_pricing::script),
    Page::new("tick-countdown", tick_countdown::render, tick_countdown::script),
    Page::new("ink-range", ink_range::render, ink_range::script),
    Page::new("ink-checklist", ink_checklist::render, ink_checklist::script),
    Page::new("feedback-face", feedback_face::render, feedback_face::script),
    Page::new("acting-tab-bar", acting_tab_bar::render, acting_tab_bar::script),
    Page::new("pendulum-bell", pendulum_bell::render, pendulum_bell::script),
```

Append to `crates/chatcn/tests/it/main.rs`.

```rust
mod microinteractions_b50;
```

The category entry in `crates/chatcn/src/gallery/mod.rs` comes from B46. B50 imports shared motion, UI and content helpers from the earlier microinteraction batches.

## Components and scenarios

The modules live under `crates/chatcn/src/microinteractions/`. Each has a same-named gallery file under `crates/chatcn/src/gallery/microinteractions/` with `render` and `script`. The scenarios live in `crates/chatcn/tests/it/microinteractions_b50.rs`.

- `inbox_sweep.rs`. Tracks each request independently during its sweep and delivers one approval after the exit. Scenarios `inbox_sweep_renders_initial_state`, `inbox_sweep_removes_one_request_and_reports_it_once`.
- `merge_line.rs`. Shows both histories, draws the merge into main, and announces the resulting commit count. Scenarios `merge_line_renders_initial_state`, `merge_line_reveals_the_merge_commit_and_keeps_history`.
- `define_unfold.rs`. Hover and keyboard focus disclose the definition. Escape closes it and optional control flows through the live owner. Scenarios `define_unfold_renders_initial_state`, `define_unfold_focus_opens_and_escape_dismisses_the_definition`.
- `focus_reader.rs`. Links keyboard navigation, current-sentence semantics, and an optional time-based reading sweep. Scenarios `focus_reader_renders_initial_state`, `focus_reader_keys_move_current_sentence_without_replacing_text`.
- `dust_delete.rs`. Holds independent per-item undo deadlines, restores keyboard focus to a neighboring item when available, and commits only if undo did not win. Scenarios `dust_delete_renders_initial_state`, `dust_delete_undo_cancels_expiry_and_later_delete_commits_once`.
- `matrix_code.rs`. Uses a real input for typing and paste. A verifier request can answer asynchronously and edited attempts lose their authority. Scenarios `matrix_code_renders_initial_state`, `matrix_code_rejects_incomplete_input_then_verifies_and_resets`, `matrix_code_ignores_an_answer_for_an_edited_attempt`.
- `password_decrypt.rs`. Keeps the same native edit field while switching between protected and revealed input modes. Strength and the reveal follow live state. Scenarios `password_decrypt_renders_initial_state`, `password_decrypt_uses_a_real_protected_field_until_toggled`.
- `pixel_like.rs`. Fills and drains the heart, with a finite hover slosh and burst. Toggle state and count come from the owner when supplied. Scenarios `pixel_like_renders_initial_state`, `pixel_like_activates_the_live_owner_and_tracks_count_changes`.
- `hold_delete.rs`. Starts a deliberate hold by pointer or keyboard, cancels on release, blur or Escape, and reports completion once. Scenarios `hold_delete_renders_initial_state`, `hold_delete_rejects_a_tap_and_confirms_a_full_keyboard_hold_once`.
- `card_flip_form.rs`. Binds three editable fields, validates before submit, and follows security-code focus without moving the actual field. Scenarios `card_flip_form_renders_initial_state`, `card_flip_form_only_submits_complete_local_payment_fields`.
- `presence_fan.rs`. Shows the collapsed count and opens on hover or focus. The accessible stack includes names beyond the visible avatars. Scenarios `presence_fan_renders_initial_state`, `presence_fan_exposes_names_beyond_the_collapsed_stack`.
- `wave_volume.rs`. Reads host amplitudes or supplies a demo waveform, with one clamp and the documented keyboard step sizes. Scenarios `wave_volume_renders_initial_state`, `wave_volume_keyboard_clamps_to_silent_and_full`.
- `coupon_pricing.rs`. Changes billing, ticket, price and pressed state together, and calls the live CTA. Scenarios `coupon_pricing_renders_initial_state`, `coupon_pricing_selects_billing_and_reuses_the_ticket`.
- `tick_countdown.rs`. Supports controlled seconds or an owned wall-time deadline and calls completion once when that deadline reaches zero. Scenarios `tick_countdown_renders_initial_state`, `tick_countdown_wall_deadline_fires_once_at_zero`.
- `ink_range.rs`. Builds a localized Gregorian grid. Keyboard and drag choose a partial or complete range, with unavailable days excluded. Scenarios `ink_range_renders_initial_state`, `ink_range_keyboard_picks_two_enabled_days`, `ink_range_drag_can_cross_a_week_boundary`.
- `ink_checklist.rs`. Keeps steps keyed by ID and windows the list. Checked rows move to the completed group as ink and strike finish. Scenarios `ink_checklist_renders_initial_state`, `ink_checklist_updates_the_done_group_and_count`.
- `feedback_face.rs`. Keeps slider value, expression, status, and one-shot submit in agreement. Scenarios `feedback_face_renders_initial_state`, `feedback_face_keyboard_sets_rating_and_submits_once`.
- `acting_tab_bar.rs`. Uses roving keyboard focus, selected tab semantics, live unread naming, and a finite icon act. Scenarios `acting_tab_bar_renders_initial_state`, `acting_tab_bar_arrow_navigation_wraps_and_reports_the_real_tab`.
- `pendulum_bell.rs`. Uses finite shell and clapper motion for new notifications or click, with an unread badge and expanded state. Scenarios `pendulum_bell_renders_initial_state`, `pendulum_bell_follows_late_count_and_reports_expanded`.

## B48–B50 audit

- B48 thread bump keeps the latest update per thread ID. Added `thread_bump_same_id_keeps_only_the_latest_update`.
- B49 cart fly suppresses a repeat of the last flight ID after the host clears its request. Added `cart_fly_does_not_deliver_the_same_request_twice_across_a_clear`. Gen cancel now retains the last generating frame if cancellation and a late preview update arrive together.
- B50 uses the existing pairwise corner bindings, typed text-field modes, clipboard-capable native edit path, local calendar primitives, owned GUI-clock timers and retained figure drawing.

## Engine gaps

- The fold, flip and fan use the toolkit's 2D transforms. The dust effect draws from the theme or item tint. File rows have no component-level rendered-pixel readback.
- The input widget supports typing, paste, selection and password protection. Platform OTP, new or current password, and credit-card autofill metadata have no equivalent native widget setter in the current GUI API. The password autocomplete hint is supplied as field description.
- Wave volume consumes amplitudes supplied by the host. The gallery can illustrate the volume interaction with the internal waveform.
- Matrix verification uses the typed `MatrixCodeRequest` reply handle. Card submit hands the local tokenizer the validated fields. Transport and provider behavior remain with the caller.
