//! Hero prompt to image gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{HeroPromptToImageProps, PromptToImagePreset, hero_prompt_to_image};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Hero prompt to image",
        "Play through generation and reveal.",
        [
            example(
                "Demo",
                match crate::gallery::content::picture(240, 240, [247, 189, 102], [62, 54, 137]) {
                    Some(src) => hero_prompt_to_image(
                        HeroPromptToImageProps::default()
                            .title("Put a scene into words.".to_owned())
                            .generate_ms(350)
                            .presets(vec![PromptToImagePreset {
                                id: "dusk".to_owned(),
                                prompt: "Late light on a hillside".to_owned(),
                                label: None,
                                src,
                                reveal_frames: Vec::new(),
                                alt: "Warm light fading into violet".to_owned(),
                                meta: "240 × 240".to_owned(),
                            }]),
                    ),
                    None => gui::text("Image unavailable").into_element(),
                },
            ),
            example(
                "Editable prompt",
                match crate::gallery::content::picture(160, 240, [206, 163, 121], [51, 67, 79]) {
                    Some(src) => hero_prompt_to_image(
                        HeroPromptToImageProps::default()
                            .title("Describe the portrait.".to_owned())
                            .image_start(true)
                            .aspect_ratio(2.0 / 3.0)
                            .on_submit(|_| {})
                            .presets(vec![PromptToImagePreset {
                                id: "portrait".to_owned(),
                                prompt: "A silhouette by the window".to_owned(),
                                label: None,
                                src,
                                reveal_frames: Vec::new(),
                                alt: "A silhouette in lamplight".to_owned(),
                                meta: "Draft".to_owned(),
                            }]),
                    ),
                    None => gui::text("Image unavailable").into_element(),
                },
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "hero-prompt-to-image-generate")?;

    s.frame("generating")?;
    Ok(())
}
