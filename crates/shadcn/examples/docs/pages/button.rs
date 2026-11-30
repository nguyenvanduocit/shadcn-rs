use gui::prelude::*;
use gui::{Icon, ScenarioError, Signal, div, icon};
use shadcn::{ButtonSize, ButtonVariant, button, spinner};

use crate::{Render, Shot, demo, page, section};

pub fn render() -> Render {
    let clicks = Signal::labeled("clicks", 0_u32);
    Box::new(move || {
        let variants = [
            ("Default", ButtonVariant::Default),
            ("Secondary", ButtonVariant::Secondary),
            ("Destructive", ButtonVariant::Destructive),
            ("Outline", ButtonVariant::Outline),
            ("Ghost", ButtonVariant::Ghost),
            ("Link", ButtonVariant::Link),
        ];
        let sizes = [
            ("Xs", ButtonSize::Xs),
            ("Small", ButtonSize::Sm),
            ("Default", ButtonSize::Default),
            ("Large", ButtonSize::Lg),
        ];
        let c = clicks;
        page(
            "Button",
            gui::column(|lay| {
                lay.hug(section(
                    "Variants",
                    div()
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .gap(8.0)
                        .children(variants.map(|(name, v)| {
                            button(v, ButtonSize::Default)
                                .child(name)
                                .on_click(move |_| c.update(|n| *n = n.saturating_add(1)))
                        })),
                ));
                lay.hug(section(
                    "Sizes",
                    gui::row(|lay| {
                        for child in sizes.map(|(name, s)| button(ButtonVariant::Outline, s).child(name)) {
                            lay.hug(child);
                        }
                    })
                    .align_items(Align::Center)
                    .gap(8.0),
                ));
                lay.hug(section(
                    "With icons",
                    gui::row(|lay| {
                        lay.hug(
                            button(ButtonVariant::Default, ButtonSize::Default)
                                .child(icon(Icon::Mail))
                                .child("Login with Email"),
                        );
                        lay.hug(button(ButtonVariant::Outline, ButtonSize::Icon).child(icon(Icon::ChevronRight)));
                        lay.hug(button(ButtonVariant::Secondary, ButtonSize::IconSm).child(icon(Icon::Plus)));
                        lay.hug(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .disabled(true)
                                .child(spinner())
                                .child("Please wait"),
                        );
                    })
                    .align_items(Align::Center)
                    .gap(8.0),
                ));
                lay.hug(
                    gui::text_bound(move || format!("Clicked {} times", clicks.get()))
                        .text_size(14.0)
                        .line_height(20.0),
                );
                lay.hug(section("shadcn-vue demos", demos()));
            })
            .gap(32.0),
        )
    })
}

/// shadcn-vue's button demos, one for one, for the verdict.
fn demos() -> gui::Div {
    gui::column(|lay| {
        lay.hug(demo(
            "ButtonDemo.vue",
            div()
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .gap(8.0)
                .child(button(ButtonVariant::Outline, ButtonSize::Default).child("Button"))
                .child(button(ButtonVariant::Outline, ButtonSize::Icon).child(icon(Icon::ArrowUp))),
        ));
        for child in [
            ("ButtonDefault.vue", "Default", ButtonVariant::Default),
            ("ButtonSecondary.vue", "Secondary", ButtonVariant::Secondary),
            ("ButtonDestructive.vue", "Destructive", ButtonVariant::Destructive),
            ("ButtonOutline.vue", "Outline", ButtonVariant::Outline),
            ("ButtonGhost.vue", "Ghost", ButtonVariant::Ghost),
            ("ButtonLink.vue", "Link", ButtonVariant::Link),
        ]
        .map(|(file, label, v)| demo(file, button(v, ButtonSize::Default).child(label)))
        {
            lay.hug(child);
        }
        lay.hug(demo(
            "ButtonWithIcon.vue",
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .child(icon(Icon::GitBranch))
                .child("New Branch"),
        ));
        lay.hug(demo(
            "ButtonIcon.vue",
            button(ButtonVariant::Outline, ButtonSize::Icon).child(icon(Icon::CircleFadingArrowUp)),
        ));
        lay.hug(demo(
            "ButtonLoading.vue",
            button(ButtonVariant::Outline, ButtonSize::Sm)
                .disabled(true)
                .child(spinner())
                .child("Submit"),
        ));
        lay.hug(demo(
            "ButtonRounded.vue",
            gui::column(|lay| {
                lay.hug(
                    button(ButtonVariant::Outline, ButtonSize::Icon)
                        .radius(9999.0)
                        .child(icon(Icon::ArrowUp)),
                );
            })
            .gap(32.0),
        ));
        lay.hug(demo(
            "ButtonSize.vue",
            // `flex-col sm:flex-row`: a row at the gallery's width.
            gui::row(|lay| {
                for child in [
                    ("Small", ButtonSize::Sm, ButtonSize::IconSm),
                    ("Default", ButtonSize::Default, ButtonSize::Icon),
                    ("Large", ButtonSize::Lg, ButtonSize::IconLg),
                ]
                .map(|(label, size, icon_size)| {
                    gui::row(|lay| {
                        lay.hug(button(ButtonVariant::Outline, size).child(label));
                        lay.hug(button(ButtonVariant::Outline, icon_size).child(icon(Icon::ArrowUpRight)));
                    })
                    .align_items(Align::Start)
                    .gap(8.0)
                }) {
                    lay.hug(child);
                }
            })
            .align_items(Align::Start)
            .gap(32.0),
        ));
    })
    .gap(16.0)
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("Outline")?;
    s.hover(x, y);
    s.frame("hover outline")?;
    s.click_text("Secondary")?;
    s.frame("clicked")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.frame("tab focus")?;
    Ok(())
}
