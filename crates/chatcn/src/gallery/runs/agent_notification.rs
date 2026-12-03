//! Agent notification: buttons raise needs-input, done and failed notices that stack in the corner, fan out on
//! hover and swipe away; then the four kinds as static cards.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use crate::gallery::{click_named, example, page_frame};
use crate::runs::{
    AgentNotice, AgentNoticeKind as K, AgentNotificationsProps, AgentNotifier, NoticeAction, agent_notification,
};

/// The demo's notices.
#[must_use]
pub fn notices() -> [AgentNotice; 4] {
    [
        AgentNotice::new(K::NeedsInput, "Needs your input")
            .description(Some(
                "Upgrade to Next.js 16.4 wants to delete src/middleware.ts.".to_owned(),
            ))
            .run(Some("tallyline/web \u{b7} chore/next-16-4".to_owned()))
            .action(Some(NoticeAction::new("Review", || {}))),
        AgentNotice::new(K::Done, "Agent finished: 3 files changed")
            .description(Some(
                "Fix flaky checkout test. The test passed 20 of 20 runs.".to_owned(),
            ))
            .action(Some(NoticeAction::new("View diff", || {}))),
        AgentNotice::new(K::Failed, "Run failed")
            .description(Some(
                "Migrate auth to the new session store. Redis refused the connection; check REDIS_URL, then retry."
                    .to_owned(),
            ))
            .action(Some(NoticeAction::new("Retry", || {}))),
        AgentNotice::new(K::Info, "Run moved to the cloud").description(Some(
            "Research vector databases keeps going after you close this laptop.".to_owned(),
        )),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let notifier = AgentNotifier::new(AgentNotificationsProps::default());
        let [needs, done, failed, _] = notices();
        let raise = move |name: &'static str, label: &'static str, notice: AgentNotice| {
            shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                .named(name)
                .child(text(label))
                .on_click(move |_| {
                    let _ = notifier.notify(notice.clone());
                })
        };
        let buttons = div()
            .display(Display::Flex)
            .gap(8.0)
            .child(raise("notify-needs-input", "Needs input", needs))
            .child(raise("notify-done", "Done", done))
            .child(raise("notify-failed", "Failed", failed));
        let kinds = notices().into_iter().fold(
            div()
                .width(384.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(10.0),
            |col, n| col.child(agent_notification(n)),
        );
        div()
            .child(page_frame(
                "Agent notification",
                "Toasts for needs your input, done and failed that stack, fan out on hover and swipe away.",
                [example("Notifications", buttons), example("Kinds", kinds)],
            ))
            .child(notifier.viewport())
    })
    .into_element()
}

/// Raise three notices; done leaves after six seconds.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    click_named(s, "notify-needs-input")?;
    click_named(s, "notify-done")?;
    click_named(s, "notify-failed")?;
    s.wait(Duration::from_millis(500));
    s.frame("stacked")?;
    s.wait(Duration::from_millis(6_000));
    s.frame("done left")?;
    Ok(())
}
