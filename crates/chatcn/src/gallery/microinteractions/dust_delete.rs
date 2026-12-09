//! Gallery for dust delete.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{DustDeleteItem, DustDeleteProps, dust_delete};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("dust-delete")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Dust delete",
            "",
            [example(
                "Dust delete",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let items = gui::Signal::new(vec![
                            DustDeleteItem {
                                size: Some(4_200_000),
                                ..DustDeleteItem::new("a", "brand-guidelines.pdf")
                            },
                            DustDeleteItem {
                                size: Some(810_000),
                                ..DustDeleteItem::new("b", "forecast.xlsx")
                            },
                            DustDeleteItem {
                                size: Some(6_100_000),
                                ..DustDeleteItem::new("c", "hero-render.png")
                            },
                        ]);
                        dust_delete(move || {
                            DustDeleteProps::default()
                                .items(items.get())
                                .on_delete(move |id| items.update(|v| v.retain(|item| item.id != id)))
                        })
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "dust-delete-delete")?;
    s.wait(Duration::from_millis(470));
    s.frame("sweeping")?;
    crate::gallery::click_named(s, "dust-delete-undo")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
