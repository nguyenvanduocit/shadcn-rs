//! Terminal window gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::NamedKey;
use gui::div;
use gui::prelude::*;
use gui::text;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [example(
                "Build sessions",
                terminal_window(
                    TerminalWindowProps::default().dark(true).tabs(vec![
                        TerminalWindowTab {
                            id: "build".into(),
                            title: "Build".into(),
                            running: true,
                            failed: false,
                        },
                        TerminalWindowTab {
                            id: "test".into(),
                            title: "Tests".into(),
                            running: false,
                            failed: true,
                        },
                    ]),
                    div()
                        .display(Display::Flex)
                        .gap(3.0)
                        .child(text("$ cargo check"))
                        .child(terminal_cursor(TerminalCursorShape::Bar, true)),
                ),
            )]
        };
        page_frame("Terminal window", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.press(NamedKey::Tab, gui::Modifiers::default());
    s.press(NamedKey::ArrowRight, gui::Modifiers::default());
    s.frame("second-session")?;
    Ok(())
}
