//! Lock screen notification gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [example(
                "Notification stack",
                lock_screen_notification(
                    LockScreenNotificationProps::default()
                        .date("Thursday, October 29".into())
                        .notifications(vec![
                            LockScreenNotificationData {
                                id: "build".into(),
                                app: "Build assistant".into(),
                                body: "All checks passed on the current release.".into(),
                                time: "now".into(),
                                actions: vec![NotificationAction {
                                    label: "Review".into(),
                                    on_select: Some(gui::Callback::new(|()| {})),
                                }],
                                ..LockScreenNotificationData::default()
                            },
                            LockScreenNotificationData {
                                id: "review".into(),
                                app: "Review".into(),
                                status: NotificationStatus::Attention,
                                body: "The release notes need a second reader.".into(),
                                time: "2m ago".into(),
                                ..LockScreenNotificationData::default()
                            },
                        ]),
                ),
            )]
        };
        page_frame("Lock screen notification", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "lock-notification-stack")?;
    s.frame("expanded")?;
    Ok(())
}
