//! The store page as the model sees it, and the marks' states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, NamedKey, Scenario, ScenarioError, Signal, div};

use super::{labelled, shop_page};
use crate::computer_use::{Mark, MarksList, MarksStatus, Screen, SetOfMarksProps, set_of_marks};
use crate::gallery::{example, page_frame};

/// The marks over the mock store page.
pub(crate) fn shop_marks() -> Vec<Mark> {
    vec![
        Mark::new("home", "link", "Northtrail home", [0.01, 0.02, 0.17, 0.09]),
        Mark::new("trail", "link", "Trail", [0.17, 0.02, 0.07, 0.09]),
        Mark::new("road", "link", "Road", [0.24, 0.02, 0.07, 0.09]),
        Mark::new("search", "textbox", "Search shoes", [0.33, 0.03, 0.5, 0.07]),
        Mark::new("cart", "button", "Cart, 0 items", [0.86, 0.03, 0.12, 0.07]),
        Mark::new("s9", "radio", "US 9", [0.52, 0.29, 0.07, 0.07]),
        Mark::new("s10", "radio", "US 10", [0.6, 0.29, 0.08, 0.07]),
        Mark::new("s105", "radio", "US 10.5", [0.69, 0.29, 0.09, 0.07]),
        Mark::new("s11", "radio", "US 11", [0.79, 0.29, 0.08, 0.07]),
        Mark::new("add", "button", "Add to cart", [0.52, 0.39, 0.36, 0.07]),
        Mark::new("save", "button", "Save for later", [0.52, 0.48, 0.22, 0.07]),
    ]
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        let chosen = Signal::new(Some("s105".to_owned()));
        let screen = Screen::new(|| shop_page().into_element());
        let states_screen = screen.clone();
        page_frame(
            "Set of marks",
            "Numbered boxes over every element the agent found, the way the model reads the page.",
            [
                example(
                    "The store page as the model sees it",
                    set_of_marks(move || {
                        SetOfMarksProps::default()
                            .marks(shop_marks())
                            .screen(Some(screen.clone()))
                            .chosen(chosen.get())
                            .task(Some("pick size 10.5 for the Ridge Runner 2.".to_owned()))
                            .on_choose(move |id| chosen.set(Some(id)))
                    }),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Grid)
                        .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                        .gap(16.0)
                        .child(labelled(
                            "Marks off",
                            set_of_marks(
                                SetOfMarksProps::default()
                                    .marks(shop_marks())
                                    .screen(Some(states_screen.clone()))
                                    .list(MarksList::None),
                            )
                            .default_visible(false),
                        ))
                        .child(labelled(
                            "No list, a chosen mark",
                            set_of_marks(
                                SetOfMarksProps::default()
                                    .marks(shop_marks())
                                    .screen(Some(states_screen.clone()))
                                    .chosen(Some("add".to_owned()))
                                    .list(MarksList::None),
                            ),
                        ))
                        .child(labelled(
                            "Labeling",
                            set_of_marks(
                                SetOfMarksProps::default()
                                    .screen(Some(states_screen.clone()))
                                    .status(MarksStatus::Loading)
                                    .list(MarksList::None),
                            ),
                        ))
                        .child(labelled(
                            "Unreadable page",
                            set_of_marks(
                                SetOfMarksProps::default()
                                    .screen(Some(states_screen))
                                    .status(MarksStatus::Error)
                                    .list(MarksList::None),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Arrow through the list.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.press(NamedKey::Tab, gui::Modifiers::default());
    s.press(NamedKey::Tab, gui::Modifiers::default());
    s.press(NamedKey::ArrowDown, gui::Modifiers::default());
    s.press(NamedKey::ArrowDown, gui::Modifiers::default());
    s.frame("spotlight")?;
    Ok(())
}
