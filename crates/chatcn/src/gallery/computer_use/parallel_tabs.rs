//! Four stores checked at once, and the tabs' states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::{labelled, shop_page};
use crate::computer_use::{ParallelTab, ParallelTabsProps, Screen, TabStatus, parallel_tabs};
use crate::gallery::{click_named, example, page_frame};

fn stores(screen: &Screen) -> Vec<ParallelTab> {
    vec![
        ParallelTab {
            result: Some("$118.00, in stock in 10.5".to_owned()),
            screen: Some(screen.clone()),
            ..ParallelTab::new(
                "north",
                "Northtrail",
                "https://northtrail.example/p/ridge",
                TabStatus::Done,
            )
        },
        ParallelTab {
            progress: Some(0.55),
            activity: Some("Checking size 10.5 stock".to_owned()),
            screen: Some(screen.clone()),
            ..ParallelTab::new(
                "switch",
                "Switchyard",
                "https://switchyard.example/",
                TabStatus::Running,
            )
        },
        ParallelTab {
            progress: Some(0.5),
            activity: Some("Member price needs you to sign in".to_owned()),
            screen: Some(screen.clone()),
            ..ParallelTab::new("ridge", "Ridgepost", "https://ridgepost.example/", TabStatus::Waiting)
        },
        ParallelTab {
            progress: Some(0.4),
            error: Some("Not carried in 10.5. Retry to check the wide fit.".to_owned()),
            screen: Some(screen.clone()),
            ..ParallelTab::new("pace", "Pace & Co", "https://paceandco.example/", TabStatus::Failed)
        },
    ]
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        let screen = Screen::new(|| shop_page().into_element());
        let tabs = Signal::new(stores(&screen));
        let mut six = stores(&screen);
        six.push(ParallelTab::new(
            "queued",
            "Trailhead",
            "https://trailhead.example/",
            TabStatus::Queued,
        ));
        six.push(ParallelTab {
            activity: Some("Paused by you".to_owned()),
            ..ParallelTab::new("paused", "Summit Supply", "https://summit.example/", TabStatus::Paused)
        });
        let six_open = six.clone();
        page_frame(
            "Parallel tabs",
            "Every tab an agent works in at once, each with its own status and progress.",
            [
                example(
                    "Comparing prices",
                    div().max_width(Length::Px(900.0)).child(parallel_tabs(move || {
                        ParallelTabsProps::default()
                            .title("Comparing prices".to_owned())
                            .tabs(tabs.get())
                            .on_take_over(move |id| {
                                tabs.update(|t| {
                                    if let Some(t) = t.iter_mut().find(|t| t.id == id) {
                                        t.status = TabStatus::Running;
                                        t.activity = Some("You are signing in".to_owned());
                                    }
                                });
                            })
                            .on_retry(move |id| {
                                tabs.update(|t| {
                                    if let Some(t) = t.iter_mut().find(|t| t.id == id) {
                                        t.status = TabStatus::Running;
                                        t.activity = Some("Checking the wide fit".to_owned());
                                    }
                                });
                            })
                    })),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(24.0)
                        .max_width(Length::Px(900.0))
                        .child(labelled(
                            "Six tabs, queued and paused",
                            parallel_tabs(ParallelTabsProps::default().title("Six stores".to_owned()).tabs(six)),
                        ))
                        .child(labelled(
                            "One expanded",
                            parallel_tabs(
                                ParallelTabsProps::default()
                                    .title("Six stores".to_owned())
                                    .tabs(six_open),
                            )
                            .default_focused(Some("ridge".to_owned())),
                        ))
                        .child(labelled(
                            "Opening",
                            parallel_tabs(
                                ParallelTabsProps::default()
                                    .title("Opening tabs".to_owned())
                                    .loading(true),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Open a tile and go back.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "parallel-tabs-open")?;
    s.frame("open")?;
    click_named(s, "parallel-tabs-back")?;
    s.frame("grid")?;
    Ok(())
}
