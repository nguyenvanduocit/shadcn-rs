//! Recipe card gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Recipe card",
            "Change the servings to rescale ingredients and method together.",
            [
                example(
                    "Interactive widget",
                    recipe_card(
                        RecipeCardProps::default()
                            .title("Lemon chickpeas".to_owned())
                            .ingredients(vec![
                                RecipeIngredient {
                                    id: "beans".to_owned(),
                                    name: "Chickpeas".to_owned(),
                                    amount: Some(400.0),
                                    unit: "g".to_owned(),
                                    ..Default::default()
                                },
                                RecipeIngredient {
                                    id: "lemon".to_owned(),
                                    name: "Lemon".to_owned(),
                                    amount: Some(1.0),
                                    whole: true,
                                    ..Default::default()
                                },
                            ])
                            .steps(vec![RecipeStep {
                                id: "pan".to_owned(),
                                text: "Warm {beans} of chickpeas for one minute.".to_owned(),
                                timer: Some(60),
                                timer_label: "Pan".to_owned(),
                            }]),
                    ),
                ),
                example("Alternate state", recipe_card(RecipeCardProps::default().loading(true))),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "recipe-more")?;
    s.frame("changed")?;

    Ok(())
}
