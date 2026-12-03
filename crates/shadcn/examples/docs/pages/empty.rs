use gui::prelude::*;
use gui::{Icon, ImageSource, ScenarioError, TextField, icon};
use shadcn::{
    ButtonSize, ButtonVariant, EmptyMediaVariant, InputGroupAlign, avatar, button, input_group, input_group_addon,
    input_group_input, kbd, use_theme,
};

use crate::{Render, Shot, demo, page, photo};

static FOLDER_CODE: gui::SvgIcon = gui::SvgIcon::new("tabler/folder-code", include_str!("icons/folder-code.svg"));
static CLOUD: gui::SvgIcon = gui::SvgIcon::new("tabler/cloud", include_str!("icons/cloud.svg"));
static BELL: gui::SvgIcon = gui::SvgIcon::new("tabler/bell", include_str!("icons/bell.svg"));

/// An avatar with its picture, or its initials until there is one.
fn person(image: Option<&ImageSource>, initials: &str) -> shadcn::AvatarRoot {
    avatar(|a| {
        a.image(image);
        a.fallback(initials);
    })
}

pub fn render() -> Render {
    let portrait = photo("shadcn");
    let team =
        [("shadcn", "CN"), ("maxleiter", "LR"), ("evilrabbit", "ER")].map(|(login, initials)| (photo(login), initials));
    let search = TextField::new("");
    let t = use_theme();
    let projects = shadcn::empty(|empty| {
        empty
            .header(|header| {
                header
                    .media_icon(Icon::Svg(&FOLDER_CODE))
                    .title("No Projects Yet")
                    .description("You haven't created any projects yet. Get started by creating your first project.")
            })
            .content(|content| {
                content.child(
                    gui::row(|lay| {
                        lay.hug(button(ButtonVariant::Default, ButtonSize::Default).child("Create Project"));
                        lay.hug(button(ButtonVariant::Outline, ButtonSize::Default).child("Import Project"));
                    })
                    .gap(8.0),
                )
            })
            .child(
                button(ButtonVariant::Link, ButtonSize::Sm)
                    .text_color(move || t.color(shadcn::theme::ColorRole::MutedForeground))
                    .child("Learn More")
                    .child(icon(Icon::ArrowUpRight)),
            )
    });
    let cloud = shadcn::empty(|empty| {
        empty
            .border(1.0)
            .header(|header| {
                header
                    .media_icon(Icon::Svg(&CLOUD))
                    .title("Cloud Storage Empty")
                    .description("Upload files to your cloud storage to access them anywhere.")
            })
            .content(|content| content.child(button(ButtonVariant::Outline, ButtonSize::Sm).child("Upload Files")))
    });
    let picture = avatar(|parts| {
        let load = primitives::avatar::ImageLoad::from(portrait.as_ref());
        parts.image_with(
            move || load.clone(),
            |_| {},
            |image| image.filters(Filter::Grayscale(1.0)),
        );
        parts.fallback("LR");
    })
    .size(48.0);
    let offline = shadcn::empty(|empty| {
        empty
            .header(|header| {
                header
                    .media(EmptyMediaVariant::Default, |media| media.child(picture))
                    .title("User Offline")
                    .description(
                        "This user is currently offline. You can leave a message to notify them or try again later.",
                    )
            })
            .content(|content| content.child(button(ButtonVariant::Default, ButtonSize::Sm).child("Leave Message")))
    });
    let notifications = shadcn::empty(|empty| {
        empty
            .height(pct(100.0))
            .background(move || t.color(shadcn::theme::ColorRole::Muted).opacity(0.3))
            .header(|header| {
                header
                    .media_icon(Icon::Svg(&BELL))
                    .title("No Notifications")
                    .description_with("You're all caught up. New notifications will appear here.", |text| {
                        text.max_width(320.0).text_wrap(WrapStyle::Pretty)
                    })
            })
            .content(|content| {
                content.child(
                    button(ButtonVariant::Outline, ButtonSize::Default)
                        .child(icon(Icon::RefreshCcw))
                        .child("Refresh"),
                )
            })
    });
    let search_box = shadcn::empty(|empty| {
        empty
            .header(|header| {
                header
                    .title("404 - Not Found")
                    .description("The page you're looking for doesn't exist. Try searching for what you need below.")
            })
            .content(|content| {
                content
                    .child(
                        input_group(input_group_input(&search).placeholder("Try searching for pages..."))
                            .width(gui::Length::Fraction(0.75))
                            .addon(input_group_addon(InputGroupAlign::InlineStart).child(icon(Icon::Search)))
                            .addon(input_group_addon(InputGroupAlign::InlineEnd).kbd(kbd().child("/"))),
                    )
                    .description_with_link("Need help? ", "Contact support")
            })
    });
    let members = shadcn::empty(|empty| {
        empty
            .header(|header| {
                header
                    .media(EmptyMediaVariant::Default, |media| {
                        media.child(
                            // `-space-x-2`, and each avatar's `size-12 ring-2 ring-background grayscale`.
                            gui::row(|lay| {
                                for child in team.iter().enumerate().map(|(i, (image, initials))| {
                                    person(image.as_ref(), initials)
                                        .size(48.0)
                                        .ring(move || Ring::new(2.0, t.color(shadcn::theme::ColorRole::Background)))
                                        .filters(Filter::Grayscale(1.0))
                                        .when(i > 0, |d| d.margin_left(-8.0))
                                }) {
                                    lay.hug(child);
                                }
                            }),
                        )
                    })
                    .title("No Team Members")
                    .description("Invite your team to collaborate on this project.")
            })
            .content(|content| {
                content.child(
                    button(ButtonVariant::Default, ButtonSize::Sm)
                        .child(icon(Icon::Plus))
                        .child("Invite Members"),
                )
            })
    });
    page(
        "Empty",
        gui::column(|lay| {
            lay.hug(demo("EmptyDemo.vue", projects));
            lay.hug(demo("EmptyOutlineDemo.vue", cloud));
            lay.hug(demo("EmptyAvatarDemo.vue", offline));
            lay.hug(demo("EmptyBackgroundDemo.vue", notifications));
            lay.hug(demo("EmptyInputGroupDemo.vue", search_box));
            lay.hug(demo("EmptyAvatarGroupDemo.vue", members));
        })
        .gap(24.0),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    crate::still(s)
}
