# CHATCN-B13 handoff (Generative UI), 2026-12-04

Claims: `crates/chatcn/src/generative_ui`, `crates/chatcn/src/gallery/generative_ui`, `crates/chatcn/src/gallery/mod.rs`
(the Generative UI line only), `crates/chatcn/tests/generative_ui.rs`.

## Done (element, page, tests green plain and `GUI_COLD_CHECK=1`)

| Element | Module | Gallery page | Tests (`tests/generative_ui.rs`) |
|---|---|---|---|
| gen-ui-renderer | `gen_ui.rs`, `gen_ui_spec.rs` | `gen-ui-renderer` | `gen_ui_*` ×6, unit tests in `gen_ui_spec` ×3 |
| chart | `chart.rs` | `chart` | `chart_*` ×6 |
| stat-card | `stat_card.rs` | `stat-card` | `stat_card_*` ×3 |
| comparison-table | `comparison_table.rs` | `comparison-table` | `comparison_table_*` ×3 |
| form-widget | `form_widget.rs` (+ `pattern.rs`) | `form-widget` | `form_widget_*` ×4 |
| calculator-widget | `calculator_widget.rs` | `calculator-widget` | `calculator_widget_*` ×3 |
| weather-card | `weather_card.rs` | `weather-card` | `weather_card_*` ×3 |
| timeline-widget | `timeline_widget.rs` | `timeline-widget` | `timeline_widget_*` ×2 |
| confirmation-card | `confirmation_card.rs` | `confirmation-card` | `confirmation_card_*` ×4 |

The renderer is built on `agents::ToolRenderers`. Each widget type is an entry: a widget is a `ToolSource` whose
`name` is the type and whose `input` is the props. The fallback is the unknown-type error, so an app's own
renderers extend the same registry.

- `gen_ui_renderers(on_action)` covers the `render_ui`, `show_ui` and `genui` tools. `gen_ui_from_part` reads
  `data-genui` parts.
- A2UI input goes through `from_a2ui`.
- Actions go through one `on_action` as a `GenUiAction`. `form.submit` and `confirm` carry an `ActionReply`. When
  there is no `on_action`, the reply is answered `done` so the widget does not hang.

Session 2 built the other ten, each with its page and tests (all 65 scenarios green plain and cold):
card-carousel, map-placeholder (typed input, issue 489), mcp-app-frame (typed view slot, issue 490), event-card
(`build_ics`, `google_calendar_url`, `outlook_calendar_url` public), product-card, flight-card, order-summary
(hold by pointer drag; keyboard arms then pays, issue 507), contact-card, quick-replies, ticker-card. `carousel` and
`map` are in `gen_ui` and `GEN_UI_TYPES`. Glyphs are all used (unused `droplets` removed); `parts::Timer` makes a
widget's timers in the component's scope, so a view rebuilt by a click does not cancel them.

## Left

1. Gallery shots against the preview PNGs are not taken yet:
   `cargo run -p chatcn --features gallery --example gallery -- --shots target/chatcn-shots <page> [--dark]`.
2. `cargo clippy -p chatcn --features gallery --no-deps --lib --test generative_ui -- -D warnings` is clean
   (round 2). `tools/check.sh` has not run yet; it waits for the other lanes' files to build.

## Round 2 (Codex QA, 12 findings), each with a test in `tests/generative_ui.rs`

| # | Fix (class closed) | Test |
|---|---|---|
| 1, 3 | `parts::release_on_change`: a pending request blocks a second one even when the app controls the status, until that status changes. Applied in order-summary, form-widget, confirmation-card, event-card and product-card (every widget that sends an `ActionReply`). | `order_summary_controlled_review_pays_once_*`, `form_widget_controlled_editing_submits_once_*`, `event_card_controlled_reply_sends_once_*`, `product_card_controlled_idle_adds_once_*` |
| 2 | confirmation-card: the clock runs until the card settles, and expiry is judged by the deadline (`past_deadline`), so a late failure is expired, with no retry. | `confirmation_card_a_failure_after_the_deadline_*` |
| 4 | gen-ui: a stack keys a child by `#id` when it has one, else by type and index (`child_keys`). Children resolve their path when they read it, so a moved child keeps its state. | `gen_ui_a_sibling_inserted_before_a_form_*` |
| 5 | quick-replies: what is sent comes from the current options (selected and enabled, `live_picks`), and a watch drops picks whose option went away or was disabled. | `quick_replies_a_pick_disabled_through_props_*` |
| 6 | gen-ui form: `validation()` maps required, minLength, maxLength, pattern, patternMessage, min and max in one place. A wrong type is a path error. | `gen_ui_form_maps_every_validation_key_*` |
| 7 | A2UI: the latest definition of an id wins. | `gen_ui_a2ui_the_latest_surface_update_*` |
| 8 | JSON `\u`: a surrogate pair is joined, and a lone half becomes U+FFFD. While streaming, a pair cut between its halves waits. There is one parser, so this one fix covers the streaming path too. | `gen_ui_json_escapes_join_surrogate_pairs_*` |
| 9 | spec: non-array `children` and non-object `props` are `Invalid` (the visible error). | `gen_ui_a_wrong_shape_is_a_visible_error_*` |
| 10 | `resolve_gen_ui` is the one gate. Text is checked by bytes. A value is checked by depth (an iterative walk) and by JSON size (a counting writer that stops at the limit). A2UI output is checked after conversion. | `gen_ui_a_parsed_value_meets_the_same_limits_*` |
| 11 | ICS: `URL` is a URI value, so it gets no TEXT escaping. Control characters are dropped. It is still folded. | `event_card_ics_writes_a_url_as_a_uri_*` |
| 12 | money: `parts::minor_digits` holds the ISO 4217 table (0 for JPY, KRW and others; 3 for BHD, IQD, JOD, KWD, LYD, OMR and TND). `money_with` is the one writer; the ticker uses it too. | `money_uses_the_currency_minor_unit_*` |

## Fixed on the way

- `form_widget`: a row registered its focus handle by writing a signal during its render. The engine refused it
  ("a render wrote live state"). The fix is a `focus_to` request that a row's watch serves.
- `chart`: the labels over the bars kept their `left` from mount (the slot count was read untracked). The cold
  check caught it while the spec streamed.
- `pattern`: an unbounded `+` stopped after two steps, because its "nothing new" check ran after the step's ends
  had joined `reached`.
- `calculator_widget` test: the expected savings figure was wrong. 400 × 163.879 = 65,551.6.

## Edits outside the claims (helpers made shareable, per the brief)

- `agents/mod.rs`: `mod renderers` became `pub(crate) mod renderers`, for `text_field`.
- `research/mod.rs`: `mod selection_toolbar` became `pub(crate) mod selection_toolbar`, and `slide_in` became
  `pub(crate)`.

## Issues filed (docs/issues.tsv, POST-RELEASE)

| Line | Gap |
|---|---|
| 484 | no aria-busy |
| 485 | slider thumb name and value text |
| 486 | sticky positioning |
| 487 | chart tokens in the theme |
| 488 | native date input |
| 489 | map tiles |
| 490 | web content for mcp-app-frame |
| 491 | error boundary per widget |
| 502 | aria-keyshortcuts (quick-replies) |
| 503 | image grayscale filter (map-placeholder) |
| 504 | smooth scroll_to (card-carousel) |
| 505 | coarse-pointer query (contact-card) |
| 506 | IANA zone names (contact-card, event-card) |
| 507 | key-up event (order-summary hold) |
| 508 | blur filter (label crossfades) |
| 509 | locale number formatting (EUR) |
