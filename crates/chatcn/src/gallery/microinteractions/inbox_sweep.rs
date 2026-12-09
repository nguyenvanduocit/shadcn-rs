//! Gallery for inbox sweep.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{InboxSweepItem, InboxSweepProps, inbox_sweep};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("inbox-sweep")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Inbox sweep",
            "",
            [example(
                "Inbox sweep",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let items = gui::Signal::new(vec![
                            InboxSweepItem::new("sync", "Sync inventory"),
                            InboxSweepItem::new("test", "Run production checks"),
                        ]);
                        let approved = gui::Signal::new(0_u64);
                        inbox_sweep(move || {
                            InboxSweepProps::default()
                                .items(items.get())
                                .approved_today(approved.get())
                                .on_approve(move |id| {
                                    items.update(|v| v.retain(|item| item.id != id));
                                    approved.update(|n| *n = n.saturating_add(1));
                                })
                        })
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "inbox-sweep-approve")?;
    s.wait(Duration::from_millis(580));
    s.settle()?;
    crate::gallery::click_named(s, "inbox-sweep-approve")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
