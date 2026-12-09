Status: CODED

# CHATCN-B46 · Microinteractions 1

The batch has 19 source modules, 19 gallery pages, and 32 headless scenarios. Files are unwired. Rustfmt and inventory inspection are the coder checks. Cargo, tests, gallery playback, and visual verdict are verifier work.

## Wiring

Append to `crates/chatcn/src/microinteractions/mod.rs`.

```rust
mod run_check;
pub use run_check::{run_check, RunCheckProps, RunCheckStatus, RunCheckLabels};
mod copy_flight;
pub use copy_flight::{copy_flight, CopyFlightProps, CopyFlightSize, CopyFlightVariant};
mod effort_dial;
pub use effort_dial::{effort_dial, EffortDialProps, EffortDialOption};
mod tool_toggle;
pub use tool_toggle::{tool_toggle, ToolToggleProps, ToolToggleGlyph};
mod thumbs_pour;
pub use thumbs_pour::{thumbs_pour, ThumbsPourProps, ThumbsPourValue};
mod send_morph;
pub use send_morph::{send_morph, SendMorphProps};
mod suggestion_fly;
pub use suggestion_fly::{suggestion_fly, SuggestionFlyProps};
mod attach_bloom;
pub use attach_bloom::{attach_bloom, AttachBloomProps, AttachBloomSide, AttachBloomItem};
mod model_coin;
pub use model_coin::{model_coin, ModelCoinProps, ModelCoinModel, ModelCoinTone};
mod kbd_press;
pub use kbd_press::{kbd_press, KbdPressProps, kbd_press_matches};
mod retry_spin;
pub use retry_spin::{retry_spin, RetrySpinProps, RetrySpinStatus};
mod cooldown_ring;
pub use cooldown_ring::{cooldown_ring, CooldownRingProps};
mod reconnect_strip;
pub use reconnect_strip::{reconnect_strip, ReconnectStripProps, ReconnectStripStatus};
mod number_scrub;
pub use number_scrub::{number_scrub, NumberScrubProps, NumberScrubFormat};
mod seed_dice;
pub use seed_dice::{seed_dice, SeedDiceProps};
mod share_fold;
pub use share_fold::{share_fold, ShareFoldProps};
mod lock_grant;
pub use lock_grant::{lock_grant, LockGrantProps};
mod pin_drop;
pub use pin_drop::{pin_drop, PinDropProps};
mod auto_title;
pub use auto_title::{auto_title, AutoTitleProps};
```

The new `crates/chatcn/src/gallery/microinteractions/mod.rs` contains the page modules and `PAGES` entries. In `crates/chatcn/src/gallery/mod.rs` add the module and the category to the existing array.

```rust
pub mod microinteractions;
```

```rust
Category {
    title: "Microinteractions",
    pages: microinteractions::PAGES,
},
```

Append to `crates/chatcn/tests/it/main.rs`.

```rust
mod microinteractions;
```

## Element inventory

Each entry names the source and corresponding gallery file. The exact public items are above. The scenarios live in `crates/chatcn/tests/it/microinteractions.rs`.

- `run_check.rs` · `run_check_renders_its_state`, `run_check_external_status_changes_accessible_name`, `run_check_finished_frame_stops_recording`. Uses one retained drawing and clock ticks only for Running or a terminal transition. Verify the moving-arc handoff and both terminal shapes.
- `copy_flight.rs` · `copy_flight_renders_its_state`. Uses the GUI clipboard result port. The scenario checks the control without writing to the desktop clipboard. Verify confirmation and rejection with a clipboard fixture.
- `effort_dial.rs` · `effort_dial_renders_its_state`, `effort_dial_home_end_and_arrows_choose_detents`. Absolute pointer angle sticks to the last detent in the dead zone. Verify the drag and keyboard independently.
- `tool_toggle.rs` · `tool_toggle_responds_to_pointer`. Glyph and label transition on the actual pressed value. Verify a controlled host can decline a toggle.
- `thumbs_pour.rs` · `thumbs_pour_responds_to_pointer`, `thumbs_pour_reason_thanks_and_clears_on_deselect`. Uses a colored reveal behind the thumb and clears the reason when the rating changes. Verify independent click and keyboard paths.
- `send_morph.rs` · `send_morph_renders_its_state`. Takes source and destination bounds in overlay-local coordinates and follows a request revision. A caller owns composer placeholder visibility.
- `suggestion_fly.rs` · `suggestion_fly_renders_its_state`, `suggestion_fly_ignores_the_replaced_landing`, `suggestion_fly_reduced_motion_lands_immediately`. Uses a single retargetable flight and hands the full prompt to the live callback. Verify replacing a flight cancels the old landing.
- `attach_bloom.rs` · `attach_bloom_renders_its_state`, `attach_bloom_opens_from_arrow_and_returns_focus_on_escape`. Uses shadcn menu focus, dismissal, roving navigation, and activation. Changing ids, side, or disabled state rebuilds the menu because the panel's menu items are static parts.
- `model_coin.rs` · `model_coin_renders_its_state`. The flip uses a flattening and rotation approximation with 2D transforms. The rendered mark and name come from the current model.
- `kbd_press.rs` · `kbd_press_renders_its_state`, `kbd_press_consumes_only_the_configured_shortcut`. Handles key events in its focus scope. An ancestor can use the exported match helper to listen across the window and increment the press counter.
- `retry_spin.rs` · `retry_spin_renders_its_state`. The active spinner uses a compositor animation and a finite coast on exit from retrying. Verify a second request after a failure.
- `cooldown_ring.rs` · `cooldown_ring_renders_its_state`, `cooldown_ring_waits_for_deadline_before_retrying`. Checks wall time during activation and when the deadline changes. Verify ready and waiting focus semantics.
- `reconnect_strip.rs` · `reconnect_strip_renders_its_state`, `reconnect_strip_dismisses_restored_once`. Owns a cancellable restored hold. Retry seconds come from the host; changing the count does not announce another connection state.
- `number_scrub.rs` · `number_scrub_renders_its_state`, `number_scrub_enter_edits_and_escape_keeps_value`. Normalizes every accepted value through the same bounds, precision, and step. Verify detents during drag and focus restoration after editing.
- `seed_dice.rs` · `seed_dice_responds_to_pointer`, `seed_dice_lock_prevents_another_roll`. Rolls via gui::random and bounds the result to the requested decimal width. Verifier should check controlled lock and repeatability with an engine seed.
- `share_fold.rs` · `share_fold_renders_its_state`. Treats a supplied URL as the host's confirmation that it created and copied the link. The fold is a 2D approximation.
- `lock_grant.rs` · `lock_grant_responds_to_pointer`. The switch reports the live checked state and accepts Space and Enter through shadcn.
- `pin_drop.rs` · `pin_drop_responds_to_pointer`. Uses a retained pin drawing and separate enter/exit-direction poses. Verify the accessible name changes with selection.
- `auto_title.rs` · `auto_title_renders_its_state`, `auto_title_keeps_the_replacement_after_reveal`. Keeps the complete title in layout and for accessibility. A decorative foreground reveal stops after the written title is visible.

## Engine gaps

- The current pose API exposes two-dimensional transforms. Model Coin, Seed Dice and Share Fold approximate the change with retained 2D transforms.
- The flight elements take supplied local geometry. They do not read another subtree's layout or hide an unrelated composer's placeholder. Copy Flight relies on the existing clipboard port and uses a compact selection overlay.
- Attach Bloom uses anchored scale and fade. The retained motion API does not expose animated radial clip geometry as a pose.
- The dial uses a finite critically damped projection when released. Native haptics require a platform interface. Kbd Press offers a scoped key handler and an exported matcher for host-level shortcuts.
- User-visible motion uses themed components and original illustration geometry. Verify exact durations, reduced-motion changes during an interaction, focus return, and idle frame behavior after wiring.
