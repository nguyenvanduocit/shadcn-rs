//! MCP app frame: a seat picker hosted in the frame (drawn natively, gui hosts no web content), and loading and
//! errors.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use crate::gallery::{example, page_frame};
use crate::generative_ui::{McpAppFrameProps, mcp_app_frame};
use crate::theme::use_chatcn;

/// A seat map: rows 10 to 17, seats A to F, some taken.
fn seat_picker() -> Element {
    let c = use_chatcn();
    let taken = |row: u32, seat: usize| {
        matches!(
            (row, seat),
            (10 | 14, 0 | 1) | (11, 6) | (12, 2 | 4) | (13, 0) | (15, 5 | 6) | (16, 2) | (17, 4 | 5)
        )
    };
    let rows = (10_u32..18).map(move |row| {
        let seats = ["A", "B", "C", "", "D", "E", "F"]
            .iter()
            .enumerate()
            .map(move |(i, s)| {
                if s.is_empty() {
                    return div().width(16.0);
                }
                let off = taken(row, i);
                div()
                    .size(30.0)
                    .radius(move || c.get().radius.sm)
                    .border(1.0)
                    .border_color(move || c.get().border_strong)
                    .background(move || if off { c.get().fill_active } else { c.get().card })
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted)
                    .child(text(if off { String::new() } else { (*s).to_owned() }))
            });
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .child(
                text(row.to_string())
                    .width(24.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
            )
            .children(seats)
    });
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding(16.0)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(text("UA 1532").font_weight(600))
                .child(text("SFO to JFK, Thu, Nov 6").text_color(move || c.get().fg_muted)),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::Center)
                .gap(6.0)
                .children(rows),
        )
        .child(
            text("Rows 10 to 13 are Economy Plus, +$89")
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
        )
        .into_element()
}

/// United's seat picker, opened by choose_seat.
#[must_use]
pub fn seats() -> McpAppFrameProps {
    McpAppFrameProps::new("United")
        .tool_name(Some("choose_seat".to_owned()))
        .view_with(seat_picker)
}

fn column() -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "MCP app frame",
        "Hosts an MCP App's view with its attribution, loading and errors, full screen and picture in picture.",
        [
            example("MCP App", mcp_app_frame(seats())),
            example(
                "Loading and errors",
                column()
                    .child(mcp_app_frame(
                        McpAppFrameProps::new("United")
                            .tool_name(Some("choose_seat".to_owned()))
                            .initial_height(200.0),
                    ))
                    .child(mcp_app_frame(
                        McpAppFrameProps::new("Linear")
                            .tool_name(Some("create_issue".to_owned()))
                            .error(Some("The server returned 404 for ui://linear/issue-form.".to_owned()))
                            .on_retry(|| {}),
                    ))
                    .child(mcp_app_frame(
                        McpAppFrameProps::new("Figma")
                            .tool_name(Some("open_file".to_owned()))
                            .timeout_ms(0)
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// The frame at rest.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
