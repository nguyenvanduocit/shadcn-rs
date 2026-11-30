use gui::prelude::*;
use gui::{Icon, ImageSource, ScenarioError, SideAlign, div, icon, image, span, text};
use shadcn::{
    Button, ButtonSize, ButtonVariant, ItemMediaVariant, ItemSize, ItemVariant, MenuItem, avatar, button,
    dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_trigger, use_theme,
};

use crate::{Render, Shot, demo, page, photo};

/// `ItemGroupDemo` and `ItemDropdownDemo`'s people: login, email.
const PEOPLE: [(&str, &str); 3] = [
    ("shadcn", "shadcn@vercel.com"),
    ("maxleiter", "maxleiter@vercel.com"),
    ("evilrabbit", "evilrabbit@vercel.com"),
];

/// `ItemHeaderDemo`'s models: name, description, Unsplash photo.
const MODELS: [(&str, &str, &str); 3] = [
    (
        "v0-1.5-sm",
        "Everyday tasks and UI generation.",
        "photo-1650804068570-7fb2e3dbf888",
    ),
    (
        "v0-1.5-lg",
        "Advanced thinking or reasoning.",
        "photo-1610280777472-54133d004c8c",
    ),
    (
        "v0-2.0-mini",
        "Open Source model for everyone.",
        "photo-1602146057681-08560aee8cde",
    ),
];

/// `ItemImageDemo`'s songs: title, artist, album, duration.
const MUSIC: [(&str, &str, &str, &str); 3] = [
    ("Midnight City Lights", "Neon Dreams", "Electric Nights", "3:45"),
    ("Coffee Shop Conversations", "The Morning Brew", "Urban Stories", "4:05"),
    ("Digital Rain", "Cyber Symphony", "Binary Beats", "3:30"),
];

fn open(label: &str) -> Button {
    button(ButtonVariant::Outline, ButtonSize::Sm).child(label.to_owned())
}

/// An avatar with its picture, or its initials until there is one.
fn person(image: Option<&ImageSource>, initials: &str) -> shadcn::AvatarRoot {
    avatar(|a| {
        a.image(image);
        a.fallback(initials);
    })
}

/// The first letter of a login, as the demos' fallback (`username.charAt(0)`).
fn initial(login: &str) -> String {
    login.chars().take(1).collect()
}

/// `ItemDemo` and `ItemSizeDemo`: a basic item and a small link item.
fn sizes() -> gui::Div {
    div()
        .display(Display::Flex)
        .width(pct(100.0))
        .max_width(448.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(24.0)
        .child(shadcn::item(ItemVariant::Outline, ItemSize::Default, |item| {
            item.content(|content| {
                content
                    .title("Basic Item")
                    .description("A simple item with title and description.")
            })
            .actions(|actions| actions.child(open("Action")))
        }))
        .child(shadcn::item_link(ItemVariant::Outline, ItemSize::Sm, |item| {
            item.media(ItemMediaVariant::Default, |media| {
                media.child(icon(Icon::BadgeCheck).size(20.0))
            })
            .content(|content| content.title("Your profile has been verified."))
            .actions(|actions| actions.child(icon(Icon::ChevronRight)))
        }))
}

pub fn render() -> Render {
    let photos: Vec<(&str, Option<ImageSource>)> = ["shadcn", "maxleiter", "evilrabbit"]
        .into_iter()
        .map(|login| (login, photo(login)))
        .collect();
    let models = MODELS.map(|(_, _, id)| photo(id));
    let covers = MUSIC.map(|(title, ..)| photo(title));
    Box::new(move || {
        let t = use_theme();
        let image_of = |login: &str| photos.iter().find(|(l, _)| *l == login).and_then(|(_, p)| p.as_ref());

        let icon_demo = div()
            .display(Display::Flex)
            .width(pct(100.0))
            .max_width(512.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(shadcn::item(ItemVariant::Outline, ItemSize::Default, |item| {
                item.media_described(ItemMediaVariant::Icon, |media| media.child(icon(Icon::ShieldAlert)))
                    .content(|content| {
                        content
                            .title("Security Alert")
                            .description("New login detected from unknown device.")
                    })
                    .actions(|actions| actions.child(open("Review")))
            }));
        let variants = gui::column(|lay| {
            for child in [
                (
                    ItemVariant::Default,
                    "Default Variant",
                    "Standard styling with subtle background and borders.",
                ),
                (
                    ItemVariant::Outline,
                    "Outline Variant",
                    "Outlined style with clear borders and transparent background.",
                ),
                (
                    ItemVariant::Muted,
                    "Muted Variant",
                    "Subdued appearance with muted colors for secondary content.",
                ),
            ]
            .map(|(v, title, description)| {
                shadcn::item(v, ItemSize::Default, |item| {
                    item.content(|content| content.title(title).description(description))
                        .actions(|actions| actions.child(open("Open")))
                })
            }) {
                lay.hug(child);
            }
        })
        .gap(24.0);

        let rabbit = image_of("evilrabbit");
        let avatar_demo = div()
            .display(Display::Flex)
            .width(pct(100.0))
            .max_width(512.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(shadcn::item(ItemVariant::Outline, ItemSize::Default, |item| {
                item.media_described(ItemMediaVariant::Default, |media| {
                    media.child(person(rabbit, "ER").size(40.0))
                })
                .content(|content| content.title("Evil Rabbit").description("Last seen 5 months ago"))
                .actions(|actions| {
                    actions.child(
                        button(ButtonVariant::Outline, ButtonSize::IconSm)
                            .radius(9999.0)
                            .child(icon(Icon::Plus)),
                    )
                })
            }))
            .child(shadcn::item(ItemVariant::Outline, ItemSize::Default, |item| {
                item.media_described(ItemMediaVariant::Default, |media| {
                    media.child(
                        // `-space-x-2`, and each avatar's `ring-2 ring-background grayscale`.
                        gui::row(|lay| {
                            for child in [("shadcn", "CN"), ("maxleiter", "LR"), ("evilrabbit", "ER")]
                                .into_iter()
                                .enumerate()
                                .map(|(i, (login, initials))| {
                                    person(image_of(login), initials)
                                        .ring(move || Ring::new(2.0, t.color(shadcn::theme::ColorRole::Background)))
                                        .filters(Filter::Grayscale(1.0))
                                        .when(i > 0, |d| d.margin_left(-8.0))
                                })
                            {
                                lay.hug(child);
                            }
                        }),
                    )
                })
                .content(|content| {
                    content
                        .title("No Team Members")
                        .description("Invite your team to collaborate on this project.")
                })
                .actions(|actions| actions.child(open("Invite")))
            }));

        let last = PEOPLE.len().saturating_sub(1);
        let group = div()
            .display(Display::Flex)
            .width(pct(100.0))
            .max_width(448.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(shadcn::item_group(|group| {
                PEOPLE.iter().enumerate().fold(group, |group, (i, (login, email))| {
                    let row = shadcn::item(ItemVariant::Default, ItemSize::Default, |item| {
                        item.media_described(ItemMediaVariant::Default, |media| {
                            media.child(person(image_of(login), &initial(login)).filters(Filter::Grayscale(1.0)))
                        })
                        .content(|content| content.gap(4.0).title(*login).description(*email))
                        .actions(|actions| {
                            actions.child(
                                button(ButtonVariant::Ghost, ButtonSize::Icon)
                                    .radius(9999.0)
                                    .child(icon(Icon::Plus)),
                            )
                        })
                    });
                    group.child(row).when(i != last, |group| group.separator())
                })
            }));

        // `--radius: 0.65rem` on the content: its own corners (`rounded-md`),
        // its rows' (`rounded-sm`) and the items' (`rounded-md`) follow it.
        let r: f32 = 0.65 * 16.0;
        let menu = dropdown_menu_content()
            .align(SideAlign::End)
            .width(288.0)
            .radius(r * 0.8)
            .children(PEOPLE.iter().map(move |(login, email)| {
                dropdown_menu_item(login, MenuItem::default())
                    .padding(0.0)
                    .radius(r * 0.6)
                    .child(shadcn::item(ItemVariant::Default, ItemSize::Sm, |item| {
                        item.width(pct(100.0))
                            .padding(8.0)
                            .radius(r * 0.8)
                            .media_described(ItemMediaVariant::Default, |media| {
                                media.child(
                                    avatar(|a| {
                                        let load = primitives::avatar::ImageLoad::from(image_of(login));
                                        a.image_with(
                                            move || load.clone(),
                                            |_| {},
                                            |i| i.filters(Filter::Grayscale(1.0)),
                                        );
                                        a.fallback(initial(login));
                                    })
                                    .size(32.0),
                                )
                            })
                            .content(|content| content.gap(2.0).title(*login).description(*email))
                    }))
            }));
        let dropdown = div()
            .display(Display::Flex)
            .min_height(256.0)
            .width(pct(100.0))
            .max_width(448.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Center)
            .gap(24.0)
            .child(
                dropdown_menu()
                    .child(dropdown_menu_trigger(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .width(Length::FitContent)
                            .child("Select")
                            .child(icon(Icon::ChevronDown)),
                    ))
                    .child(menu),
            );

        let header = div()
            .display(Display::Flex)
            .width(pct(100.0))
            .max_width(576.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(shadcn::item_group(|group| {
                group
                    .display(Display::Grid)
                    .grid_columns(Tracks::repeat(3, Track::Fr(1.0)))
                    .gap(16.0)
                    .children(MODELS.iter().zip(&models).map(|((name, description, _), cover)| {
                        shadcn::item_link(ItemVariant::Outline, ItemSize::Default, |item| {
                            item.header(|header| {
                                header.child(cover.clone().map(|c| {
                                    image(c)
                                        .aspect_ratio(1.0)
                                        .width(pct(100.0))
                                        .radius(6.0)
                                        .filters(Filter::Grayscale(1.0))
                                }))
                            })
                            .content(|content| content.title(*name).description(*description))
                        })
                    }))
            }));

        let images =
            div()
                .display(Display::Flex)
                .width(pct(100.0))
                .max_width(448.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(24.0)
                .child(shadcn::item_group(|group| {
                    group.gap(16.0).children(MUSIC.iter().zip(&covers).map(
                        |((title, artist, album, duration), cover)| {
                            shadcn::item_link(ItemVariant::Outline, ItemSize::Default, |item| {
                                item.media_described(ItemMediaVariant::Image, |media| {
                                    media.child(
                                        cover
                                            .clone()
                                            .map(|c| image(c).size(pct(100.0)).filters(Filter::Grayscale(1.0))),
                                    )
                                })
                                .content(|content| {
                                    content
                                        .title_with(
                                            text(format!("{title} - ")).span(span(*album).text_color(move || {
                                                t.color(shadcn::theme::ColorRole::MutedForeground)
                                            })),
                                            |title| title.line_clamp(1),
                                        )
                                        .description(*artist)
                                })
                                .content(|content| {
                                    content
                                        .flex(Flex::NONE)
                                        .text_align(TextAlign::Center)
                                        .description(*duration)
                                })
                            })
                        },
                    ))
                }));

        let links = div()
            .display(Display::Flex)
            .width(pct(100.0))
            .max_width(448.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(shadcn::item_link(ItemVariant::Default, ItemSize::Default, |item| {
                item.content(|content| {
                    content
                        .title("Visit our documentation")
                        .description("Learn how to get started with our components.")
                })
                .actions(|actions| actions.child(icon(Icon::ChevronRight)))
            }))
            .child(shadcn::item_link(ItemVariant::Outline, ItemSize::Default, |item| {
                item.content(|content| {
                    content
                        .title("External resource")
                        .description("Opens in a new tab with security attributes.")
                })
                .actions(|actions| actions.child(icon(Icon::ExternalLink)))
            }));

        page(
            "Item",
            gui::column(|lay| {
                lay.hug(demo("ItemDropdownDemo.vue", dropdown));
                lay.hug(demo("ItemDemo.vue", sizes()));
                lay.hug(demo("ItemIconDemo.vue", icon_demo));
                lay.hug(demo("ItemVariantDemo.vue", variants));
                lay.hug(demo("ItemAvatarDemo.vue", avatar_demo));
                lay.hug(demo("ItemGroupDemo.vue", group));
                lay.hug(demo("ItemHeaderDemo.vue", header));
                lay.hug(demo("ItemImageDemo.vue", images));
                lay.hug(demo("ItemLinkDemo.vue", links));
                lay.hug(demo("ItemSizeDemo.vue", sizes()));
            })
            .gap(32.0),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.click_text("Select")?;
    s.frame("people menu open")?;
    // The menu's second row; the page shows the same people further down.
    let (x, y) = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("dropdown-menu-item"))
        .nth(1)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .map(|b| (b.x + b.width / 2.0, b.y + b.height / 2.0))
        .ok_or_else(|| ScenarioError::TextNotFound("dropdown-menu-item".to_owned()))?;
    s.hover(x, y);
    s.frame("hover maxleiter")?;
    s.click(x, y);
    s.frame("menu closed after pick")?;
    let (x, y) = s.locate("Your profile has been verified.")?;
    s.hover(x, y);
    s.frame("hover link item")?;
    Ok(())
}
