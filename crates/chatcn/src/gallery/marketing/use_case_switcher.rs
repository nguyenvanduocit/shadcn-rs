//! Use case switcher gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{UseCaseItem, UseCaseSwitcherProps, use_case_switcher};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Use case switcher",
        "Switch between support and research demos.",
        [
            example(
                "Demo",
                use_case_switcher(
                    UseCaseSwitcherProps::default()
                        .title("One workspace for many kinds of work.".to_owned())
                        .height(180.0)
                        .interval(450)
                        .items(
                            [
                                ("support", "Support", "Find a receipt."),
                                ("research", "Research", "Read the sources."),
                            ]
                            .into_iter()
                            .map(|(id, label, description)| UseCaseItem {
                                id: id.to_owned(),
                                label: label.to_owned(),
                                description: description.to_owned(),
                                icon: None,
                                demo: std::rc::Rc::new(move || gui::text(description).into_element()),
                            })
                            .collect(),
                        ),
                ),
            ),
            example(
                "Narrow manual tabs",
                gui::div().width(380.0).child(use_case_switcher(
                    UseCaseSwitcherProps::default()
                        .autoplay(false)
                        .height(120.0)
                        .value(gui::Bind::value("research".to_owned()))
                        .items(vec![UseCaseItem {
                            id: "research".to_owned(),
                            label: "Research".to_owned(),
                            description: "Follow the references.".to_owned(),
                            demo: std::rc::Rc::new(|| gui::text("Source list").into_element()),
                            icon: None,
                        }]),
                )),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(500));
    s.frame("next-case")?;
    Ok(())
}
