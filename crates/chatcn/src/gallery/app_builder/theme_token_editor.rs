//! The booking page's theme tokens edited live: the page follows the sliders, and the editor's states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Color, Element, IntoElement, NamedKey, Scenario, ScenarioError, Signal, div};

use super::{Palette, booking_page, kiln, labelled};
use crate::app_builder::{
    ContrastPair, ThemePreset, ThemeTokenDef, ThemeTokenEditorProps, ThemeValues, color_value, theme_token_editor,
};
use crate::gallery::{click_named, example, page_frame};

/// The tokens offered.
pub(crate) fn tokens() -> Vec<ThemeTokenDef> {
    vec![
        ThemeTokenDef::color("--primary", "Primary"),
        ThemeTokenDef::color("--background", "Background"),
        ThemeTokenDef::color("--foreground", "Foreground"),
        ThemeTokenDef::color("--accent", "Accent"),
        ThemeTokenDef::length("--radius", "Radius", 0.0, 24.0, 1.0, "px"),
        ThemeTokenDef::font("--font", "Font", &["Sans", "Serif", "Mono"]),
    ]
}

/// The app's tokens now.
pub(crate) fn base() -> ThemeValues {
    [
        ("--primary", "oklch(0.52 0.135 42)"),
        ("--background", "oklch(0.98 0.006 75)"),
        ("--foreground", "oklch(0.26 0.02 50)"),
        ("--accent", "oklch(0.93 0.035 55)"),
        ("--radius", "10px"),
        ("--font", "Sans"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

/// The pairs to check.
pub(crate) fn pairs() -> Vec<ContrastPair> {
    vec![
        ContrastPair::new("Text on background", "--foreground", "--background"),
        ContrastPair::new("Text on primary", "--background", "--primary"),
        ContrastPair::new("Large text on accent", "--primary", "--accent").large(true),
    ]
}

/// The presets.
pub(crate) fn presets() -> Vec<ThemePreset> {
    vec![
        ThemePreset::new(
            "Kiln",
            &[
                ("--primary", "oklch(0.52 0.135 42)"),
                ("--background", "oklch(0.98 0.006 75)"),
                ("--accent", "oklch(0.93 0.035 55)"),
            ],
        ),
        ThemePreset::new(
            "Glaze",
            &[
                ("--primary", "oklch(0.5 0.09 200)"),
                ("--background", "oklch(0.98 0.008 200)"),
                ("--accent", "oklch(0.93 0.03 200)"),
            ],
        ),
        ThemePreset::new(
            "Night kiln",
            &[
                ("--primary", "oklch(0.7 0.15 45)"),
                ("--background", "oklch(0.2 0.01 50)"),
                ("--foreground", "oklch(0.95 0.01 70)"),
            ],
        ),
    ]
}

/// The booking page's palette from the tokens.
fn palette_of(v: &ThemeValues) -> Palette {
    let k = kiln();
    let get = |name: &str, or: Color| v.get(name).and_then(|x| color_value(x)).unwrap_or(or);
    let radius = v
        .get("--radius")
        .and_then(|r| r.trim_end_matches("px").parse::<f32>().ok())
        .unwrap_or(k.radius);
    Palette {
        primary: get("--primary", k.primary),
        bg: get("--background", k.bg),
        text: get("--foreground", k.text),
        tint: get("--accent", k.tint),
        radius,
        ..k
    }
}

/// The demo beside the page it themes, then the states.
pub fn render() -> Element {
    component(|| {
        let values: Signal<ThemeValues> = Signal::new(base());
        page_frame(
            "Theme token editor",
            "Edit the app's tokens and watch the preview follow as you drag: OKLCH sliders drawn in the colour, \
             presets, a live WCAG check and Copy CSS.",
            [
                example(
                    "The studio's theme",
                    div()
                        .display(Display::Flex)
                        .gap(16.0)
                        .align_items(Align::Start)
                        .child(
                            theme_token_editor(
                                ThemeTokenEditorProps::default()
                                    .tokens(tokens())
                                    .base(base())
                                    .pairs(pairs())
                                    .presets(presets())
                                    .default_open_token(Some("--primary".to_owned())),
                            )
                            .value_model(values),
                        )
                        .child(
                            div()
                                .named("theme-token-editor-demo-page")
                                .width(456.0)
                                .height(336.0)
                                .overflow(Overflow::Hidden)
                                .radius(12.0)
                                .child(
                                    div()
                                        .origin(gui::style::Origin::At([gui::Calc::px(0.0), gui::Calc::px(0.0)]))
                                        .scale(0.6)
                                        .child(booking_page(move || values.with(palette_of))),
                                ),
                        ),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .gap(16.0)
                        .align_items(Align::Start)
                        .child(labelled(
                            "A failing pair",
                            theme_token_editor(
                                ThemeTokenEditorProps::default()
                                    .tokens(tokens())
                                    .base(base())
                                    .pairs(pairs()),
                            )
                            .default_value(
                                [("--background".to_owned(), "oklch(0.7 0.05 42)".to_owned())]
                                    .into_iter()
                                    .collect(),
                            ),
                        ))
                        .child(labelled(
                            "Disabled while the agent builds",
                            theme_token_editor(
                                ThemeTokenEditorProps::default()
                                    .tokens(tokens())
                                    .base(base())
                                    .disabled(true),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Darken the primary with the keyboard, then pick a preset.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "theme-token-editor-slider")?;
    s.press(NamedKey::ArrowLeft, gui::Modifiers::default().shift(true));
    s.settle()?;
    s.frame("darker")?;
    click_named(s, "theme-token-editor-preset")?;
    s.frame("preset")?;
    Ok(())
}
