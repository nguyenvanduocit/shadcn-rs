Status: CODED

# CHATCN-B31 · Apps SDK 2

B31 adds all 18 widget modules and gallery pages, plus 22 focused scenario and model test definitions. The files are unwired. Standalone rustfmt parsing and formatting and a manifest inventory completed. Cargo, tests, cold scenarios and visual comparisons were reserved for the verifier.

B31 uses B30's widget frame, action, toggle and status helpers, the location picker base data and the availability picker time formatter. It also reuses the existing action-reply and one-press guards. B30's files and both Apps SDK module indexes are untouched.

## Wiring

Append after B30 in `crates/chatcn/src/apps_sdk/mod.rs`:

```rust
mod b31_parts;
pub use b31_parts::{AppTimerStatus, AppWidgetSlot, AppWidgetStatus};
mod chess_board_rules;
mod stock_quote;
pub use stock_quote::{StockPoint, StockStat, StockMarket, StockQuoteProps, stock_quote};
mod email_draft;
pub use email_draft::{EmailRecipient, EmailDraftValue, EmailDraftStatus, EmailDraftProps, email_draft};
mod oauth_connect;
pub use oauth_connect::{OAuthService, OAuthScope, OAuthConnectStatus, OAuthConnectProps, oauth_connect};
mod kanban_widget;
pub use kanban_widget::{KanbanColumn, KanbanTask, KanbanMove, KanbanWidgetProps, kanban_widget};
mod score_card;
pub use score_card::{ScoreTeam, ScorePhase, ScoreEventKind, ScoreEvent, ScoreCardProps, score_card};
mod recipe_card;
pub use recipe_card::{RecipeIngredient, RecipeStep, RecipeImage, RecipeCardProps, recipe_card};
mod countdown_widget;
pub use countdown_widget::{CountdownMode, CountdownWidgetProps, countdown_widget};
mod chess_board;
pub use chess_board::{CHESS_START_FEN, ChessOrientation, ChessPlayer, ChessMove, ChessBoardProps, chess_board};
mod seat_map;
pub use seat_map::{SeatMapSeat, SeatMapRow, SeatMapTier, SeatMapLayout, SeatMapStatus, SeatMapProps, seat_map};
mod instant_checkout;
pub use instant_checkout::{CheckoutLine, CheckoutAddress, CheckoutShipping, CheckoutPayment, CheckoutOrder, CheckoutStatus, InstantCheckoutProps, quote_checkout, instant_checkout};
mod delegated_payment;
pub use delegated_payment::{DelegatedMerchant, DelegatedExpiry, DelegatedGrant, DelegatedCharge, DelegatedStatus, DelegatedPaymentProps, delegated_payment};
mod list_map_widget;
pub use list_map_widget::{MapPlace, ListMapWidgetProps, list_map_widget};
mod simulation_widget;
pub use simulation_widget::{SimulationModel, SimulationValues, SimulationParam, SimulationRun, projectile, compound, SimulationWidgetProps, simulation_widget};
mod explorable_lesson;
pub use explorable_lesson::{LessonValues, LessonFrame, LessonDrawing, LessonParam, LessonStep, ExplorableLessonProps, explorable_lesson};
mod widget_display_modes;
pub use widget_display_modes::{WidgetDisplayMode, PipCorner, WidgetSafeArea, WidgetStrategy, WidgetModeContext, use_widget_display_mode, WidgetDisplayModesProps, widget_display_modes};
mod pip_widget;
pub use pip_widget::{PipWidgetProps, pip_widget};
mod fullscreen_widget;
pub use fullscreen_widget::{FullscreenWidgetProps, fullscreen_widget};
mod widget_host_simulator;
pub use widget_host_simulator::{WidgetHostTool, WidgetDevice, WidgetHostEvent, WidgetHostContext, use_widget_host, WidgetHostSimulatorProps, widget_host_simulator};
```

Append these declarations in `crates/chatcn/src/gallery/apps_sdk/mod.rs`:

```rust
pub mod stock_quote;
pub mod email_draft;
pub mod oauth_connect;
pub mod kanban_widget;
pub mod score_card;
pub mod recipe_card;
pub mod countdown_widget;
pub mod chess_board;
pub mod seat_map;
pub mod instant_checkout;
pub mod delegated_payment;
pub mod list_map_widget;
pub mod simulation_widget;
pub mod explorable_lesson;
pub mod widget_display_modes;
pub mod pip_widget;
pub mod fullscreen_widget;
pub mod widget_host_simulator;
```

Append these entries to the existing `PAGES` array after B30:

```rust
Page::new("stock-quote", stock_quote::render, stock_quote::script),
Page::new("email-draft", email_draft::render, email_draft::script),
Page::new("oauth-connect", oauth_connect::render, oauth_connect::script),
Page::new("kanban-widget", kanban_widget::render, kanban_widget::script),
Page::new("score-card", score_card::render, score_card::script),
Page::new("recipe-card", recipe_card::render, recipe_card::script),
Page::new("countdown-widget", countdown_widget::render, countdown_widget::script),
Page::new("chess-board", chess_board::render, chess_board::script),
Page::new("seat-map", seat_map::render, seat_map::script),
Page::new("instant-checkout", instant_checkout::render, instant_checkout::script),
Page::new("delegated-payment", delegated_payment::render, delegated_payment::script),
Page::new("list-map-widget", list_map_widget::render, list_map_widget::script),
Page::new("simulation-widget", simulation_widget::render, simulation_widget::script),
Page::new("explorable-lesson", explorable_lesson::render, explorable_lesson::script),
Page::new("widget-display-modes", widget_display_modes::render, widget_display_modes::script),
Page::new("pip-widget", pip_widget::render, pip_widget::script),
Page::new("fullscreen-widget", fullscreen_widget::render, fullscreen_widget::script),
Page::new("widget-host-simulator", widget_host_simulator::render, widget_host_simulator::script),
```

Keep the existing Apps SDK category registration from B30. Add `mod apps_sdk_batch31;` alongside B30's `mod apps_sdk;` in `crates/chatcn/tests/it/main.rs`.

## Element files and verifier checks

Source and gallery files share the same basename in their respective `apps_sdk/` directories. The re-export block lists the public types and functions per element. Test definitions are in `crates/chatcn/tests/it/apps_sdk_batch31.rs`.

| File | Tests | Verifier focus |
| --- | --- | --- |
| `stock_quote.rs` | `stock_quote_scrubs_and_clears_the_measure` | Compare chart geometry against its measured bounds, Shift selection, day versus range baseline, and rejected alert edits. |
| `email_draft.rs` | `email_draft_undo_cancels_delivery_and_can_resend` | Check recipient commit and backspace, IME, controlled draft replacement while queued, and undo boundaries. |
| `oauth_connect.rs` | `oauth_connect_submits_only_selected_and_required_scopes_once` | Verify required/read/write distinctions, optional selection reconciliation, and one connect report per authorization state. |
| `kanban_widget.rs` | `kanban_widget_advance_moves_the_task_into_done` | Exercise cross-column drag, Space grab and Escape return, controlled refusal, and focus when a moved task enters a windowed column. |
| `score_card.rs` | `score_card_names_the_selected_event` | Check event mark geometry, accessible goal and phase changes, Follow, and the event fold. |
| `recipe_card.rs` | `recipe_card_rescales_method_and_ingredients_together` | Check whole-ingredient rounding, substitutions, shopping list replies, and per-step timer cancellation on unmount. |
| `countdown_widget.rs` | `countdown_widget_pauses_without_consuming_remaining_seconds`, `countdown_widget_reaches_a_changed_wall_clock_target_without_a_running_tape` | Check paused and resumed time, absolute target jumps, named zone rules, and deadline announcements. |
| `chess_board.rs` | `chess_board_plays_a_legal_suggestion_with_san`, `chess_board_replays_mate_and_refuses_illegal_history` | Check castling through check, en passant pins, promotions, SAN, checkmate and stalemate. The new private rules file owns FEN and UCI interpretation. |
| `seat_map.rs` | `seat_map_swaps_to_the_next_seat_at_a_cap_of_one` | Check aisle skipping, RTL, taken and held seats, price words, and focus across a window boundary. |
| `instant_checkout.rs` | `instant_checkout_quotes_delivery_tax_and_rejects_overflow`, `instant_checkout_confirm_is_held_until_the_status_changes` | Check exact minor units, tax and overflow, radio selection, disabled processing, declined method, and paid receipt. |
| `delegated_payment.rs` | `delegated_payment_revoke_requires_a_second_press_before_expiry` | Check allowed merchant IDs and future expiries, token masking, charge-segment matching, and timed revoke. |
| `list_map_widget.rs` | `list_map_widget_selects_and_clears_a_place` | Check focus and pointer parity, retained selection, and the list-only narrow layout. |
| `simulation_widget.rs` | `simulation_widget_pure_models_preserve_their_known_limits`, `simulation_widget_playback_finishes_on_its_clock` | Check common scaling of the last/current run, autoplay after controlled updates, gravity, and pause/resume. |
| `explorable_lesson.rs` | `explorable_lesson_applies_a_step_to_its_live_explanation` | Check slider normalization and that the same effective frame is passed to prose and drawing after each accepted update. |
| `widget_display_modes.rs` | `widget_display_modes_keeps_its_child_when_mode_changes` | Confirm retained content when changing modes, modal and PiP focus return, and carousel scrolling. |
| `pip_widget.rs` | `pip_widget_minimize_hides_the_body_but_keeps_a_summary` | Check parked corner semantics, keyboard moves, grip drag and a retained minimized body. |
| `fullscreen_widget.rs` | `fullscreen_widget_escape_closes_the_controlled_scene` | Check the modal focus scope, IME-safe Escape, safe areas, and composer layout in constrained viewports. |
| `widget_host_simulator.rs` | `widget_host_simulator_logs_and_settles_a_tool_call` | Check child context through mode, theme and direction changes, JSON error positions, and the windowed host log. |

## Engine and host gaps

- The native floating regions use measured bounds, safe-area padding and layers. Browser-style reparenting, exact card-to-window clip transitions, rubber-band travel, and system PiP are outside the native frame used here. Test embedded absolute hosts and full-window placement under clipped ancestors.
- The countdown uses GUI clocks and the existing common-zone rules. Unsupported zone names display UTC. The library formats amounts with its existing minor-unit and decimal separator rules. Full locale tables and complete per-string label objects remain differences from the browser widgets.
- The stock chart, score, seat totals and checkout present bound values directly. Browser digit-roll effects and exact per-state motion remain verifier follow-ups. The lesson changes accepted values directly, so the library keeps the picture and prose in sync without a pointer tween.
- Email delivery and OAuth consent are host operations. The email app callback takes the typed draft, and the widget only opens an external client if the host wires that action. Checkout and delegated payment emit exact minor-unit choices to the host and never issue or transfer funds.
- The host simulator is local and uses synchronous typed tool results. It exposes a GUI context for its native child. Connecting a real ChatGPT Apps or MCP host remains an application adapter task.
- List-map takes B30 vector feature data, with a 600×400 base and normalized pin coordinates. It does not fetch map tiles. Verify visual placement in the wide variant and pointer/keyboard parity against the gallery.

## Self-check

- Matched the 39 owned Rust files against the GUI, primitives, shadcn, and chatcn source signatures. Rechecked the B30 widget helpers, location data and time formatter, and the scenario support imports.
- Projected map pins to a keyed item that satisfies `each`'s `Eq` bound while preserving the public coordinate types. Removed redundant clones of copyable row handles and unused imports, and made minor-unit arithmetic explicit.
- Standalone rustfmt passed. Cargo and scenarios remain pending verifier execution.
