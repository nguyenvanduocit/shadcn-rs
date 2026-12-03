use gui::prelude::*;
use gui::{ImageSource, ScenarioError, div};
use shadcn::{avatar, use_theme};

use crate::{Render, Shot, demo, page, photo, section};

fn person(image: Option<&ImageSource>, initials: &str) -> shadcn::AvatarRoot {
    avatar(|a| {
        a.image(image);
        a.fallback(initials);
    })
}

pub fn render() -> Render {
    let [shadcn, maxleiter, evilrabbit] = ["shadcn", "maxleiter", "evilrabbit"].map(photo);
    let t = use_theme();
    page(
        "Avatar",
        gui::column(|lay| {
            lay.hug(demo(
                "AvatarDemo.vue",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Row)
                    .flex_wrap(true)
                    .align_items(Align::Center)
                    .gap(48.0)
                    .child(person(shadcn.as_ref(), "CN").filters(Filter::Grayscale(1.0)))
                    .child(avatar(|a| {
                        a.image(evilrabbit.as_ref());
                        a.fallback("ER");
                        a.badge(|badge| {
                            badge.background(move || {
                                if t.colors().dark {
                                    gui::Color::oklch(0.448, 0.119, 151.328)
                                } else {
                                    gui::Color::oklch(0.627, 0.194, 149.214)
                                }
                            })
                        });
                    }))
                    .child(
                        shadcn::avatar_group(|group| {
                            group.avatar(person(shadcn.as_ref(), "CN"));
                            group.avatar(person(maxleiter.as_ref(), "LR"));
                            group.avatar(person(evilrabbit.as_ref(), "ER"));
                            group.count("+3");
                        })
                        .filters(Filter::Grayscale(1.0)),
                    ),
            ));
            lay.hug(section(
                "Fallback, when there is no picture",
                gui::row(|lay| {
                    lay.hug(person(None, "CN"));
                    lay.hug(person(None, "ER").size(48.0).text_size(18.0).line_height(28.0));
                })
                .align_items(Align::Center)
                .gap(16.0),
            ));
        })
        .gap(32.0),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    crate::still(s)
}
