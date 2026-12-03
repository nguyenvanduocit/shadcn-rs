//! Message skeleton: the shape of the history while it loads.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::contract::Role;
use crate::conversation::{MessageLayout, MessageSkeletonItem, MessageSkeletonProps, message_skeleton};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Message skeleton",
            "The thread's shape while its history loads, through the real message layout, so nothing moves on swap.",
            [
                example(
                    "Loading history",
                    stack(0.0)
                        .width(620.0)
                        .child(message_skeleton(MessageSkeletonProps::default())),
                ),
                example(
                    "Avatars, starting with the assistant",
                    stack(0.0).width(620.0).child(message_skeleton(
                        MessageSkeletonProps::default()
                            .count(3)
                            .avatar(true)
                            .start_with(Role::Assistant)
                            .seed(7),
                    )),
                ),
                example(
                    "Compact",
                    stack(0.0).width(620.0).child(message_skeleton(
                        MessageSkeletonProps::default().layout(MessageLayout::Compact).seed(3),
                    )),
                ),
                example(
                    "Static, from the thread's shape",
                    stack(0.0).width(620.0).child(message_skeleton(
                        MessageSkeletonProps::default().pulse(false).items(vec![
                            MessageSkeletonItem::new(Role::User).chars(Some(42)),
                            MessageSkeletonItem::new(Role::Assistant).chars(Some(260)),
                        ]),
                    )),
                ),
            ],
        )
    })
    .into_element()
}

/// Before and after the delay.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("held")?;
    s.wait(std::time::Duration::from_millis(400));
    s.frame("shown")?;
    Ok(())
}
