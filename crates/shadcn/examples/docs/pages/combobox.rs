use std::rc::Rc;
use std::sync::Arc;

use gui::prelude::*;
use gui::{Icon, ImageSource, Modifiers, NamedKey, ScenarioError, SideAlign, Signal, div, icon, text};
use shadcn::theme::{ColorRole, Tone};
use shadcn::{
    ButtonSize, ButtonVariant, CommandItem, CommandSection, avatar, button, combobox, combobox_items, combobox_list,
    command, command_input, command_list, popover, theme,
};

use crate::{MOTION_MS, Render, Shot, demo, motion_frames, page, photo};

const FRAMEWORKS: [&str; 5] = ["Next.js", "SvelteKit", "Nuxt.js", "Remix", "Astro"];

/// ComboboxWithListboxDemo's frameworks: the value the search matches, the label shown.
const FRAMEWORK_VALUES: [(&str, &str); 5] = [
    ("next.js", "Next.js"),
    ("sveltekit", "SvelteKit"),
    ("nuxt.js", "Nuxt.js"),
    ("remix", "Remix"),
    ("astro", "Astro"),
];

/// ComboboxTimezoneDemo's regions and their zones' labels (`by="label"`).
const TIMEZONES: [(&str, [&str; 6]); 3] = [
    (
        "Americas",
        [
            "(GMT-5) New York",
            "(GMT-8) Los Angeles",
            "(GMT-6) Chicago",
            "(GMT-5) Toronto",
            "(GMT-8) Vancouver",
            "(GMT-3) São Paulo",
        ],
    ),
    (
        "Europe",
        [
            "(GMT+0) London",
            "(GMT+1) Paris",
            "(GMT+1) Berlin",
            "(GMT+1) Rome",
            "(GMT+1) Madrid",
            "(GMT+1) Amsterdam",
        ],
    ),
    (
        "Asia/Pacific",
        [
            "(GMT+9) Tokyo",
            "(GMT+8) Shanghai",
            "(GMT+8) Singapore",
            "(GMT+4) Dubai",
            "(GMT+11) Sydney",
            "(GMT+9) Seoul",
        ],
    ),
];

/// ComboboxUserDemo's users, by GitHub login.
const USERS: [&str; 3] = ["shadcn", "leerob", "evilrabbit"];

#[cfg(test)]
#[path = "../../../tests/support/scheme.rs"]
mod scheme;

#[cfg(test)]
#[test]
fn combobox_demo_row_follows_the_scheme() {
    fn fixture() -> gui::Element {
        let selected = Signal::new(vec![String::from("Next.js")]);
        let data = Arc::new(vec![CommandSection::group(None, [CommandItem::new("Next.js")])]);
        combobox::<Option<String>>(
            button(ButtonVariant::Outline, ButtonSize::Default).child("Framework"),
            combobox_list(
                "Search",
                combobox_items(data, move |item, row, _indicator| {
                    row.child(framework_tick(selected, &item.value))
                        .child(item.value.clone())
                }),
            ),
        )
        .open(Signal::new(true))
        .into_element()
    }
    let names = ["framework-tick", "combobox-item"];
    scheme::assert_scheme_switch(fixture, &names);
}

/// The checkbox on the multi-select demo's command row.
fn framework_tick(selected: Signal<Vec<String>>, value: &str) -> gui::Div {
    let value = value.to_owned();
    let on = gui::Computed::new(move || selected.with(|v| v.contains(&value)));
    let th = shadcn::theme::use_theme();
    div()
        .named("framework-tick")
        .size(16.0)
        .flex_shrink(0.0)
        .radius(4.0)
        .border(1.0)
        .border_color(move || {
            if on.get() {
                th.color(ColorRole::Primary)
            } else {
                th.color(ColorRole::Input)
            }
        })
        .background(move || on.get().then(|| th.color(ColorRole::Primary)))
        .text_color(move || on.get().then(|| th.color(ColorRole::PrimaryForeground)))
        .child(gui::component::show(move || on.get(), || icon(Icon::Check).size(14.0)))
}

pub fn render() -> Render {
    let framework = Signal::labeled("framework", None::<String>);
    let frameworks = Signal::labeled("frameworks", Vec::<String>::new());
    let timezone = Signal::labeled("timezone", Some(TIMEZONES[0].1[0].to_owned()));
    let user = Signal::labeled("user", None::<String>);
    let photos: Rc<Vec<(&str, Option<ImageSource>)>> = Rc::new(USERS.iter().map(|u| (*u, photo(u))).collect());
    let listbox = Signal::labeled("listbox open", false);
    let listbox_value = Signal::labeled("listbox framework", None::<String>);
    // The lists' data, once: the items are their values.
    let frameworks_list = Arc::new(vec![
        CommandSection::empty("No framework found."),
        CommandSection::group(None, FRAMEWORKS.map(CommandItem::new)),
    ]);
    let timezones_list: Arc<Vec<CommandSection>> = Arc::new(
        std::iter::once(CommandSection::empty("No timezone found."))
            .chain(TIMEZONES.map(|(region, zones)| CommandSection::group(Some(region), zones.map(CommandItem::new))))
            .collect(),
    );
    let create_timezone = Arc::new(vec![
        CommandSection::Separator,
        CommandSection::group(None, [CommandItem::null("Create timezone")]),
    ]);
    let users_list = Arc::new(vec![
        CommandSection::empty("No user found."),
        CommandSection::group(None, USERS.map(CommandItem::new)),
        CommandSection::Separator,
        CommandSection::group(None, [CommandItem::null("Create user")]),
    ]);
    let listbox_list = Arc::new(vec![
        CommandSection::empty("No framework found."),
        CommandSection::group(None, FRAMEWORK_VALUES.map(|(value, _)| CommandItem::new(value))),
    ]);
    Box::new(move || {
        let t = theme();
        let th = shadcn::theme::use_theme();
        // `Avatar class="size-5"` with the user's photo, or their initial.
        let face = {
            let photos = Rc::clone(&photos);
            move |login: &str| {
                let source = photos.iter().find(|(u, _)| *u == login).and_then(|(_, p)| p.as_ref());
                avatar(|a| {
                    a.image(source);
                    a.fallback(login.chars().take(1).collect::<String>());
                })
                .size(20.0)
            }
        };
        let outline = || button(ButtonVariant::Outline, ButtonSize::Default);

        let demo_combobox = combobox(
            outline()
                .width(200.0)
                .justify_content(Justify::Between)
                .child(gui::text_bound(move || {
                    framework.get().unwrap_or_else(|| String::from("Select framework..."))
                }))
                .child(icon(Icon::ChevronsUpDown).opacity(0.5)),
            combobox_list(
                "Search framework...",
                combobox_items(Arc::clone(&frameworks_list), |item, row, indicator| {
                    row.child(item.value.clone()).child(indicator)
                }),
            ),
        )
        .model(framework);

        let many_combobox = combobox(
            outline()
                .width(280.0)
                .justify_content(Justify::Between)
                .child(
                    gui::text_bound(move || {
                        frameworks.with(|picked| {
                            if picked.is_empty() {
                                String::from("Select frameworks...")
                            } else {
                                picked.join(", ")
                            }
                        })
                    })
                    .truncate(true)
                    .nowrap(true)
                    .overflow_x(Overflow::Hidden)
                    .min_width(0.0),
                )
                .child(icon(Icon::ChevronsUpDown).opacity(0.5)),
            combobox_list(
                "Search framework...",
                combobox_items(Arc::clone(&frameworks_list), move |item, row, _indicator| {
                    row.child(framework_tick(frameworks, &item.value))
                        .child(item.value.clone())
                }),
            )
            .align(SideAlign::Start)
            .width(280.0),
        )
        .model(frameworks);

        let tz_trigger = outline()
            .height(48.0)
            .width(200.0)
            .justify_content(Justify::Between)
            .padding_x(10.0)
            .child(gui::component::dynamic_view(
                move || timezone.get(),
                move |zone| {
                    zone.as_deref().map_or_else(
                        || div().child("Select timezone"),
                        |z| {
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(2.0)
                                .child(
                                    text(
                                        TIMEZONES
                                            .iter()
                                            .find(|(_, zones)| zones.contains(&z))
                                            .map_or("", |(region, _)| *region),
                                    )
                                    .text_color(t.muted_foreground)
                                    .text_size(12.0)
                                    .line_height(16.0)
                                    .font_weight(400),
                                )
                                .child(text(z))
                        },
                    )
                },
            ))
            .child(icon(Icon::ChevronDown).text_color(t.muted_foreground));
        let tz_combobox = combobox(
            tz_trigger,
            combobox_list(
                "Search timezone...",
                combobox_items(Arc::clone(&timezones_list), move |item, row, indicator| {
                    if item.null {
                        return row
                            .child(
                                icon(Icon::PlusCircle).text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground))),
                            )
                            .child(item.value.clone());
                    }
                    row.child(item.value.clone()).child(indicator)
                })
                .max_h_px(260.0)
                .footer(Arc::clone(&create_timezone)),
            )
            .align(SideAlign::Start)
            .width(288.0),
        )
        .model(timezone);

        let trigger_face = face.clone();
        let user_trigger = outline()
            .width(200.0)
            .justify_content(Justify::Between)
            .child(gui::component::dynamic_view(
                move || user.get(),
                move |who| {
                    who.as_deref().map_or_else(
                        || div().child("Select user..."),
                        |login| {
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .child(trigger_face(login))
                                .child(login.to_owned())
                        },
                    )
                },
            ))
            .child(icon(Icon::ChevronsUpDown).opacity(0.5));
        let user_combobox = combobox(
            user_trigger,
            combobox_list(
                "Search user...",
                combobox_items(Arc::clone(&users_list), move |item, row, indicator| {
                    if item.null {
                        return row
                            .child(
                                icon(Icon::PlusCircle).text_color(th.bind_ink(Tone::role(ColorRole::MutedForeground))),
                            )
                            .child(item.value.clone());
                    }
                    row.child(face(&item.value)).child(item.value.clone()).child(indicator)
                }),
            ),
        )
        .model(user);

        let listbox_label = gui::text_bound(move || {
            listbox_value.with(|current| {
                FRAMEWORK_VALUES
                    .iter()
                    .find(|(v, _)| current.as_deref() == Some(*v))
                    .map_or("Select framework...", |(_, label)| *label)
                    .to_owned()
            })
        });
        let listbox_items = command_list(Arc::clone(&listbox_list), move |item, row| {
            let label = FRAMEWORK_VALUES
                .iter()
                .find(|(v, _)| *v == item.value)
                .map_or("", |(_, l)| *l);
            let value = item.value.clone();
            row.child(label)
                .child(icon(Icon::Check).margin_left(Length::Auto).opacity(move || {
                    if listbox_value.with(|v| v.as_ref() == Some(&value)) {
                        1.0
                    } else {
                        0.0
                    }
                }))
        })
        .on_select(move |item: CommandItem| {
            let value = item.value;
            listbox_value.update(|v| *v = (v.as_deref() != Some(value.as_str())).then(|| value.clone()));
            listbox.set(false);
        });
        let with_listbox = popover(
            outline()
                .width(200.0)
                .justify_content(Justify::Between)
                .child(listbox_label)
                .child(icon(Icon::ChevronsUpDown).opacity(0.5)),
            |panel| {
                panel.width(200.0).padding(0.0).child(
                    command()
                        .child(command_input("Search framework..."))
                        .child(listbox_items),
                )
            },
        )
        .open(listbox);

        page(
            "Combobox",
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(24.0)
                .child(demo("ComboboxDemo.vue", demo_combobox))
                .child(demo("ComboboxMultipleDemo.vue", many_combobox))
                .child(demo("ComboboxTimezoneDemo.vue", tz_combobox))
                .child(demo("ComboboxUserDemo.vue", user_combobox))
                .child(demo("ComboboxWithListboxDemo.vue", with_listbox)),
        )
    })
}

fn key(s: &mut Shot, k: NamedKey) {
    s.press(k, Modifiers::default());
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    motion_frames(s, "opening", &MOTION_MS, |s| s.click_text("Select framework..."))?;
    motion_frames(s, "closing", &MOTION_MS, |s| {
        s.press(NamedKey::Escape, Modifiers::default());
        Ok(())
    })?;
    s.click_text("Select framework...")?;
    s.frame("open, first highlighted")?;
    let (x, y) = s.locate("Remix")?;
    s.hover(x, y);
    s.frame("hover remix")?;
    s.type_text("n");
    s.frame("typed n")?;
    key(s, NamedKey::ArrowDown);
    s.frame("arrow down")?;
    key(s, NamedKey::Enter);
    s.frame("enter picks")?;
    s.click_text("Nuxt.js")?;
    s.settle()?;
    s.frame("reopen shows the check")?;
    s.type_text("zz");
    s.frame("no framework found")?;
    key(s, NamedKey::Escape);
    s.frame("escape closes")?;
    // `multiple`: each pick toggles its box and the list stays open.
    s.click_text("Select frameworks...")?;
    s.settle()?;
    s.click_text("SvelteKit")?;
    s.settle()?;
    s.click_text("Astro")?;
    s.frame("multiple: two ticked, still open")?;
    key(s, NamedKey::Escape);
    s.frame("multiple trigger lists both")?;
    s.click_text("(GMT-5) New York")?;
    s.frame("timezones open on new york")?;
    s.type_text("tok");
    s.settle()?;
    s.click_text("(GMT+9) Tokyo")?;
    s.frame("tokyo under asia/pacific")?;
    s.click_text("Select user...")?;
    s.frame("users with their photos")?;
    s.click_text("leerob")?;
    s.frame("leerob chosen")?;
    s.click_text("leerob")?;
    s.settle()?;
    s.click_text("Create user")?;
    s.frame("create user clears the choice")?;
    s.click_text("Select framework...")?;
    s.frame("listbox popover open")?;
    s.click_text("Remix")?;
    s.frame("listbox picks remix")?;
    Ok(())
}
