//! Generative UI pages. One `pub mod` and one `PAGES` line per element.

use super::Page;

pub mod calculator_widget;
pub mod card_carousel;
pub mod chart;
pub mod comparison_table;
pub mod confirmation_card;
pub mod contact_card;
pub mod event_card;
pub mod flight_card;
pub mod form_widget;
pub mod gen_ui_renderer;
pub mod map_placeholder;
pub mod mcp_app_frame;
pub mod order_summary;
pub mod product_card;
pub mod quick_replies;
pub mod stat_card;
pub mod ticker_card;
pub mod timeline_widget;
pub mod weather_card;

/// The Generative UI pages, in the docs' order.
pub const PAGES: &[Page] = &[
    Page::new("gen-ui-renderer", gen_ui_renderer::render, gen_ui_renderer::script),
    Page::new("chart", chart::render, chart::script),
    Page::new("stat-card", stat_card::render, stat_card::script),
    Page::new("comparison-table", comparison_table::render, comparison_table::script),
    Page::new("form-widget", form_widget::render, form_widget::script),
    Page::new(
        "calculator-widget",
        calculator_widget::render,
        calculator_widget::script,
    ),
    Page::new("card-carousel", card_carousel::render, card_carousel::script),
    Page::new("map-placeholder", map_placeholder::render, map_placeholder::script),
    Page::new("weather-card", weather_card::render, weather_card::script),
    Page::new("timeline-widget", timeline_widget::render, timeline_widget::script),
    Page::new(
        "confirmation-card",
        confirmation_card::render,
        confirmation_card::script,
    ),
    Page::new("mcp-app-frame", mcp_app_frame::render, mcp_app_frame::script),
    Page::new("event-card", event_card::render, event_card::script),
    Page::new("product-card", product_card::render, product_card::script),
    Page::new("flight-card", flight_card::render, flight_card::script),
    Page::new("order-summary", order_summary::render, order_summary::script),
    Page::new("contact-card", contact_card::render, contact_card::script),
    Page::new("quick-replies", quick_replies::render, quick_replies::script),
    Page::new("ticker-card", ticker_card::render, ticker_card::script),
];
