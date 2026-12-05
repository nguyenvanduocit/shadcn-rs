//! The agent shopping in its browser while you watch, with take over and hand back, and the frame's states.

use std::time::Duration;

use gui::clock;
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::{labelled, shop_page};
use crate::computer_use::{
    ActionKind, AgentBrowserFrameProps, AgentCursorProps, BrowserMode, BrowserTab, CursorAction, PageLoad, Screen,
    agent_browser_frame, agent_cursor,
};
use crate::gallery::{click_named, example, page_frame};

fn tabs() -> Vec<BrowserTab> {
    vec![
        BrowserTab::new("shop", "Ridge Runner 2 · Northtrail"),
        BrowserTab::new("orders", "Order history"),
    ]
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        let mode = Signal::new(BrowserMode::Agent);
        let url = Signal::new("https://northtrail.example/".to_owned());
        clock::after(Duration::from_millis(600), move || {
            url.set("https://northtrail.example/search?q=ridge+runner".to_owned());
        });
        clock::after(Duration::from_millis(2_400), move || {
            url.set("https://northtrail.example/p/ridge-runner-2".to_owned());
        });
        let screen = Screen::new(|| {
            div()
                .position(Position::Relative)
                .size(pct(100.0))
                .child(shop_page())
                .child(agent_cursor(
                    AgentCursorProps::default()
                        .at(0.45, 0.08)
                        .action(Some(CursorAction::new(ActionKind::Type, "Type ridge runner"))),
                ))
                .into_element()
        });
        let still = Screen::new(|| shop_page().into_element());
        let state = move |m: BrowserMode| {
            let still = still.clone();
            agent_browser_frame(
                AgentBrowserFrameProps::default()
                    .mode(m)
                    .url("https://app.ledgerly.example/login?next=%2Fexpenses".to_owned())
                    .screen(Some(still))
                    .paused_reason(Some(
                        "Sign in to Ledgerly so the agent can file the receipt.".to_owned(),
                    ))
                    .error_text(Some(
                        "The remote browser stopped answering after a long idle stretch on the expenses page."
                            .to_owned(),
                    ))
                    .loading(if m == BrowserMode::Connecting {
                        PageLoad::Indeterminate
                    } else {
                        PageLoad::Done
                    }),
            )
        };
        page_frame(
            "Agent browser frame",
            "A small browser the agent drives while you watch. Take over, then hand back.",
            [
                example(
                    "The agent shops",
                    div().max_width(Length::Px(760.0)).child(agent_browser_frame(move || {
                        AgentBrowserFrameProps::default()
                            .mode(mode.get())
                            .url(url.get())
                            .tabs(tabs())
                            .active_tab(Some("shop".to_owned()))
                            .screen(Some(screen.clone()))
                            .on_take_over(move || mode.set(BrowserMode::User))
                            .on_hand_back(move || mode.set(BrowserMode::Agent))
                    })),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Grid)
                        .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                        .gap(16.0)
                        .child(labelled("Connecting", state(BrowserMode::Connecting)))
                        .child(labelled("Waiting for you", state(BrowserMode::Paused)))
                        .child(labelled("You are driving", state(BrowserMode::User)))
                        .child(labelled("Disconnected", state(BrowserMode::Error)))
                        .child(labelled("Ended", state(BrowserMode::Ended))),
                ),
            ],
        )
    })
    .into_element()
}

/// Watch an address type itself, take over, hand back.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(900));
    s.frame("typing")?;
    click_named(s, "agent-browser-frame-take-over")?;
    s.frame("you drive")?;
    click_named(s, "agent-browser-frame-hand-back")?;
    s.frame("handed back")?;
    Ok(())
}
