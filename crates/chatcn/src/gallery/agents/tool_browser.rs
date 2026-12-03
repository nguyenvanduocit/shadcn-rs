//! Browser tool: a session that steps through a settings page with the cursor gliding to each click, and every
//! state from streaming to denied.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::agents::{
    BrowserScreen, BrowserStep, BrowserStepStatus, BrowserView, ToolBrowserProps, ToolCallVariant, tool_browser,
};
use crate::contract::{Approval, Decision, ToolDisplayState};
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};
use crate::theme::use_chatcn;

const SITE: &str = "https://preview-482.palletapp.dev/harbor-goods";

/// A settings page drawn in the screenshot's box.
fn page() -> BrowserView {
    BrowserView::new(|| {
        let c = use_chatcn();
        let line = move |w: f32| {
            div()
                .height(6.0)
                .width(w)
                .radius(2.0)
                .background(move || c.get().fill_active)
        };
        div()
            .width(Length::Fraction(1.0))
            .height(Length::Fraction(1.0))
            .display(Display::Flex)
            .background(move || c.get().bg)
            .child(
                div()
                    .width(48.0)
                    .padding(8.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .background(move || c.get().surface)
                    .children([line(28.0), line(22.0), line(30.0), line(18.0)]),
            )
            .child(
                div()
                    .flex_grow(1.0)
                    .padding(10.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(10.0)
                    .child(line(60.0))
                    .child(
                        div()
                            .display(Display::Flex)
                            .gap(8.0)
                            .children([line(24.0), line(24.0), line(24.0)]),
                    )
                    .children((0..3).map(|_| {
                        div()
                            .height(10.0)
                            .width(120.0)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .radius(2.0)
                    })),
            )
    })
}

fn plan() -> Vec<BrowserStep> {
    vec![
        BrowserStep::navigate(SITE),
        BrowserStep::click("Settings").at(0.09, 0.49),
        BrowserStep::click("Billing").at(0.4, 0.22),
        BrowserStep::scroll("down", Some("Invoices".to_owned())),
        BrowserStep::click("Download on Oct 2026").at(0.62, 0.8),
    ]
}

fn live() -> gui::Div {
    let at = Signal::new(1_usize);
    let view = page();
    for n in 2..=5_u64 {
        let _ = gui::clock::after(
            Duration::from_millis(n.saturating_sub(1).saturating_mul(1_500)),
            move || {
                at.set(usize::try_from(n).unwrap_or(5));
            },
        );
    }
    div().width(672.0).child(tool_browser(move || {
        let i = at.get();
        let steps = plan()
            .into_iter()
            .enumerate()
            .map(|(k, s)| {
                let status = if k < i.saturating_sub(1) || i >= 5 {
                    BrowserStepStatus::Done
                } else if k.saturating_add(1) == i {
                    BrowserStepStatus::Running
                } else {
                    BrowserStepStatus::Pending
                };
                s.status(Some(status))
            })
            .collect();
        let state = if i >= 5 {
            ToolDisplayState::OutputAvailable
        } else {
            ToolDisplayState::InputAvailable
        };
        ToolBrowserProps::new(steps, state)
            .url(Some(format!("{SITE}/settings")))
            .page_title(Some("Settings · Pallet".to_owned()))
            .screenshot(Some(BrowserScreen::View(view.clone())))
            .duration((i >= 5).then(|| Duration::from_millis(8_400)))
    }))
}

fn states() -> gui::Div {
    let login = "https://preview-482.palletapp.dev/login";
    let early = vec![BrowserStep::navigate(login), BrowserStep::click("Email")];
    let typed = vec![
        BrowserStep::navigate(login),
        BrowserStep::click("Email").at(0.5, 0.3),
        BrowserStep::type_into("Email", "dev@harborgoods.co"),
        BrowserStep::type_into("Password", "hunter22").secret(true),
        BrowserStep::press("Enter"),
    ];
    let billing = format!("{SITE}/settings/billing");
    stack(672.0, 8.0)
        .child(tool_browser(ToolBrowserProps::new(
            early,
            ToolDisplayState::InputStreaming,
        )))
        .child(tool_browser(
            ToolBrowserProps::new(typed, ToolDisplayState::InputAvailable)
                .screenshot(Some(BrowserScreen::View(page()))),
        ))
        .child(tool_browser(
            ToolBrowserProps::new(
                vec![BrowserStep::navigate(&billing), BrowserStep::click("Upgrade plan")],
                ToolDisplayState::ApprovalRequested,
            )
            .approval(Some(Approval::new("upgrade").reason(
                "Upgrading charges the card ending 4242 today. The plan limit blocks the deploy you asked me to fix.",
            )))
            .on_approve(|_, _| ())
            .on_deny(|_, _| ()),
        ))
        .child(tool_browser(
            ToolBrowserProps::new(
                vec![
                    BrowserStep::navigate(&billing),
                    BrowserStep::click("Invoices"),
                    BrowserStep::click("Download"),
                ],
                ToolDisplayState::OutputAvailable,
            )
            .duration(Some(Duration::from_millis(8_400))),
        ))
        .child(tool_browser(
            ToolBrowserProps::new(
                vec![
                    BrowserStep::navigate("https://preview-482.palletapp.dev/checkout"),
                    BrowserStep::wait_for("#payment-form"),
                ],
                ToolDisplayState::OutputError,
            )
            .error_text(Some(
                "Timed out after 30 s waiting for #payment-form. The checkout route returned a blank page; check \
                 that the preview deploy finished, then retry."
                    .to_owned(),
            ))
            .on_retry(|| ()),
        ))
        .child(tool_browser(
            ToolBrowserProps::new(
                vec![BrowserStep::navigate(format!("{SITE}/settings"))],
                ToolDisplayState::OutputDenied,
            )
            .decision(Some(Decision::deny(None)))
            .variant(ToolCallVariant::Inline),
        ))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Browser tool",
            "A browser agent at work: the steps it takes, the running one live, and the page with the cursor where it \
             last acted.",
            [example("Browser session", live()), example("Every state", states())],
        )
    })
    .into_element()
}

/// The session steps on; the thumbnail opens full size.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("clicking settings")?;
    s.wait(Duration::from_millis(1_600));
    s.frame("clicking billing")?;
    click_named(s, "tool-browser-thumb")?;
    s.frame("full size")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.settle()?;
    s.wait(Duration::from_secs(5));
    s.frame("done")?;
    Ok(())
}
