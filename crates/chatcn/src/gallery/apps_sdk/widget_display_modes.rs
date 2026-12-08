//! Widget display modes gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Widget display modes",
            "Move one draft between layouts.",
            [
                example(
                    "Interactive widget",
                    gui::div()
                        .height(290.0)
                        .child(widget_display_modes(
                            WidgetDisplayModesProps::default()
                                .title("Studio note".to_owned())
                                .modes(vec![
                                    WidgetDisplayMode::Inline,
                                    WidgetDisplayMode::Carousel,
                                    WidgetDisplayMode::Fullscreen,
                                    WidgetDisplayMode::Pip,
                                ])
                                .strategy(WidgetStrategy::Absolute)
                                .coerce_pip(false)
                                .content(Some(std::rc::Rc::new(|| {
                                    shadcn::input().placeholder("Edit this note").into_element()
                                }))),
                        ))
                        .into_element(),
                ),
                example(
                    "Alternate state",
                    widget_display_modes(
                        WidgetDisplayModesProps::default()
                            .modes(vec![WidgetDisplayMode::Inline])
                            .content(Some(std::rc::Rc::new(|| {
                                gui::text("Only inline mode is available.").into_element()
                            }))),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "widget-mode-pip")?;
    s.frame("floating")?;
    crate::gallery::click_named(s, "widget-return")?;
    s.frame("returned")?;

    Ok(())
}
