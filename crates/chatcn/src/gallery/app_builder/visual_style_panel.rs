//! Styling the booking page's headline, and the panel's states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, NamedKey, Scenario, ScenarioError, Signal, div, text_bound};

use super::labelled;
use crate::app_builder::{
    FontChoice, PaletteColor, StyleKey, StyleTarget, StyleValue, VisualStyle, VisualStylePanelProps,
    visual_style_panel, visual_style_to_css,
};
use crate::gallery::{click_named, example, page_frame};
use crate::theme::use_chatcn;

/// The studio's palette.
pub(crate) fn palette() -> Vec<PaletteColor> {
    vec![
        PaletteColor::new("foreground", "#2b211c"),
        PaletteColor::new("muted", "#6e625a"),
        PaletteColor::new("primary", "#a8471f"),
        PaletteColor::new("tint", "#fbe7da"),
        PaletteColor::new("surface", "#ffffff"),
    ]
}

/// The studio's fonts.
pub(crate) fn fonts() -> Vec<FontChoice> {
    vec![
        FontChoice::new("Inter", "sans"),
        FontChoice::new("Fraunces", "serif"),
        FontChoice::new("Mono", "mono"),
    ]
}

/// The headline's style in the code.
pub(crate) fn headline() -> VisualStyle {
    VisualStyle::default()
        .with(StyleKey::Display, StyleValue::word("block"))
        .px(StyleKey::MarginTop, 0.0)
        .px(StyleKey::MarginRight, 0.0)
        .px(StyleKey::MarginBottom, 16.0)
        .px(StyleKey::MarginLeft, 0.0)
        .px(StyleKey::PaddingTop, 0.0)
        .px(StyleKey::PaddingRight, 0.0)
        .px(StyleKey::PaddingBottom, 0.0)
        .px(StyleKey::PaddingLeft, 0.0)
        .px(StyleKey::Width, 488.0)
        .with(StyleKey::Height, StyleValue::Auto)
        .with(StyleKey::Font, StyleValue::word("sans"))
        .px(StyleKey::FontWeight, 600.0)
        .px(StyleKey::FontSize, 46.0)
        .px(StyleKey::LineHeight, 1.15)
        .with(StyleKey::TextColor, StyleValue::word("foreground"))
}

/// The hero's action row: a flex container.
fn actions() -> VisualStyle {
    VisualStyle::default()
        .with(StyleKey::Display, StyleValue::word("flex"))
        .with(StyleKey::Direction, StyleValue::word("row"))
        .with(StyleKey::Justify, StyleValue::word("start"))
        .with(StyleKey::Align, StyleValue::word("center"))
        .px(StyleKey::Gap, 12.0)
        .with(StyleKey::Fill, StyleValue::word("surface"))
        .px(StyleKey::BorderWidth, 0.0)
        .px(StyleKey::Radius, 10.0)
        .px(StyleKey::Opacity, 100.0)
}

/// The demo, the CSS it writes, and the states.
pub fn render() -> Element {
    component(|| {
        let c = use_chatcn();
        let edited: Signal<VisualStyle> = Signal::new(headline());
        page_frame(
            "Visual style panel",
            "Edit the picked element's layout, spacing, type, colour and border; every change shows on the preview as \
             you drag, and a dot resets a property to the code's value.",
            [
                example(
                    "The headline, styled",
                    div()
                        .display(Display::Flex)
                        .gap(16.0)
                        .align_items(Align::Start)
                        .child(
                            visual_style_panel(
                                VisualStylePanelProps::default()
                                    .element(Some(StyleTarget::new("h1").named("Headline").source("app/page.tsx:56")))
                                    .base(headline())
                                    .colors(palette())
                                    .fonts(fonts()),
                            )
                            .value_model(edited),
                        )
                        .child(
                            text_bound(move || edited.with(|s| visual_style_to_css(s, &palette())))
                                .named("visual-style-panel-demo-css")
                                .width(260.0)
                                .font_family(move || c.mono())
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .gap(16.0)
                        .align_items(Align::Start)
                        .child(labelled(
                            "A flex container",
                            visual_style_panel(
                                VisualStylePanelProps::default()
                                    .element(Some(StyleTarget::new("div").named("Actions")))
                                    .base(actions())
                                    .colors(palette()),
                            )
                            .default_value(actions().px(StyleKey::Gap, 8.0)),
                        ))
                        .child(labelled(
                            "Nothing picked",
                            visual_style_panel(VisualStylePanelProps::default()),
                        ))
                        .child(labelled(
                            "Disabled while the agent edits",
                            visual_style_panel(
                                VisualStylePanelProps::default()
                                    .element(Some(StyleTarget::new("h1").named("Headline")))
                                    .base(headline())
                                    .colors(palette())
                                    .fonts(fonts())
                                    .disabled(true)
                                    .disabled_reason(Some("The agent is editing this page.".to_owned())),
                            )
                            .default_value(headline()),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Step the first number up, then reset it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "number-field-input")?;
    s.press(NamedKey::ArrowUp, gui::Modifiers::default().shift(true));
    s.press(NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.frame("stepped")?;
    click_named(s, "visual-style-panel-reset-all")?;
    s.frame("reset")?;
    Ok(())
}
