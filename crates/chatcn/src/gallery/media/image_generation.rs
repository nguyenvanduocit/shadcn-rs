//! Image generation examples.
use super::column;
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::media::{GenerationStatus, ImageGenerationProps, image_generation};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        let status = Signal::new(GenerationStatus::Generating);
        let stage = move || status.get();
        let images = super::variations();
        page_frame(
            "Image generation",
            "Review outgoing variations, provider progress, and recovery states.",
            [
                example(
                    "Progress and variations",
                    column(8.0)
                        .child(super::demo_button(
                            "image-generation-demo-finish",
                            "Finish render",
                            move || status.set(GenerationStatus::Done),
                        ))
                        .child(image_generation(
                            ImageGenerationProps::default()
                                .prompt("A mountain observatory at dusk".to_owned())
                                .status(stage)
                                .images(images)
                                .progress(Some(68.0))
                                .eta_ms(Some(4200))
                                .settings(vec!["Illustration".to_owned()])
                                .on_upscale(|_| {}),
                        )),
                ),
                example(
                    "Queued and blocked",
                    column(12.0)
                        .child(image_generation(
                            ImageGenerationProps::default()
                                .status(GenerationStatus::Queued)
                                .queue_position(Some(1))
                                .on_cancel(|| {}),
                        ))
                        .child(image_generation(
                            ImageGenerationProps::default()
                                .status(GenerationStatus::Blocked)
                                .on_edit_prompt(|| {}),
                        )),
                ),
                example(
                    "Failed",
                    image_generation(
                        ImageGenerationProps::default()
                            .status(GenerationStatus::Failed)
                            .on_retry(|| {}),
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// Exercise the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "image-generation-demo-finish")?;
    s.frame("finished")?;
    Ok(())
}
