use gui::prelude::*;
use gui::{Icon, Modifiers, NamedKey, ScenarioError, Signal, TextField, div, icon, text};
use shadcn::{
    ButtonVariant, InputGroupAlign, InputGroupButtonSize, Orientation, input_group, input_group_addon,
    input_group_button, input_group_input, input_group_text, input_group_textarea, label, spinner, spinner_of,
};

use crate::{Render, Shot, demo, page};

const START: InputGroupAlign = InputGroupAlign::InlineStart;
const END: InputGroupAlign = InputGroupAlign::InlineEnd;
const ABOVE: InputGroupAlign = InputGroupAlign::BlockStart;
const BELOW: InputGroupAlign = InputGroupAlign::BlockEnd;

pub fn render() -> Render {
    // One text field per control on the page, made once.
    let f: [TextField; 27] = std::array::from_fn(|_| TextField::new(""));
    let copied = Signal::labeled("copied", false);
    let theme = shadcn::use_theme();
    let favorite = Signal::labeled("favorite", false);
    let ghost_icon = |i: Icon| input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::IconXs).child(icon(i));
    let country = Signal::labeled("country calling code", "");
    let field = |title: &'static str, control: gui::Element| {
        shadcn::field(shadcn::FieldOrientation::Vertical, false)
            .child(shadcn::field_label(title))
            .child(control)
            .child(shadcn::field_description("This is a description of the input group."))
    };
    let security = |trigger: gui::Div| {
        shadcn::popover(trigger, |panel| {
            panel
                .align(gui::SideAlign::Start)
                .child(text("Your connection is not secure.").font_weight(500))
                .child("You should not enter any sensitive information on this site.")
        })
    };
    const PROFILE_URL: &str = "https://x.com/shadcn";
    let feedback = gui::Scope::new();
    let copy = gui::port(move |(wrote, ()): (gui::clipboard::Wrote, ())| {
        if wrote.is_ok() {
            copied.set(true);
            feedback.run(|| gui::clock::after(std::time::Duration::from_secs(2), move || copied.set(false)));
        }
    });
    let fav = favorite;
    page(
        "Input Group",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(demo(
                "InputGroupDemo.vue",
                input_group(input_group_input(&f[0]).placeholder("Search..."))
                    .max_width(320.0)
                    .addon(input_group_addon(START).child(icon(Icon::Search)))
                    .addon(input_group_addon(END).child("12 results")),
            ))
            .child(demo(
                "InputGroupWithIcon.vue",
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(384.0)
                    .gap(24.0)
                    .child(
                        input_group(input_group_input(&f[1]).placeholder("Search..."))
                            .addon(input_group_addon(START).child(icon(Icon::Search))),
                    )
                    .child(
                        input_group(input_group_input(&f[2]).placeholder("Enter your email"))
                            .addon(input_group_addon(START).child(icon(Icon::Mail))),
                    )
                    .child(
                        input_group(input_group_input(&f[3]).placeholder("Card number"))
                            .addon(input_group_addon(START).child(icon(Icon::CreditCard)))
                            .addon(input_group_addon(END).child(icon(Icon::Check))),
                    )
                    .child(
                        input_group(input_group_input(&f[4]).placeholder("Card number"))
                            .addon(input_group_addon(END).child(icon(Icon::Star)).child(icon(Icon::Info))),
                    ),
            ))
            .child(demo(
                "InputGroupWithText.vue",
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(384.0)
                    .gap(24.0)
                    .child(
                        input_group(input_group_input(&f[5]).placeholder("0.00"))
                            .addon(input_group_addon(START).child(input_group_text().child("$")))
                            .addon(input_group_addon(END).child(input_group_text().child("USD"))),
                    )
                    .child(
                        input_group(input_group_input(&f[7]).placeholder("example.com").padding_left(2.0))
                            .addon(input_group_addon(START).child(input_group_text().child("https://")))
                            .addon(input_group_addon(END).child(input_group_text().child(".com"))),
                    )
                    .child(
                        input_group(input_group_input(&f[8]).placeholder("Enter your username"))
                            .addon(input_group_addon(END).child(input_group_text().child("@company.com"))),
                    )
                    .child(
                        input_group(input_group_textarea(&f[9]).placeholder("Enter your message")).addon(
                            input_group_addon(BELOW).child(
                                input_group_text()
                                    .text_size(12.0)
                                    .line_height(16.0)
                                    .text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground))
                                    .child("120 characters left"),
                            ),
                        ),
                    ),
            ))
            .child(demo(
                "InputGroupWithButton.vue",
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(384.0)
                    .gap(24.0)
                    .child(
                        input_group(input_group_input(&f[6]).placeholder(PROFILE_URL).read_only(true)).addon(
                            input_group_addon(END).button(
                                input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::IconXs)
                                    .aria_label(Some("Copy".to_owned()))
                                    .on_click(move |_| gui::clipboard::write(PROFILE_URL.to_owned(), (), copy))
                                    .child(gui::component::dynamic_view(
                                        move || copied.get(),
                                        |&on| icon(Icon::Svg(if on { &CHECK } else { &COPY })),
                                    )),
                            ),
                        ),
                    )
                    .child(shadcn::with_theme(|theme| theme.radius = 9999.0, {
                        let secure = f[10];
                        move || {
                            input_group(input_group_input(&secure))
                                .addon(
                                    input_group_addon(START).button(security(
                                        input_group_button(ButtonVariant::Secondary, InputGroupButtonSize::IconXs)
                                            .child(icon(Icon::Svg(&INFO_CIRCLE))),
                                    )),
                                )
                                .addon(
                                    input_group_addon(START)
                                        .text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground))
                                        .padding_left(6.0)
                                        .child("https://"),
                                )
                                .addon(
                                    input_group_addon(END).button(
                                        input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::IconXs)
                                            .on_click(move |_| fav.update(|v| *v = !*v))
                                            .child(icon(Icon::Svg(&STAR)).text_color(move || {
                                                if favorite.get() {
                                                    gui::Color::hex(0x15_5d_fc)
                                                } else {
                                                    theme.color(shadcn::theme::ColorRole::MutedForeground)
                                                }
                                            })),
                                    ),
                                )
                        }
                    }))
                    .child(
                        input_group(input_group_input(&f[11]).placeholder("Type to search...")).addon(
                            input_group_addon(END).button(
                                input_group_button(ButtonVariant::Secondary, InputGroupButtonSize::Xs).child("Search"),
                            ),
                        ),
                    ),
            ))
            .child(demo(
                "InputGroupWithLabel.vue",
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(384.0)
                    .gap(16.0)
                    .child(
                        input_group(input_group_input(&f[12]).placeholder("shadcn"))
                            .addon(input_group_addon(START).child(label("@"))),
                    )
                    .child(
                        input_group(input_group_input(&f[13]).placeholder("shadcn@vercel.com")).addon(
                            input_group_addon(ABOVE)
                                .child(
                                    label("Email")
                                        .text_color(crate::palette_color(shadcn::theme::ColorRole::Foreground)),
                                )
                                .button(ghost_icon(Icon::Info).margin_left(Length::Auto).radius(9999.0)),
                        ),
                    ),
            ))
            .child(demo(
                "InputGroupWithTooltip.vue",
                shadcn::field_group()
                    .child(field(
                        "Tooltip",
                        input_group(input_group_input(&f[14]))
                            .addon(input_group_addon(END).button(shadcn::tooltip(
                                ghost_icon(Icon::Info).radius(9999.0),
                                "This is content in a tooltip.",
                            )))
                            .into_element(),
                    ))
                    .child(field(
                        "Dropdown",
                        input_group(input_group_input(&f[15]))
                            .addon(
                                input_group_addon(START).button(
                                    shadcn::dropdown_menu()
                                        .child(shadcn::dropdown_menu_trigger(
                                            input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::Xs)
                                                .child(gui::text_bound(move || country.get().to_owned()))
                                                .child(icon(Icon::ChevronDown)),
                                        ))
                                        .child(
                                            shadcn::dropdown_menu_content()
                                                .align(gui::SideAlign::Start)
                                                .min_width(64.0)
                                                .children(["+1", "+44", "+46"].map(|code| {
                                                    shadcn::dropdown_menu_item(code, shadcn::MenuItem::default())
                                                        .on_select(move |_| country.set(code))
                                                        .child(code)
                                                })),
                                        ),
                                ),
                            )
                            .into_element(),
                    ))
                    .child(field(
                        "Popover",
                        input_group(input_group_input(&f[16]))
                            .addon(
                                input_group_addon(START).button(security(
                                    input_group_button(ButtonVariant::Secondary, InputGroupButtonSize::IconXs)
                                        .child(icon(Icon::Info)),
                                )),
                            )
                            .addon(input_group_addon(START).padding_left(4.0).child("https://"))
                            .addon(input_group_addon(END).button(ghost_icon(Icon::Star).on_click(|_| {
                                shadcn::toast("Added to favorites");
                            })))
                            .into_element(),
                    ))
                    .child(field(
                        "Button Group",
                        shadcn::button_group_with(Orientation::Horizontal, |group| {
                            group.text(|cell| cell.child("https://"));
                            group.child(
                                input_group(input_group_input(&f[26]))
                                    .addon(input_group_addon(END).child(icon(Icon::Info))),
                            );
                            group.text(|cell| cell.child(".com"));
                        })
                        .into_element(),
                    )),
            ))
            .child(demo(
                "InputGroupWithDropdown.vue",
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(384.0)
                    .gap(16.0)
                    .child(
                        input_group(input_group_input(&f[17]).placeholder("Enter file name"))
                            .addon(input_group_addon(END).button(ghost_icon(Icon::Ellipsis))),
                    )
                    .child(shadcn::with_theme(|theme| theme.radius = 16.0, {
                        let query = f[18];
                        move || {
                            input_group(input_group_input(&query).placeholder("Enter search query")).addon(
                                input_group_addon(END).button(
                                    input_group_button(ButtonVariant::Ghost, InputGroupButtonSize::Xs)
                                        // `!pr-1.5`: important, so it beats `has-[>svg]:px-2`
                                        // too (the `xs` size pads the same with an icon).
                                        .padding_right(6.0)
                                        .text_size(12.0)
                                        .line_height(16.0)
                                        .child("Search In...")
                                        .child(icon(Icon::ChevronDown).size(12.0)),
                                ),
                            )
                        }
                    })),
            ))
            .child(demo(
                "InputGroupWithSpinner.vue",
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(384.0)
                    .gap(16.0)
                    .child(
                        input_group(input_group_input(&f[20]).placeholder("Searching..."))
                            .addon(input_group_addon(END).child(spinner())),
                    )
                    .child(
                        input_group(input_group_input(&f[21]).placeholder("Processing..."))
                            .addon(input_group_addon(START).child(spinner())),
                    )
                    .child(
                        input_group(input_group_input(&f[22]).placeholder("Saving changes...")).addon(
                            input_group_addon(END)
                                .child(input_group_text().child("Saving..."))
                                .child(spinner()),
                        ),
                    )
                    .child(
                        // `<LoaderIcon class="animate-spin" />`: one linear turn per second.
                        input_group(input_group_input(&f[23]).placeholder("Refreshing data..."))
                            .addon(input_group_addon(START).child(spinner_of(Icon::Loader)))
                            .addon(
                                input_group_addon(END).child(
                                    input_group_text()
                                        .text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground))
                                        .child("Please wait..."),
                                ),
                            ),
                    ),
            ))
            .child(demo(
                "InputGroupWithTextarea.vue",
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(448.0)
                    .gap(16.0)
                    .child(
                        input_group(
                            input_group_textarea(&f[19])
                                .placeholder("console.log('Hello, world!');")
                                .min_height(200.0),
                        )
                        .addon(
                            input_group_addon(BELOW)
                                .border_top(1.0)
                                .border_color(crate::palette_color(shadcn::theme::ColorRole::Border))
                                .child(input_group_text().child("Line 1, Column 1"))
                                .button(
                                    input_group_button(ButtonVariant::Default, InputGroupButtonSize::Sm)
                                        .margin_left(Length::Auto)
                                        .child("Run")
                                        .child(icon(Icon::Svg(&CORNER_DOWN_LEFT))),
                                ),
                        )
                        .addon(
                            input_group_addon(ABOVE)
                                .border_bottom(1.0)
                                .border_color(crate::palette_color(shadcn::theme::ColorRole::Border))
                                .child(
                                    input_group_text()
                                        .font_family(FontFamily::GEIST_MONO)
                                        .font_weight(500)
                                        .child(icon(Icon::Svg(&BRAND_JAVASCRIPT)))
                                        .child(text("script.js")),
                                )
                                .button(ghost_icon(Icon::Svg(&REFRESH)).margin_left(Length::Auto))
                                .button(ghost_icon(Icon::Svg(&COPY))),
                        ),
                    ),
            ))
            .child(demo(
                "InputGroupWithButtonGroup.vue",
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(384.0)
                    .gap(24.0)
                    .child(shadcn::button_group_with(Orientation::Horizontal, |group| {
                        // `ButtonGroupText as-child` on a `Label`: the label's `leading-none`.
                        group.text(|cell| cell.line_height(LineHeight::Relative(1.0)).child("https://"));
                        group.child(
                            input_group(input_group_input(&f[24]))
                                .addon(input_group_addon(END).child(icon(Icon::Link2))),
                        );
                        group.text(|cell| cell.child(".com"));
                    })),
            ))
            .child(demo(
                "InputGroupWithCustomInput.vue",
                // The demo's own `<textarea data-slot="input-group-control">`:
                // `min-h-16 px-3 py-2.5 md:text-sm`, grown to its text.
                div()
                    .display(Display::Grid)
                    .width(pct(100.0))
                    .max_width(384.0)
                    .gap(24.0)
                    .child(
                        input_group(
                            input_group_textarea(&f[25])
                                .placeholder("Autoresize textarea...")
                                .padding_x(12.0)
                                .padding_y(10.0),
                        )
                        .addon(
                            input_group_addon(BELOW).button(
                                input_group_button(ButtonVariant::Default, InputGroupButtonSize::Sm)
                                    .margin_left(Length::Auto)
                                    .child("Submit"),
                            ),
                        ),
                    ),
            )),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("Search...")?;
    s.click(x, y);
    s.type_text("shadcn");
    s.frame("focused ring on the group")?;
    let (x, y) = s.locate("12 results")?;
    s.click(x, y);
    s.press(NamedKey::Backspace, Modifiers::default());
    s.frame("addon click focuses the input")?;
    Ok(())
}
static CHECK: gui::SvgIcon = gui::SvgIcon::new("tabler/check", include_str!("../../../assets/icons/tabler/check.svg"));
static COPY: gui::SvgIcon = gui::SvgIcon::new("tabler/copy", include_str!("../../../assets/icons/tabler/copy.svg"));
static INFO_CIRCLE: gui::SvgIcon = gui::SvgIcon::new(
    "tabler/info-circle",
    include_str!("../../../assets/icons/tabler/info-circle.svg"),
);
static STAR: gui::SvgIcon = gui::SvgIcon::new("tabler/star", include_str!("icons/star.svg"));
static REFRESH: gui::SvgIcon = gui::SvgIcon::new("tabler/refresh", include_str!("icons/refresh.svg"));
static BRAND_JAVASCRIPT: gui::SvgIcon =
    gui::SvgIcon::new("tabler/brand-javascript", include_str!("icons/brand-javascript.svg"));
static CORNER_DOWN_LEFT: gui::SvgIcon =
    gui::SvgIcon::new("tabler/corner-down-left", include_str!("icons/corner-down-left.svg"));
