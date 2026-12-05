//! Computer use pages. One `pub mod` and one `PAGES` line per element.

use gui::prelude::*;
use gui::{Div, div, text};

use super::Page;
use crate::theme::use_chatcn;

/// A run as frames, scrubbed and stepped.
pub mod action_filmstrip;
/// The browser the agent drives, taken over and handed back.
pub mod agent_browser_frame;
/// The cursor over a recorded shopping run.
pub mod agent_cursor;
/// The run's clicks and typing as a log.
pub mod dom_action_log;
/// A filled expense, reviewed before submit.
pub mod form_fill_review;
/// Tabs worked in at once.
pub mod parallel_tabs;
/// Confirming a payment, a send and a sign-in.
pub mod sensitive_action_gate;
/// The store page as the model reads it.
pub mod set_of_marks;
/// Signing in and handing the browser back.
pub mod sign_in_handoff;

/// A label over its example.
pub(crate) fn labelled(label: &'static str, body: impl gui::IntoElement) -> Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .min_width(0.0)
        .child(
            text(label)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_muted),
        )
        .child(body)
}

/// A small box with a word in it: a mock control.
fn control(word: &'static str, filled: bool) -> Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .height(22.0)
        .padding_x(8.0)
        .radius(4.0)
        .border(1.0)
        .border_color(move || Some(c.get().border_strong))
        .background(move || filled.then(|| c.get().fg))
        .text_color(move || if filled { c.get().bg } else { c.get().fg })
        .text_size(9.0)
        .font_weight(500)
        .child(text(word))
}

/// The pages' mock store page: a header, a product picture and the buy box. Drawn, not captured.
pub(crate) fn shop_page() -> Div {
    let c = use_chatcn();
    div()
        .named("mock-shop")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .size(pct(100.0))
        .background(move || Some(c.get().bg))
        .text_color(move || c.get().fg)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .height(36.0)
                .padding_x(12.0)
                .border_bottom(1.0)
                .border_color(move || Some(c.get().border))
                .text_size(10.0)
                .child(text("Northtrail").font_weight(700))
                .child(text("Trail").text_color(move || c.get().fg_muted))
                .child(text("Road").text_color(move || c.get().fg_muted))
                .child(
                    div()
                        .flex_grow(1.0)
                        .height(20.0)
                        .radius(4.0)
                        .border(1.0)
                        .border_color(move || Some(c.get().border_strong)),
                )
                .child(control("Cart", false)),
        )
        .child(
            div()
                .display(Display::Flex)
                .gap(16.0)
                .padding(12.0)
                .flex_grow(1.0)
                .child(
                    div()
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .radius(6.0)
                        .background(move || Some(c.get().surface)),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .child(text("Ridge Runner 2").text_size(14.0).font_weight(700))
                        .child(text("$118.00").text_size(11.0).font_weight(600))
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(6.0)
                                .child(control("9", false))
                                .child(control("10", false))
                                .child(control("10.5", true))
                                .child(control("11", false)),
                        )
                        .child(control("Add to cart · $118.00", true))
                        .child(control("Save for later", false)),
                ),
        )
}

/// A box of the screen's shape that positions what is laid over it.
pub(crate) fn screen_box(width: f32) -> Div {
    let c = use_chatcn();
    div()
        .position(Position::Relative)
        .width(width)
        .aspect_ratio(1.6)
        .radius(10.0)
        .border(1.0)
        .border_color(move || Some(c.get().border))
        .overflow(Overflow::Hidden)
}

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("agent-cursor", agent_cursor::render, agent_cursor::script),
    Page::new("set-of-marks", set_of_marks::render, set_of_marks::script),
    Page::new(
        "agent-browser-frame",
        agent_browser_frame::render,
        agent_browser_frame::script,
    ),
    Page::new("action-filmstrip", action_filmstrip::render, action_filmstrip::script),
    Page::new("parallel-tabs", parallel_tabs::render, parallel_tabs::script),
    Page::new("form-fill-review", form_fill_review::render, form_fill_review::script),
    Page::new(
        "sensitive-action-gate",
        sensitive_action_gate::render,
        sensitive_action_gate::script,
    ),
    Page::new("sign-in-handoff", sign_in_handoff::render, sign_in_handoff::script),
    Page::new("dom-action-log", dom_action_log::render, dom_action_log::script),
];
