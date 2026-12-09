//! Style picker examples.
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::media::{StylePickerProps, StylePreset, style_picker};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        let styles = [
            "Blue hour",
            "Rose dusk",
            "Warm haze",
            "Low contrast",
            "Night",
            "Daylight",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, label)| StylePreset {
            id: format!("look-{i}"),
            label: label.to_owned(),
            thumbnail: super::scene(u8::try_from(i % 3).unwrap_or_default()),
            disabled: i == 4,
            ..Default::default()
        })
        .collect::<Vec<_>>();
        page_frame(
            "Style picker",
            "Pick one treatment or combine several under a selection limit.",
            [
                example(
                    "Choose two",
                    style_picker(
                        StylePickerProps::default()
                            .styles(styles.clone())
                            .multiple(true)
                            .max(Some(2))
                            .columns(Some(3)),
                    ),
                ),
                example(
                    "Single choice",
                    style_picker(
                        StylePickerProps::default()
                            .styles(styles)
                            .none_option(Some("Original".to_owned()))
                            .columns(Some(3)),
                    ),
                ),
                example("Loading", style_picker(StylePickerProps::default().loading(true))),
            ],
        )
    })
    .into_element()
}

/// Exercise the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "style-picker-tile")?;
    s.frame("selected")?;
    Ok(())
}
