//! Nine steps of a shopping run as frames, and the filmstrip's states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, NamedKey, Scenario, ScenarioError, div};

use super::{labelled, shop_page};
use crate::computer_use::{
    ActionFilmstripProps, ActionKind, FilmstripLayout, FilmstripStep, Screen, StepStatus, action_filmstrip,
};
use crate::gallery::{click_named, example, page_frame};

/// The run's steps over one mock screen.
pub(crate) fn shop_run() -> Vec<FilmstripStep> {
    let screen = Screen::new(|| shop_page().into_element());
    let rows = [
        (
            ActionKind::Navigate,
            "Go to northtrail.example",
            "Start at the store from the task.",
            "/",
            (0.5, 0.5),
        ),
        (
            ActionKind::Click,
            "Click Search",
            "The search box finds the model fastest.",
            "/",
            (0.58, 0.08),
        ),
        (
            ActionKind::Type,
            "Type ridge runner",
            "The model name from the task.",
            "/",
            (0.58, 0.08),
        ),
        (
            ActionKind::Key,
            "Press Enter",
            "Run the search.",
            "/search?q=ridge+runner",
            (0.58, 0.08),
        ),
        (
            ActionKind::Click,
            "Click Ridge Runner 2",
            "The first result matches the name.",
            "/search?q=ridge+runner",
            (0.3, 0.5),
        ),
        (
            ActionKind::Select,
            "Select size 10.5",
            "The size the task asks for.",
            "/p/ridge-runner-2",
            (0.73, 0.32),
        ),
        (
            ActionKind::Click,
            "Click Add to cart",
            "Size and color match. Adding one pair.",
            "/p/ridge-runner-2",
            (0.7, 0.42),
        ),
        (
            ActionKind::Click,
            "Click Cart",
            "Check the cart before paying.",
            "/p/ridge-runner-2",
            (0.92, 0.06),
        ),
        (
            ActionKind::Click,
            "Click Pay $124.60",
            "Total is under the limit.",
            "/checkout",
            (0.7, 0.42),
        ),
    ];
    rows.into_iter()
        .zip(0_u64..)
        .map(|((kind, action, reason, path, point), i)| FilmstripStep {
            screen: Some(screen.clone()),
            reason: Some(reason.to_owned()),
            url: Some(format!("https://northtrail.example{path}")),
            at_ms: Some(i.saturating_mul(2_600)),
            point: Some(point),
            ..FilmstripStep::new(format!("run-{i}"), kind, action)
        })
        .collect()
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        let mut live = shop_run();
        live.truncate(5);
        if let Some(last) = live.last_mut() {
            last.status = StepStatus::Running;
        }
        live.push(FilmstripStep {
            status: StepStatus::Pending,
            ..FilmstripStep::new("next", ActionKind::Wait, "Next")
        });
        let mut failed = shop_run();
        failed.truncate(6);
        if let Some(last) = failed.last_mut() {
            last.status = StepStatus::Failed;
            last.action = "Select size 10.5".to_owned();
            last.error = Some("Size 10.5 is sold out in this color.".to_owned());
        }
        page_frame(
            "Action filmstrip",
            "A frame per step with the action and the reason. Scrub, jump and step through.",
            [
                example(
                    "A shopping run",
                    div()
                        .max_width(Length::Px(760.0))
                        .child(action_filmstrip(ActionFilmstripProps::default().steps(shop_run())).default_index(6)),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .max_width(Length::Px(760.0))
                        .child(labelled(
                            "Live, inline",
                            action_filmstrip(
                                ActionFilmstripProps::default()
                                    .steps(live)
                                    .live(true)
                                    .layout(FilmstripLayout::Strip),
                            )
                            .default_index(4),
                        ))
                        .child(labelled(
                            "A failed step",
                            action_filmstrip(
                                ActionFilmstripProps::default()
                                    .steps(failed)
                                    .layout(FilmstripLayout::Strip),
                            ),
                        ))
                        .child(labelled(
                            "No steps yet",
                            action_filmstrip(ActionFilmstripProps::default()),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Step back by key and by the chevron.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "action-filmstrip-prev")?;
    s.frame("previous")?;
    s.press(NamedKey::End, gui::Modifiers::default());
    s.frame("end")?;
    Ok(())
}
