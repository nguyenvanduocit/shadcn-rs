//! App mode switcher gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{AppMode, AppModeSwitcherProps, app_mode_switcher};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the app mode switcher example.
pub fn render() -> Element {
    page_frame(
        "App mode switcher",
        "Select the workspace mode.",
        [example(
            "App mode switcher",
            app_mode_switcher(
                AppModeSwitcherProps::default()
                    .modes(vec![
                        AppMode {
                            id: "chat".into(),
                            label: "Chat".into(),
                            ..Default::default()
                        },
                        AppMode {
                            id: "build".into(),
                            label: "Build".into(),
                            ..Default::default()
                        },
                    ])
                    .default_value("chat".into()),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "app-mode-switcher-mode")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.frame("build selected")?;
    Ok(())
}
