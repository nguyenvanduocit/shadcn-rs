//! Widget host simulator gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Widget host simulator",
            "Inspect the widget's data and tool calls.",
            [example(
                "Interactive widget",
                widget_host_simulator(
                    WidgetHostSimulatorProps::default()
                        .title("Room booking".to_owned())
                        .viewport_height(280.0)
                        .default_tool_input(serde_json::json!({"room":"B"}))
                        .content(Some(std::rc::Rc::new(|| {
                            let host = use_widget_host();
                            let read = host.clone();
                            gui::div()
                                .child(gui::text_bound(move || {
                                    read.as_ref()
                                        .map_or_else(String::new, |host| format!("Room booking · {}", host.locale()))
                                }))
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Default)
                                        .named("widget-host-demo-call")
                                        .child(gui::text("Check room"))
                                        .on_click(move |_| {
                                            if let Some(host) = &host {
                                                let _result = host.call_tool("room.status", host.tool_input());
                                            }
                                        }),
                                )
                                .into_element()
                        }))),
                ),
            )],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "widget-host-demo-call")?;
    s.frame("changed")?;
    crate::gallery::click_named(s, "widget-host-event")?;
    s.frame("returned")?;
    Ok(())
}
