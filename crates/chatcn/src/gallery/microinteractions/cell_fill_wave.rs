//! Gallery for cell fill wave.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{CellFillColumn, CellFillRow, CellFillWaveProps, cell_fill_wave};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::collections::BTreeMap;
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("cell-fill-wave")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Cell fill wave",
            "",
            [example(
                "Cell fill wave",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let active = gui::Signal::new(false);
                        column()
                            .child(button(
                                "cell-fill-wave-demo",
                                || "Fill remaining cells".into(),
                                move || active.update(|value| *value = !*value),
                            ))
                            .child(cell_fill_wave(move || {
                                CellFillWaveProps::default()
                                    .columns(vec![
                                        CellFillColumn::new("hq", "HQ"),
                                        CellFillColumn {
                                            align_end: true,
                                            ..CellFillColumn::new("team", "Team")
                                        },
                                    ])
                                    .rows(vec![
                                        CellFillRow::new(
                                            "north",
                                            "Northwind",
                                            BTreeMap::from([
                                                ("hq".into(), Some("Lisbon".into())),
                                                ("team".into(), active.get().then(|| "48".into())),
                                            ]),
                                        ),
                                        CellFillRow::new(
                                            "hal",
                                            "Halcyon",
                                            BTreeMap::from([
                                                ("hq".into(), active.get().then(|| "Toronto".into())),
                                                ("team".into(), active.get().then(|| "210".into())),
                                            ]),
                                        ),
                                    ])
                            }))
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the interaction at rest and after it has settled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "cell-fill-wave-demo")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;

    Ok(())
}
fn column() -> gui::Div {
    use gui::prelude::*;
    gui::div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
}

fn button(name: &'static str, label: impl Fn() -> String + 'static, action: impl Fn() + 'static) -> gui::Div {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .child(gui::text_bound(label))
        .on_click(move |_| action())
        .into_div()
}
