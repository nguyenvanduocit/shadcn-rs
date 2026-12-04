//! Preview toolbar: a mock page with the toolbar at its bottom; Select outlines the hero button with its chip,
//! the other tools say what they do.

use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Modifiers, Scenario, ScenarioError, Signal, div, text};

use crate::code::{
    PreviewSelectionProps, PreviewTool, PreviewToolbarProps, SelectionVariant, preview_selection, preview_toolbar,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let tool = Signal::new(Some(PreviewTool::Select));
        let page = div()
            .named("preview-toolbar-demo")
            .position(Position::Relative)
            .width(560.0)
            .height(320.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().bg)
            .padding(32.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(text("Ship faster with agents").text_size(22.0).font_weight(600))
            .child(text("Preview your app, point at what to change, and ask.").text_color(move || c.get().fg_muted))
            .child(
                div()
                    .width(120.0)
                    .height(36.0)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().primary)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .text_color(move || c.get().primary_fg)
                    .child(text("Get started")),
            )
            .child(show(
                move || tool.get() == Some(PreviewTool::Select),
                || {
                    preview_selection(
                        PreviewSelectionProps::new(32.0, 115.0, 120.0, 36.0)
                            .label(Some("Button".to_owned()))
                            .variant(SelectionVariant::Selected),
                    )
                },
            ))
            .child(preview_toolbar(PreviewToolbarProps::default()).tool(tool));
        page_frame(
            "Preview toolbar",
            "Select, edit text, draw or comment on a live preview, by click or by key.",
            [example("Preview toolbar", page)],
        )
    })
    .into_element()
}

/// Pick Draw by its key, then drop it with Escape.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("select")?;
    s.shortcut('d', Modifiers::default());
    s.settle()?;
    s.frame("draw")?;
    s.press(gui::NamedKey::Escape, Modifiers::default());
    s.settle()?;
    s.frame("interact")?;
    Ok(())
}
