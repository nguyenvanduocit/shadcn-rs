//! Mobile tab bar gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{MobileTab, MobileTabBarProps, mobile_tab_bar};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the mobile tab bar example.
pub fn render() -> Element {
    page_frame(
        "Mobile tab bar",
        "Switch between destinations and see unread counts.",
        [example(
            "Mobile tab bar",
            mobile_tab_bar(MobileTabBarProps::default().tabs(vec![
                MobileTab {
                    id: "chats".into(),
                    label: "Chats".into(),
                    badge: None,
                },
                MobileTab {
                    id: "agents".into(),
                    label: "Agents".into(),
                    badge: Some(3),
                },
            ])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "mobile-tab-bar-tab")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.frame("agents selected")?;
    Ok(())
}
