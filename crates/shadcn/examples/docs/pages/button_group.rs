use gui::prelude::*;
use gui::{Icon, ScenarioError, Signal, TextField, div, icon, text};
use shadcn::{
    Button, ButtonSize, ButtonVariant, InputGroupAlign, InputGroupButtonSize, Orientation, button, button_group,
    button_group_of_groups, input, input_group, input_group_addon, input_group_button, input_group_input, select,
    use_theme,
};

use crate::{Render, Shot, demo, page};

static PLUS: gui::SvgIcon = gui::SvgIcon::new("tabler/plus", include_str!("../../../assets/icons/tabler/plus.svg"));

const H: Orientation = Orientation::Horizontal;

/// ButtonGroupWithSelectDemo's currencies: the symbol (its value) and name.
const CURRENCIES: [(&str, &str); 3] = [("$", "US Dollar"), ("€", "Euro"), ("£", "British Pound")];

fn outline(label: &str, size: ButtonSize) -> Button {
    button(ButtonVariant::Outline, size).child(label.to_owned())
}

/// `9999rem`, the radius of the input group demo.
const PILL: f32 = 9999.0 * 16.0;

fn outline_icon(i: Icon, size: ButtonSize) -> Button {
    button(ButtonVariant::Outline, size).child(icon(i))
}

fn action_menu(follow: bool) -> gui::Element {
    use shadcn::{
        MenuItem, MenuItemVariant, dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_radio_group,
        dropdown_menu_radio_item, dropdown_menu_separator, dropdown_menu_sub, dropdown_menu_sub_content,
        dropdown_menu_sub_trigger, dropdown_menu_trigger,
    };
    let entry = |title: &'static str, glyph, variant| {
        dropdown_menu_item(title, MenuItem::default().variant(variant))
            .child(icon(glyph))
            .child(title)
    };
    let normal = MenuItemVariant::Default;
    let end = dropdown_menu_content().align(gui::SideAlign::End);
    let (trigger, content) = if follow {
        (
            outline_icon(Icon::ChevronDown, ButtonSize::Default).padding_left(8.0),
            end.width(176.0)
                .child(entry("Mute Conversation", Icon::VolumeOff, normal))
                .child(entry("Mark as Read", Icon::Check, normal))
                .child(entry("Report Conversation", Icon::TriangleAlert, normal))
                .child(entry("Block User", Icon::UserRoundX, normal))
                .child(entry("Share Conversation", Icon::Share, normal))
                .child(entry("Copy Conversation", Icon::Copy, normal))
                .child(dropdown_menu_separator())
                .child(entry("Delete Conversation", Icon::Trash, MenuItemVariant::Destructive)),
        )
    } else {
        (
            outline_icon(Icon::Ellipsis, ButtonSize::Icon).aria_label(Some("More Options".to_owned())),
            end.width(160.0)
                .child(entry("Mark as Read", Icon::MailCheck, normal))
                .child(entry("Archive", Icon::Archive, normal))
                .child(dropdown_menu_separator())
                .child(entry("Snooze", Icon::Clock, normal))
                .child(entry("Add to Calendar", Icon::CalendarPlus, normal))
                .child(entry("Add to List", Icon::ListFilterPlus, normal))
                .child(
                    dropdown_menu_sub()
                        .child(dropdown_menu_sub_trigger("Label As...", MenuItem::default()))
                        .child(
                            dropdown_menu_sub_content().child(
                                dropdown_menu_radio_group()
                                    .model(Signal::labeled("message label", "personal".to_owned()))
                                    .child(dropdown_menu_radio_item("Personal", "personal", false))
                                    .child(dropdown_menu_radio_item("Work", "work", false))
                                    .child(dropdown_menu_radio_item("Other", "other", false)),
                            ),
                        ),
                )
                .child(dropdown_menu_separator())
                .child(entry("Trash", Icon::Trash2, MenuItemVariant::Destructive)),
        )
    };
    dropdown_menu()
        .child(dropdown_menu_trigger(trigger))
        .child(content)
        .into_element()
}

pub fn render() -> Render {
    let search = TextField::new("");
    let message = TextField::new("");
    let voice = Signal::labeled("voice mode", false);
    let nested_message = TextField::new("");
    let amount = TextField::new("");
    let currency = Signal::labeled("currency", Some("$".to_owned()));
    let t = use_theme();
    let muted = move || t.color(shadcn::theme::ColorRole::MutedForeground);
    page(
        "Button Group",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(demo(
                "ButtonGroupDemo.vue",
                button_group_of_groups(
                    H,
                    [
                        button_group(H, [outline_icon(Icon::ArrowLeft, ButtonSize::Icon)]),
                        button_group(
                            H,
                            [
                                outline("Archive", ButtonSize::Default),
                                outline("Report", ButtonSize::Default),
                            ],
                        ),
                        button_group(
                            H,
                            [
                                outline("Snooze", ButtonSize::Default).into_element(),
                                action_menu(false),
                            ],
                        ),
                    ],
                ),
            ))
            .child(demo(
                "ButtonGroupSizeDemo.vue",
                gui::column(|lay| {
                    lay.hug(button_group(
                        H,
                        [
                            outline("Small", ButtonSize::Sm),
                            outline("Button", ButtonSize::Sm),
                            outline("Group", ButtonSize::Sm),
                            outline_icon(Icon::Plus, ButtonSize::IconSm),
                        ],
                    ));
                    lay.hug(button_group(
                        H,
                        [
                            outline("Default", ButtonSize::Default),
                            outline("Button", ButtonSize::Default),
                            outline("Group", ButtonSize::Default),
                            outline_icon(Icon::Plus, ButtonSize::Icon),
                        ],
                    ));
                    lay.hug(button_group(
                        H,
                        [
                            outline("Large", ButtonSize::Lg),
                            outline("Button", ButtonSize::Lg),
                            outline("Group", ButtonSize::Lg),
                            outline_icon(Icon::Plus, ButtonSize::IconLg),
                        ],
                    ));
                })
                .align_items(Align::Start)
                .gap(32.0),
            ))
            .child(demo(
                "ButtonGroupNestedDemo.vue",
                button_group_of_groups(
                    H,
                    [
                        button_group(H, [outline_icon(Icon::Plus, ButtonSize::Icon)]),
                        button_group(
                            H,
                            [
                                input_group(input_group_input(&nested_message).placeholder("Send a message...")).addon(
                                    input_group_addon(InputGroupAlign::InlineEnd).child(shadcn::tooltip(
                                        div().child(icon(Icon::AudioLines)),
                                        text("Voice Mode"),
                                    )),
                                ),
                            ],
                        ),
                    ],
                ),
            ))
            .child(demo(
                "ButtonGroupOrientationDemo.vue",
                button_group(
                    Orientation::Vertical,
                    [
                        outline_icon(Icon::Plus, ButtonSize::Icon),
                        outline_icon(Icon::Minus, ButtonSize::Icon),
                    ],
                ),
            ))
            .child(demo(
                "ButtonGroupSeparatorDemo.vue",
                shadcn::button_group_with(H, |group| {
                    group.child(button(ButtonVariant::Secondary, ButtonSize::Sm).child("Copy"));
                    group.separator();
                    group.child(button(ButtonVariant::Secondary, ButtonSize::Sm).child("Paste"));
                }),
            ))
            .child(demo(
                "ButtonGroupSplitDemo.vue",
                shadcn::button_group_with(H, |group| {
                    group.child(button(ButtonVariant::Secondary, ButtonSize::Default).child("Button"));
                    group.separator();
                    group.child(button(ButtonVariant::Secondary, ButtonSize::Icon).child(icon(Icon::Svg(&PLUS))));
                }),
            ))
            .child(demo(
                "ButtonGroupWithInputDemo.vue",
                button_group(
                    H,
                    [
                        input().field(search).placeholder("Search...").into_element(),
                        outline_icon(Icon::Search, ButtonSize::Default).into_element(),
                    ],
                ),
            ))
            .child(demo(
                "ButtonGroupWithPopoverDemo.vue",
                button_group(
                    H,
                    [
                        button(ButtonVariant::Outline, ButtonSize::Default)
                            .child(icon(Icon::Bot))
                            .child("Copilot")
                            .into_element(),
                        shadcn::popover(
                            outline_icon(Icon::ChevronDown, ButtonSize::Icon)
                                .aria_label(Some("Open Popover".to_owned())),
                            |panel| {
                                panel
                                    .align(gui::SideAlign::End)
                                    .radius(12.0)
                                    .child(text("Start a new task with Copilot").font_weight(600))
                                    .child("Describe your task in natural language.")
                                    .child(
                                        shadcn::field(shadcn::FieldOrientation::Vertical, false)
                                            .child(
                                                shadcn::textarea()
                                                    .placeholder("I need to...")
                                                    .map(|editor| editor.aria_label("Task Description")),
                                            )
                                            .child(shadcn::field_description(
                                                "Copilot will open a pull request for review.",
                                            )),
                                    )
                            },
                        )
                        .into_element(),
                    ],
                ),
            ))
            .child(demo(
                "ButtonGroupWithDropdownMenuDemo.vue",
                button_group(
                    H,
                    [outline("Follow", ButtonSize::Default).into_element(), action_menu(true)],
                ),
            ))
            .child(demo(
                "ButtonGroupInputGroupDemo.vue",
                // `--radius: 9999rem` on the group: the button and the
                // input group (`rounded-md`) and the input group's button
                // (`rounded-[calc(var(--radius)-5px)]`) follow it.
                button_group_of_groups(
                    H,
                    [
                        button_group(H, [outline_icon(Icon::Plus, ButtonSize::Icon).radius(PILL * 0.8)]),
                        button_group(
                            H,
                            [input_group(
                                input_group_input(&message)
                                    .placeholder(move || {
                                        if voice.get() {
                                            "Record and send audio..."
                                        } else {
                                            "Send a message..."
                                        }
                                        .to_owned()
                                    })
                                    .disabled(move || voice.get()),
                            )
                            .radius(PILL * 0.8)
                            .addon(
                                input_group_addon(InputGroupAlign::InlineEnd).button(shadcn::tooltip(
                                    input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::IconXs)
                                        .radius(PILL - 5.0)
                                        .aria_pressed(move || {
                                            Some(if voice.get() {
                                                gui::Toggled::True
                                            } else {
                                                gui::Toggled::False
                                            })
                                        })
                                        .on_click(move |_| voice.update(|on| *on = !*on))
                                        .child(
                                            div()
                                                .display(Display::Flex)
                                                .width(pct(100.0))
                                                .height(pct(100.0))
                                                .radius(PILL)
                                                .align_items(Align::Center)
                                                .justify_content(Justify::Center)
                                                .background(move || match (voice.get(), t.colors().dark) {
                                                    (false, _) => gui::Color::TRANSPARENT,
                                                    (true, true) => gui::Color::oklch(0.47, 0.157, 37.304),
                                                    (true, false) => gui::Color::oklch(0.954, 0.038, 75.164),
                                                })
                                                .child(icon(Icon::AudioLines).size(16.0).text_color(move || {
                                                    match (voice.get(), t.colors().dark) {
                                                        (false, _) => {
                                                            t.color(shadcn::theme::ColorRole::MutedForeground)
                                                        }
                                                        (true, true) => gui::Color::oklch(0.954, 0.038, 75.164),
                                                        (true, false) => gui::Color::oklch(0.553, 0.195, 38.402),
                                                    }
                                                })),
                                        ),
                                    text("Voice Mode"),
                                )),
                            )],
                        ),
                    ],
                ),
            ))
            .child(demo(
                "ButtonGroupWithSelectDemo.vue",
                button_group_of_groups(
                    H,
                    [
                        button_group(
                            H,
                            [
                                // The trigger's slot is the value itself, not a `SelectValue`.
                                select(currency, move |cx| {
                                    vec![
                                        cx.display(gui::text_bound(move || currency.get().unwrap_or_default())),
                                        cx.content(move |c| {
                                            CURRENCIES
                                                .map(|(symbol, name)| {
                                                    c.item(symbol, symbol).child(text(name).text_color(muted)).finish()
                                                })
                                                .into_iter()
                                                .collect()
                                        })
                                        .min_width(96.0)
                                        .finish(),
                                    ]
                                })
                                .font_family(FontFamily::GEIST_MONO)
                                .into_element(),
                                input().field(amount).placeholder("10.00").into_element(),
                            ],
                        ),
                        button_group(H, [outline_icon(Icon::ArrowRight, ButtonSize::Icon)]),
                    ],
                ),
            )),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("Report")?;
    s.hover(x, y);
    s.frame("hover report")?;
    let (x, y) = s.locate("Search...")?;
    s.click(x, y);
    s.type_text("shadcn");
    s.frame("input focused")?;
    super::thread::click_named(s, "ButtonGroupInputGroupDemo.vue", "input-group-button")?;
    s.locate("Record and send audio...")?;
    super::thread::click_named(s, "ButtonGroupInputGroupDemo.vue", "input-group-button")?;
    s.locate("Send a message...")?;
    Ok(())
}
