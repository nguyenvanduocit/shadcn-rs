use gui::prelude::*;
use gui::{Icon, ScenarioError, Shadow, Signal, div, icon, text};
use shadcn::{
    ButtonSize, ButtonVariant, StepOptions, StepPart, StepState, StepperCx, StepperItem, StepperOptions, button,
    stepper, stepper_description, stepper_indicator, stepper_separator, stepper_title, theme,
};

use crate::{Render, Shot, demo, page};

const STEPS: [(usize, &str, &str); 3] = [
    (1, "Your details", "Provide your name and email"),
    (2, "Company details", "A few details about your company"),
    (3, "Invite your team", "Start collaborating with your team"),
];

/// `StepperVertical.vue`'s steps, whose descriptions show in full.
const VERTICAL_STEPS: [(usize, &str, &str); 3] = [
    (
        1,
        "Your details",
        "Provide your name and email address. We will use this information to create your account",
    ),
    (
        2,
        "Company details",
        "A few details about your company will help us personalize your experience",
    ),
    (
        3,
        "Invite your team",
        "Start collaborating with your team by inviting them to join your account. You can skip this step and invite them later",
    ),
];

const DEMO_STEPS: [(usize, &str, &str); 4] = [
    (1, "Address", "Add your address"),
    (2, "Shipping", "Set your preferred"),
    (3, "Payment", "Add any payment"),
    (4, "Checkout", "Confirm your order"),
];

fn line(item: StepperItem) -> gui::Div {
    stepper_separator(item)
        .position(Position::Absolute)
        .left(Length::Fraction(0.5))
        .margin_left(20.0)
        .right(Length::Fraction(-0.5))
        .margin_right(10.0)
        .top(20.0)
        .height(2.0)
        .flex_shrink(0.0)
        .radius(9999.0)
        .background(move || {
            if item.state() == StepState::Completed {
                theme().primary
            } else {
                theme().muted
            }
        })
}

fn round_trigger(item: StepperItem) -> gui::Div {
    button(
        move || {
            if item.state() == StepState::Inactive {
                ButtonVariant::Outline
            } else {
                ButtonVariant::Default
            }
        },
        ButtonSize::Icon,
    )
    .radius(9999.0)
    .flex_shrink(0.0)
    .shadow(move || -> gui::Shadows {
        if item.state() != StepState::Active {
            return Default::default();
        }
        let t = theme();
        [
            Shadow {
                x: 0.0,
                y: 0.0,
                blur: 0.0,
                spread: 4.0,
                color: t.ring,
            },
            Shadow {
                x: 0.0,
                y: 0.0,
                blur: 0.0,
                spread: 2.0,
                color: t.background,
            },
        ]
        .into()
    })
    .child(gui::component::dynamic_view(
        move || item.state(),
        |state| match state {
            StepState::Completed => icon(Icon::Check).size(20.0),
            StepState::Active => icon(Icon::Circle),
            StepState::Inactive => icon(Icon::Dot),
        },
    ))
    .into()
}

fn labels(item: StepperItem, title: &'static str, description: &'static str) -> gui::Div {
    gui::column(|c| {
        c.hug(
            stepper_title(item, title)
                .text_size(16.0)
                .line_height(24.0)
                .text_color(move || (item.state() == StepState::Active).then(|| theme().primary)),
        );
        c.hug(stepper_description(item, description).text_size(14.0).line_height(20.0));
    })
}

pub(super) fn horizontal_item<'s, M>(
    cx: &StepperCx<'s>,
    step: (usize, &'static str, &'static str),
    last: usize,
    options: impl gui::value::IntoValue<StepOptions, M>,
) -> StepPart<'s> {
    let (step, title, description) = step;
    let row = |d: gui::Div| {
        d.position(Position::Relative)
            .display(Display::Flex)
            .width(pct(100.0))
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .gap(8.0)
    };
    cx.item(step, options, row, |parts| {
        let item = parts.item();
        if step != last {
            parts.child(line(item));
        }
        parts.trigger(round_trigger(item));
        parts.child(
            labels(item, title, description)
                .margin_top(20.0)
                .text_align(TextAlign::Center),
        );
    })
}

fn vertical() -> gui::ComponentElement {
    stepper(
        gui::Bind::default_value(1),
        StepperOptions {
            axis: gui::Axis::Vertical,
            ..Default::default()
        },
        |cx| {
            cx.group(VERTICAL_STEPS.map(|(step, title, description)| {
                let row = |d: gui::Div| {
                    d.position(Position::Relative)
                        .width(pct(100.0))
                        .display(Display::Flex)
                        .align_items(Align::Start)
                        .gap(24.0)
                };
                cx.item(step, StepOptions::default(), row, |parts| {
                    let item = parts.item();
                    if step != VERTICAL_STEPS.len() {
                        parts.child(
                            stepper_separator(item)
                                .position(Position::Absolute)
                                .left(gui::px(18.0))
                                .top(gui::px(38.0))
                                .height(Length::Fraction(1.05))
                                .width(2.0)
                                .flex_shrink(0.0)
                                .radius(9999.0)
                                .background(move || {
                                    if item.state() == StepState::Completed {
                                        theme().primary
                                    } else {
                                        theme().muted
                                    }
                                }),
                        );
                    }
                    parts.trigger(round_trigger(item));
                    parts.child(labels(item, title, description).gap(4.0));
                })
            }))
            .margin_x(Length::Auto)
            .width(pct(100.0))
            .max_width(448.0)
            .gap(40.0)
        },
    )
}

pub fn render() -> Render {
    let horizontal = Signal::labeled("stepper step", 1_usize);
    let indicator = Signal::labeled("stepper step", 1_usize);
    Box::new(move || {
        let steps = stepper(horizontal, StepperOptions::default(), |cx| {
            cx.group(STEPS.map(|step| horizontal_item(&cx, step, STEPS.len(), StepOptions::default())))
                .width(pct(100.0))
                .align_items(Align::Start)
        });
        let indicators = stepper(indicator, StepperOptions::default(), |cx| {
            cx.group(DEMO_STEPS.map(|(step, title, description)| {
                let row = |d: gui::Div| {
                    d.position(Position::Relative)
                        .width(pct(100.0))
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .gap(8.0)
                };
                cx.item(step, StepOptions::default(), row, |parts| {
                    let item = parts.item();
                    let mark = match step {
                        1 => icon(Icon::BookUser).into_element(),
                        2 => icon(Icon::Truck).into_element(),
                        3 => icon(Icon::CreditCard).into_element(),
                        _ => text(step.to_string()).into_element(),
                    };
                    let control = div()
                        .named("stepper-trigger")
                        .padding(4.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Center)
                        .text_align(TextAlign::Center)
                        .gap(4.0)
                        .radius(8.0)
                        .child(
                            stepper_indicator(item)
                                .background(move || match item.state() {
                                    StepState::Inactive => theme().muted,
                                    StepState::Active => theme().primary,
                                    StepState::Completed => theme().accent,
                                })
                                .child(mark),
                        );
                    parts.trigger(control);
                    if step != DEMO_STEPS.len() {
                        parts.child(line(item));
                    }
                    parts.child(
                        gui::column(|c| {
                            c.hug(stepper_title(item, title));
                            c.hug(stepper_description(item, description));
                        })
                        .align_items(Align::Center),
                    );
                })
            }))
            .width(640.0)
            .align_items(Align::Start)
        });
        page(
            "Stepper",
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(40.0)
                .child(
                    text(format!("Steps: {} and {}", horizontal.get(), indicator.get()))
                        .text_size(14.0)
                        .line_height(20.0),
                )
                .child(demo("StepperHorizental.vue", steps))
                .child(demo("StepperDemo.vue", indicators))
                .child(demo("StepperVertical.vue", vertical())),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    // Each trigger sits 20px plus half its 36px above its title.
    let (x, y) = s.locate("Invite your team")?;
    s.click(x, y - 50.0);
    s.frame("step 3 unreachable from step 1")?;
    let (x, y) = s.locate("Company details")?;
    s.click(x, y - 50.0);
    s.frame("advanced to step 2")?;
    let (x, y) = s.locate("Invite your team")?;
    s.click(x, y - 50.0);
    s.frame("advanced to step 3")?;
    let (x, y) = s.locate("Shipping")?;
    s.click(x, y - 30.0);
    s.frame("indicators on step 2")?;
    Ok(())
}
