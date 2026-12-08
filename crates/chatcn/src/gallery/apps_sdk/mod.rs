//! Apps SDK widget pages.

use super::Page;

pub mod availability_picker;
pub mod business_profile;
pub mod checklist_widget;
pub mod currency_widget;
pub mod definition_card;
pub mod doc_card;
pub mod file_picker_widget;
pub mod location_picker;
pub mod media_widget;
pub mod message_draft;
pub mod news_stack;
pub mod poll_widget;
pub mod rating_widget;
pub mod rsvp_card;
pub mod sheet_widget;
pub mod slides_widget;
pub mod translation_card;
pub mod widget_skeletons;

pub mod chess_board;
pub mod countdown_widget;
pub mod delegated_payment;
pub mod email_draft;
pub mod explorable_lesson;
pub mod fullscreen_widget;
pub mod instant_checkout;
pub mod kanban_widget;
pub mod list_map_widget;
pub mod oauth_connect;
pub mod pip_widget;
pub mod recipe_card;
pub mod score_card;
pub mod seat_map;
pub mod simulation_widget;
pub mod stock_quote;
pub mod widget_display_modes;
pub mod widget_host_simulator;

/// Apps SDK pages in batch order.
pub const PAGES: &[Page] = &[
    Page::new("slides-widget", slides_widget::render, slides_widget::script),
    Page::new("media-widget", media_widget::render, media_widget::script),
    Page::new("translation-card", translation_card::render, translation_card::script),
    Page::new("location-picker", location_picker::render, location_picker::script),
    Page::new("sheet-widget", sheet_widget::render, sheet_widget::script),
    Page::new("checklist-widget", checklist_widget::render, checklist_widget::script),
    Page::new("rating-widget", rating_widget::render, rating_widget::script),
    Page::new(
        "file-picker-widget",
        file_picker_widget::render,
        file_picker_widget::script,
    ),
    Page::new("definition-card", definition_card::render, definition_card::script),
    Page::new("currency-widget", currency_widget::render, currency_widget::script),
    Page::new("business-profile", business_profile::render, business_profile::script),
    Page::new("message-draft", message_draft::render, message_draft::script),
    Page::new("doc-card", doc_card::render, doc_card::script),
    Page::new("news-stack", news_stack::render, news_stack::script),
    Page::new("widget-skeletons", widget_skeletons::render, widget_skeletons::script),
    Page::new(
        "availability-picker",
        availability_picker::render,
        availability_picker::script,
    ),
    Page::new("rsvp-card", rsvp_card::render, rsvp_card::script),
    Page::new("poll-widget", poll_widget::render, poll_widget::script),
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
    Page::new(
        "delegated-payment",
        delegated_payment::render,
        delegated_payment::script,
    ),
    Page::new("list-map-widget", list_map_widget::render, list_map_widget::script),
    Page::new(
        "simulation-widget",
        simulation_widget::render,
        simulation_widget::script,
    ),
    Page::new(
        "explorable-lesson",
        explorable_lesson::render,
        explorable_lesson::script,
    ),
    Page::new(
        "widget-display-modes",
        widget_display_modes::render,
        widget_display_modes::script,
    ),
    Page::new("pip-widget", pip_widget::render, pip_widget::script),
    Page::new(
        "fullscreen-widget",
        fullscreen_widget::render,
        fullscreen_widget::script,
    ),
    Page::new(
        "widget-host-simulator",
        widget_host_simulator::render,
        widget_host_simulator::script,
    ),
];
