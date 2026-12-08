//! Hero dithered gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{HeroDitheredProps, HeroDitheredStat, hero_dithered};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Hero dithered",
        "Focus or hover the plate to reveal the original.",
        [
            example(
                "Demo",
                hero_dithered(
                    HeroDitheredProps::default()
                        .title("Watch the evening light.".to_owned())
                        .src(crate::gallery::content::picture(240, 240, [228, 131, 92], [54, 45, 98]))
                        .dithered(crate::gallery::content::picture(64, 64, [180, 180, 180], [30, 30, 30]))
                        .alt("Evening light across a hill".to_owned())
                        .stats(vec![HeroDitheredStat {
                            value: "24 fps".to_owned(),
                            label: "Preview".to_owned(),
                        }]),
                ),
            ),
            example(
                "Ordered dither",
                hero_dithered(
                    HeroDitheredProps::default()
                        .title("Light across a window.".to_owned())
                        .algorithm(crate::marketing::HeroDitherAlgorithm::Bayer8)
                        .image_start(true)
                        .pixels(gui::Pixels::from_straight(8, 8, &[165; 256]).map(std::rc::Rc::new))
                        .alt("A study in gray".to_owned())
                        .pixel_size(Some(1)),
                ),
            ),
            example(
                "Missing image",
                hero_dithered(HeroDitheredProps::default().title("A quiet evening.".to_owned())),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.frame("plate")?;
    Ok(())
}
