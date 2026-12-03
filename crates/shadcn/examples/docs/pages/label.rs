use gui::div;
use gui::prelude::*;
use shadcn::{checkbox, label};

use crate::{Render, Shot, demo, page};

pub fn render() -> Render {
    let pair = shadcn::ControlLabel::new();
    page(
        "Label",
        demo(
            "LabelDemo.vue",
            div()
                .display(Display::Flex)
                .gap(8.0)
                .child(checkbox().class(move |node| pair.control(node)))
                .child(pair.label(label("Accept terms and conditions"))),
        ),
    )
}

pub fn script(s: &mut Shot) -> Result<(), gui::ScenarioError> {
    crate::still(s)
}
