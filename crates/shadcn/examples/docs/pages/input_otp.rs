use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, Signal, div};
use shadcn::{
    ButtonSize, ButtonVariant, FieldOrientation, OtpPattern, button, field, field_description, field_label, input_otp,
    input_otp_group, input_otp_separator, input_otp_slot,
};

use crate::{Render, Shot, demo, page};

fn slots(range: std::ops::Range<usize>) -> shadcn::CodeGroup<primitives::input_otp::Otp> {
    input_otp_group(range.map(input_otp_slot))
}

pub fn render() -> Render {
    let controlled = Signal::labeled("otp", String::new());
    let form = Signal::labeled("otp form", String::new());
    let submitted = Signal::labeled("submitted", false);
    let form_error = move || {
        (submitted.get() && form.with(|v| v.chars().count() < 6))
            .then_some("Your one-time password must be 6 characters.")
    };
    let submit = submitted;
    page(
        "Input OTP",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(demo(
                "InputOTPDemo.vue",
                input_otp().default_value("123456").child(slots(0..6)),
            ))
            .child(demo(
                "InputOTPSeparatorDemo.vue",
                input_otp()
                    .child(slots(0..2))
                    .child(input_otp_separator())
                    .child(slots(2..4))
                    .child(input_otp_separator())
                    .child(slots(4..6)),
            ))
            .child(demo(
                "InputOTPControlledDemo.vue",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .child(input_otp().model(controlled).child(slots(0..6)))
                    .child(
                        gui::text_bound(move || {
                            let entered = controlled.get();
                            if entered.is_empty() {
                                "Enter your one-time password.".to_owned()
                            } else {
                                format!("You entered: {entered}")
                            }
                        })
                        .text_size(14.0)
                        .line_height(20.0)
                        .text_align(TextAlign::Center),
                    ),
            ))
            .child(demo(
                "InputOTPPatternDemo.vue",
                field(FieldOrientation::Vertical, false)
                    .width(Length::FitContent)
                    .child(field_label("Digits Only"))
                    .child(input_otp().pattern(OtpPattern::Digits).child(slots(0..6))),
            ))
            .child(demo(
                "InputOTPFormDemo.vue",
                shadcn::card(|card| {
                    const SLOT_WIDTH: f32 = 44.0;
                    let group = |range: std::ops::Range<usize>| {
                        input_otp_group(range.map(|i| {
                            input_otp_slot(i)
                                .height(48.0)
                                .width(SLOT_WIDTH)
                                .text_size(20.0)
                                .invalid(move || form_error().is_some())
                        }))
                    };
                    card.width(Length::FitContent)
                        .max_width(448.0)
                        .margin_x(Length::Auto)
                        .header(|header| {
                            header.title("Verify your login").description(
                                "Enter the verification code we sent to your email address: m@example.com.",
                            )
                        })
                        .content(|content| {
                            content.child(
                                field(FieldOrientation::Vertical, move || form_error().is_some())
                                    .child(
                                        div()
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .justify_content(Justify::Between)
                                            .child(field_label("Verification code"))
                                            .child(
                                                button(ButtonVariant::Outline, ButtonSize::Xs)
                                                    .child(gui::icon(gui::Icon::RefreshCw))
                                                    .child("Resend Code"),
                                            ),
                                    )
                                    .child(
                                        input_otp()
                                            .model(form)
                                            .child(group(0..3))
                                            .child(shadcn::input_otp::CodePart::Separator(
                                                div()
                                                    .named("input-otp-separator")
                                                    .margin_x(8.0)
                                                    .child(gui::icon(gui::Icon::Minus).size(24.0)),
                                            ))
                                            .child(group(3..6)),
                                    )
                                    .child(
                                        field_description("").link("I no longer have access to this email address."),
                                    ),
                            )
                        })
                        .footer(|footer| {
                            footer.child(
                                field(FieldOrientation::Vertical, false)
                                    .child(
                                        button(ButtonVariant::Default, ButtonSize::Default)
                                            .width(pct(100.0))
                                            .child("Verify")
                                            .on_click(move |_| submit.set(true)),
                                    )
                                    .child(
                                        gui::text("Having trouble signing in? ")
                                            .span(gui::span("Contact support").underline(true))
                                            .text_size(14.0)
                                            .line_height(20.0)
                                            .text_color(crate::palette_color(
                                                shadcn::theme::ColorRole::MutedForeground,
                                            )),
                                    ),
                            )
                        })
                }),
            )),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let first = s
        .last()
        .nodes
        .iter()
        .find(|n| n.name == Some("input-otp-slot"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE));
    let Some(b) = first else {
        return Err(ScenarioError::TextNotFound("input-otp-slot".to_owned()));
    };
    s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
    s.frame("focused")?;
    s.type_text("12a3");
    s.frame("typed 12a3")?;
    s.press(NamedKey::Backspace, Modifiers::default());
    s.frame("backspace")?;
    s.type_text("34567");
    s.frame("full")?;
    s.click_text("Verify")?;
    s.frame("form invalid")?;
    Ok(())
}

#[cfg(test)]
#[test]
fn intrinsic_flags_otp_form_matches_chrome_width() -> Result<(), ScenarioError> {
    let mut scene = Shot::measuring(
        || {
            let lifted = crate::docs::lift::lift(render());
            let form = lifted
                .demos
                .into_iter()
                .find(|(name, _)| *name == "InputOTPFormDemo.vue")
                .expect("OTP form demo")
                .1;
            crate::gallery_canvas().child(form)
        },
        1280,
        900,
        2.0,
    )?;
    for design in [shadcn::design::MIRA, shadcn::design::NOVA] {
        scene.act("change OTP form style", || shadcn::use_design().set(design));
        scene.settle()?;
        assert_eq!(super::form::verdict_bounds(&scene, "card")?.width, 352.0);
    }
    Ok(())
}
