use gui::div;
use gui::prelude::*;
use shadcn::{BadgeVariant, badge};

use crate::{Render, demo, page};

pub fn render() -> Render {
    page(
        "Badge",
        gui::column(|lay| {
            lay.hug(demo(
                "BadgeDemo.vue",
                div()
                    .display(Display::Flex)
                    .width(pct(100.0))
                    .flex_wrap(true)
                    .justify_content(Justify::Center)
                    .gap(8.0)
                    .child(badge(BadgeVariant::Default).child("Badge"))
                    .child(badge(BadgeVariant::Secondary).child("Secondary"))
                    .child(badge(BadgeVariant::Destructive).child("Destructive"))
                    .child(badge(BadgeVariant::Outline).child("Outline")),
            ));
            for child in [
                ("BadgeSecondary.vue", "Secondary", BadgeVariant::Secondary),
                ("BadgeDestructive.vue", "Destructive", BadgeVariant::Destructive),
                ("BadgeOutline.vue", "Outline", BadgeVariant::Outline),
            ]
            .map(|(file, label, v)| demo(file, badge(v).child(label)))
            {
                lay.hug(child);
            }
        })
        .gap(32.0),
    )
}

pub fn script(s: &mut crate::Shot) -> Result<(), gui::ScenarioError> {
    crate::still(s)
}
