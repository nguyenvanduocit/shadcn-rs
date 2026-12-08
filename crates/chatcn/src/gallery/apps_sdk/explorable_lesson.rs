//! Explorable lesson gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Explorable lesson",
            "Change the values and read the explanation.",
            [
                example(
                    "Interactive widget",
                    explorable_lesson(
                        ExplorableLessonProps::default()
                            .title("A thin lens".to_owned())
                            .params(vec![LessonParam {
                                id: "distance".to_owned(),
                                label: "Object distance".to_owned(),
                                min: 10.0,
                                max: 80.0,
                                step: 1.0,
                                format: None,
                            }])
                            .steps(vec![
                                LessonStep {
                                    id: "near".to_owned(),
                                    title: "Near".to_owned(),
                                    text: gui::Derive::new(|frame: LessonFrame| {
                                        format!(
                                            "The object is {:.0} cm away.",
                                            frame.values.get("distance").copied().unwrap_or(0.0)
                                        )
                                    }),
                                    values: [("distance".to_owned(), 24.0)].into(),
                                    focus: vec![],
                                },
                                LessonStep {
                                    id: "far".to_owned(),
                                    title: "Far".to_owned(),
                                    text: gui::Derive::new(|frame: LessonFrame| {
                                        format!(
                                            "At {:.0} cm, the image lies closer to the lens.",
                                            frame.values.get("distance").copied().unwrap_or(0.0)
                                        )
                                    }),
                                    values: [("distance".to_owned(), 60.0)].into(),
                                    focus: vec![],
                                },
                            ])
                            .drawing(Some(std::rc::Rc::new(|frame| {
                                gui::text_bound(move || {
                                    format!(
                                        "Lens · {:?} cm",
                                        frame.with(|frame| frame.values.get("distance").copied().unwrap_or(0.0))
                                    )
                                })
                                .into_element()
                            }))),
                    ),
                ),
                example(
                    "Alternate state",
                    explorable_lesson(ExplorableLessonProps::default().status(AppWidgetStatus::Loading)),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "lesson-next")?;
    s.frame("changed")?;

    Ok(())
}
