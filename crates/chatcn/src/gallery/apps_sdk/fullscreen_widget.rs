//! Fullscreen widget gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Fullscreen widget",
            "Open the scene and return to the opener.",
            [example("Interactive widget", {
                let open = gui::Signal::new(false);
                gui::div()
                    .height(250.0)
                    .position(Position::Relative)
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Default)
                            .named("fullscreen-demo-open")
                            .child(gui::text("Open shortlist"))
                            .on_click(move |_| open.set(true)),
                    )
                    .child(fullscreen_widget(
                        FullscreenWidgetProps::default()
                            .title("Shortlist".to_owned())
                            .open(open)
                            .strategy(WidgetStrategy::Absolute)
                            .content(Some(std::rc::Rc::new(|| {
                                gui::text("North Garden · Corner café").into_element()
                            })))
                            .composer(Some(std::rc::Rc::new(|| {
                                shadcn::input().placeholder("Ask about the shortlist").into_element()
                            }))),
                    ))
                    .into_element()
            })],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "fullscreen-demo-open")?;
    s.frame("changed")?;
    crate::gallery::click_named(s, "fullscreen-close")?;
    s.frame("returned")?;
    Ok(())
}
