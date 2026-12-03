//! Computer view: a browser agent signing in to a preview deploy, live with its replay under it; then every state
//! (connecting, live, waiting for you, you in control, disconnected, replay). The screens are plain views drawn at
//! the screen's size, so the same view also makes the thumbnails.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, div, text};

use crate::gallery::{click_named, example, page_frame};
use crate::runs::{
    ComputerAction, ComputerActionKind as K, ComputerFrame, ComputerViewProps, ComputerViewStatus as S, Screen,
    computer_view,
};
use crate::theme::use_chatcn;

/// The deploy's chrome: its mark top left, the build top right, `body` in the middle.
fn page(body: Div) -> Div {
    let c = use_chatcn();
    div()
        .width(pct(100.0))
        .height(pct(100.0))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .padding(20.0)
        .background(move || c.get().bg)
        .text_color(move || c.get().fg)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .text_size(12.0)
                .font_weight(500)
                .child(div().size(12.0).radius(3.0).background(move || c.get().fg))
                .child(text("Pallet"))
                .child(div().flex_grow(1.0))
                .child(
                    text("Preview \u{b7} main@4f2c1a9")
                        .text_size(10.0)
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            div()
                .flex_grow(1.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .child(body),
        )
}

fn field(label: &'static str, value: &'static str, focused: bool) -> Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(text(label).text_size(10.0).text_color(move || c.get().fg_muted))
        .child(
            div()
                .height(28.0)
                .padding_x(8.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .radius(5.0)
                .border(if focused { 2.0 } else { 1.0 })
                .border_color(move || if focused { c.get().fg } else { c.get().border })
                .text_size(11.0)
                .child(text(value)),
        )
}

fn button(label: &'static str, solid: bool) -> Div {
    let c = use_chatcn();
    div()
        .height(28.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(5.0)
        .border(1.0)
        .border_color(move || c.get().border_strong)
        .background(move || solid.then(|| c.get().fg))
        .text_color(move || if solid { c.get().bg } else { c.get().fg })
        .text_size(11.0)
        .font_weight(500)
        .child(text(label))
}

fn card(title: &'static str, lead: &'static str, rows: Vec<Div>) -> Div {
    let c = use_chatcn();
    rows.into_iter().fold(
        div()
            .width(240.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .padding(20.0)
            .radius(8.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .child(text(title).text_size(15.0).font_weight(500))
            .child(text(lead).text_size(10.0).text_color(move || c.get().fg_muted)),
        Div::child,
    )
}

/// The sign-in page, its email typed or not.
#[must_use]
pub fn sign_in_screen(email: &'static str, focused: bool) -> Screen {
    Screen::view(move || {
        page(card(
            "Sign in to Pallet",
            "Use your work email to continue.",
            vec![
                field("Email", email, focused),
                button("Continue", true),
                button("Continue with SSO", false),
            ],
        ))
    })
}

/// The password page.
#[must_use]
pub fn password_screen() -> Screen {
    Screen::view(|| {
        page(card(
            "Enter your password",
            "dev@harborgoods.co",
            vec![field("Password", "Password", true), button("Sign in", true)],
        ))
    })
}

/// A blank page, loading.
#[must_use]
pub fn blank_screen() -> Screen {
    Screen::view(|| page(div()))
}

fn sign_in_frames() -> Vec<ComputerFrame> {
    let at = |ms: u64| Some(Duration::from_millis(ms));
    vec![
        ComputerFrame::new("open", blank_screen())
            .url(Some("preview-482.palletapp.dev/login".to_owned()))
            .action(Some(ComputerAction::new(
                K::Navigate,
                "Open preview-482.palletapp.dev",
                0.5,
                0.08,
            )))
            .at(at(0)),
        ComputerFrame::new("email", sign_in_screen("you@company.com", false))
            .url(Some("preview-482.palletapp.dev/login".to_owned()))
            .action(Some(ComputerAction::new(K::Click, "Click Email", 0.5, 0.47)))
            .at(at(1600)),
        ComputerFrame::new("type", sign_in_screen("dev@harborgoods.co", true))
            .url(Some("preview-482.palletapp.dev/login".to_owned()))
            .action(Some(ComputerAction::new(K::Type, "Type dev@harborgoods.co", 0.5, 0.47)))
            .at(at(3200)),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let demo = div()
            .width(768.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(
                computer_view(ComputerViewProps::new(sign_in_frames(), S::Live))
                    .on_take_over(|| {})
                    .on_hand_back(|| {}),
            )
            .child(
                text("Check that billing loads on the preview deploy and the latest invoice downloads.")
                    .text_size(13.0)
                    .padding_x(4.0)
                    .text_color(move || c.get().fg_muted),
            );
        let last = || sign_in_frames().into_iter().skip(2).collect::<Vec<_>>();
        let password = || {
            vec![
                ComputerFrame::new("password", password_screen())
                    .url(Some("preview-482.palletapp.dev/login/password".to_owned()))
                    .action(Some(ComputerAction::new(K::Wait, "Wait for you to sign in", 0.5, 0.5))),
            ]
        };
        let small = |e: Element| div().width(440.0).child(e);
        let states = div()
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
            .gap(16.0)
            .width(896.0)
            .child(small(
                computer_view(ComputerViewProps::new(Vec::new(), S::Connecting)).into_element(),
            ))
            .child(small(
                computer_view(
                    ComputerViewProps::new(last(), S::Live)
                        .show_scrubber(false)
                        .show_thumbnails(false),
                )
                .on_take_over(|| {})
                .into_element(),
            ))
            .child(small(
                computer_view(
                    ComputerViewProps::new(password(), S::Paused)
                        .paused_reason(Some(
                            "The password is next. Enter it yourself; the agent never sees it.".to_owned(),
                        ))
                        .show_scrubber(false)
                        .show_thumbnails(false),
                )
                .on_take_over(|| {})
                .into_element(),
            ))
            .child(small(
                computer_view(
                    ComputerViewProps::new(password(), S::User)
                        .show_scrubber(false)
                        .show_thumbnails(false),
                )
                .on_hand_back(|| {})
                .into_element(),
            ))
            .child(small(
                computer_view(
                    ComputerViewProps::new(last(), S::Error)
                        .error_text(Some(
                            "Check that the sandbox is still running, then reconnect.".to_owned(),
                        ))
                        .show_scrubber(false)
                        .show_thumbnails(false),
                )
                .on_reconnect(|| {})
                .into_element(),
            ))
            .child(small(
                computer_view(ComputerViewProps::new(last(), S::Ended).show_thumbnails(false)).into_element(),
            ));
        page_frame(
            "Computer view",
            "The agent's screen: a cursor gliding to each action, take over and hand back, and a replay scrubber.",
            [example("Browser agent run", demo), example("Every state", states)],
        )
    })
    .into_element()
}

/// Step back through the replay, then return to live.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("live")?;
    click_named(s, "computer-view-previous")?;
    s.wait(std::time::Duration::from_millis(600));
    s.frame("scrubbed back")?;
    click_named(s, "computer-view-back-to-live")?;
    s.wait(std::time::Duration::from_millis(600));
    s.frame("live again")?;
    Ok(())
}
