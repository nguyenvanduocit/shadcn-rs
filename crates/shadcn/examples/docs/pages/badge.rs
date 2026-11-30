use gui::prelude::*;
use gui::{Color, Icon, div, icon};
use shadcn::{BadgeVariant, badge, use_theme};

use crate::{Render, demo, page};

pub fn render() -> Render {
    Box::new(|| {
        let t = use_theme();
        let blue = shadcn::Theme::default()
            .accent(shadcn::theme::Accent::Blue)
            .colors
            .light
            .painted();
        page(
            "Badge",
            gui::column(|lay| {
                lay.hug(demo(
                    "BadgeDemo.vue",
                    gui::column(|lay| {
                        lay.hug(
                            div()
                                .display(Display::Flex)
                                .width(pct(100.0))
                                .flex_wrap(true)
                                .gap(8.0)
                                .child(badge(BadgeVariant::Default).child("Badge"))
                                .child(badge(BadgeVariant::Secondary).child("Secondary"))
                                .child(badge(BadgeVariant::Destructive).child("Destructive"))
                                .child(badge(BadgeVariant::Outline).child("Outline")),
                        );
                        lay.hug(
                            div()
                                .display(Display::Flex)
                                .width(pct(100.0))
                                .flex_wrap(true)
                                .gap(8.0)
                                // bg-blue-500 text-white dark:bg-blue-600.
                                .child(
                                    badge(BadgeVariant::Secondary)
                                        .background(move || {
                                            if t.scheme() == shadcn::Scheme::Dark {
                                                blue.get(shadcn::theme::ColorRole::Chart3)
                                            } else {
                                                blue.get(shadcn::theme::ColorRole::Chart2)
                                            }
                                        })
                                        .text_color(Color::WHITE)
                                        .child(icon(Icon::BadgeCheck).size(12.0))
                                        .child("Verified"),
                                )
                                .children(
                                    [
                                        ("8", BadgeVariant::Default),
                                        ("99", BadgeVariant::Destructive),
                                        ("20+", BadgeVariant::Outline),
                                    ]
                                    .map(|(n, v)| {
                                        badge(v)
                                            .height(20.0)
                                            .min_width(20.0)
                                            .radius(9999.0)
                                            .padding_x(4.0)
                                            .font_family(FontFamily::GEIST_MONO)
                                            .child(n)
                                    }),
                                ),
                        );
                    })
                    .align_items(Align::Center)
                    .gap(8.0),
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
    })
}

pub fn script(s: &mut crate::Shot) -> Result<(), gui::ScenarioError> {
    crate::still(s)
}
