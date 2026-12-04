//! Web preview: a dev server's Runs page in the frame, its console, the devices, and a crash.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, clock, div, text};

use super::stack;
use crate::gallery::{example, page_frame};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::workspace::{WebPage, WebPreviewDevice, WebPreviewError, WebPreviewLog, WebPreviewLogLevel, web_preview};

const RUNS: [(&str, &str, &str, &str); 5] = [
    ("#482", "Fix flaky checkout test", "Passed", "2 m 14 s"),
    ("#481", "Usage meter card", "Passed", "48 s"),
    ("#480", "Migrate runs to object storage", "Failed", "6 m 02 s"),
    ("#479", "Rate limit the webhooks API", "Passed", "1 m 37 s"),
    ("#478", "Q3 incident review", "Cancelled", "12 s"),
];

fn tile(c: ChatcnHandle, label: &'static str, value: &'static str) -> Div {
    stack(2.0)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(0.0)
        .padding(14.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().fill)
        .child(text(label).text_size(13.0).text_color(move || c.get().fg_muted))
        .child(text(value).text_size(18.0).font_weight(700))
}

/// The page the dev server shows: Relay's runs, laid out for `page.width`.
fn relay(page: &WebPage) -> Div {
    let c = use_chatcn();
    let narrow = page.width.is_some_and(|w| w < 600.0);
    let mut list = stack(0.0);
    for (id, title, state, time) in RUNS {
        let row = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(16.0)
            .height(42.0)
            .border_top(1.0)
            .border_color(move || c.get().border)
            .text_size(13.5)
            .child(
                text(id)
                    .width(52.0)
                    .flex_shrink(0.0)
                    .text_color(move || c.get().fg_muted),
            )
            .child(text(title).flex_grow(1.0).min_width(0.0).truncate(true).nowrap(true));
        list = list.child(if narrow {
            row
        } else {
            row.child(text(state).text_color(move || c.get().fg_muted)).child(
                text(time)
                    .width(80.0)
                    .text_align(TextAlign::End)
                    .text_color(move || c.get().fg_muted),
            )
        });
    }
    let tiles = div()
        .display(Display::Flex)
        .flex_direction(if narrow {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        })
        .gap(12.0)
        .child(tile(c, "Passed", "17"))
        .child(tile(c, "Failed", "2"))
        .child(tile(c, "Median", "1 m 12 s"));
    stack(0.0)
        .width(pct(100.0))
        .background(move || c.get().bg_subtle)
        .text_color(move || c.get().fg)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Between)
                .padding_x(24.0)
                .height(52.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(text("Relay").font_weight(700).text_size(14.0))
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(16.0)
                        .text_size(14.0)
                        .child(text("Runs"))
                        .child(text("Billing").text_color(move || c.get().fg_muted))
                        .child(text("Settings").text_color(move || c.get().fg_muted)),
                ),
        )
        .child(
            stack(20.0)
                .padding(if narrow { 16.0 } else { 32.0 })
                .max_width(720.0)
                .width(pct(100.0))
                .align_self(Align::Center)
                .child(
                    stack(4.0).child(text("Runs").text_size(22.0).font_weight(700)).child(
                        text("Last 20 runs across all projects")
                            .text_size(13.5)
                            .text_color(move || c.get().fg_muted),
                    ),
                )
                .child(tiles)
                .child(list),
        )
}

fn logs() -> Vec<WebPreviewLog> {
    vec![
        WebPreviewLog::new(WebPreviewLogLevel::Info, "Compiled /runs in 412 ms").source(Some("next".to_owned())),
        WebPreviewLog::new(WebPreviewLogLevel::Warn, "Image with src \"/logo.png\" has no width")
            .source(Some("app/layout.tsx:14".to_owned())),
        WebPreviewLog::new(
            WebPreviewLogLevel::Error,
            "TypeError: Cannot read properties of undefined (reading 'limit')\n    at UsageMeter (usage-meter.tsx:3)",
        )
        .source(Some("components/usage-meter.tsx:3".to_owned())),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let frame = |body: Element, h: f32| {
            div()
                .width(pct(100.0))
                .height(h)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .overflow(Overflow::Hidden)
                .child(body)
        };
        let shown = Signal::new(Vec::new());
        let _t = clock::after(Duration::from_millis(600), move || shown.set(logs()));
        let demo = frame(
            web_preview(|page| relay(&page))
                .default_url("localhost:3000")
                .logs(move || shown.get())
                .on_clear_logs(move || shown.set(Vec::new()))
                .on_open(|_| {})
                .into_element(),
            520.0,
        );
        let mobile = frame(
            web_preview(|page| relay(&page))
                .default_url("localhost:3000/runs")
                .default_device(WebPreviewDevice::Mobile)
                .into_element(),
            620.0,
        );
        let crashed = Signal::new(true);
        let error = frame(
            web_preview(|page| relay(&page))
                .default_url("localhost:3000/billing")
                .error(move || {
                    crashed
                        .get()
                        .then(|| WebPreviewError::new("Cannot read properties of undefined (reading 'limit')"))
                })
                .on_retry(move || crashed.set(false))
                .logs(logs())
                .into_element(),
            420.0,
        );
        page_frame(
            "Web preview",
            "A browser frame for the app an agent is building: the address, back and forward, devices, the \
             console, and a calm page when it crashes.",
            [
                example("A dev server", demo),
                example("On a phone", mobile),
                example("A crash", error),
            ],
        )
    })
    .into_element()
}

/// The page, its console, the tablet.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.wait(Duration::from_millis(900));
    s.frame("page")?;
    crate::gallery::click_named(s, "web-preview-console")?;
    s.wait(Duration::from_millis(400));
    s.frame("console")?;
    crate::gallery::click_named(s, "web-preview-tablet")?;
    s.wait(Duration::from_millis(500));
    s.frame("tablet")?;
    Ok(())
}
