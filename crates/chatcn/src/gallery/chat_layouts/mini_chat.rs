//! Mini chat: floating over a shipment page, answered in another corner, shrunk to a pill, and a failed answer.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::{answer, failing, host, stack, stream_of};
use crate::chat_layouts::{LayoutPlacement, MiniChatCorner, mini_chat};
use crate::gallery::{example, page_frame};
use crate::stream::ChatcnStream;

const QUESTION: &str = "When does RTM-4471 clear customs?";
const REPLY: &str = "A day after the corrected invoice is accepted. If it goes in today, it clears tomorrow and \
                     arrives in Gda\u{144}sk on Saturday.";

/// A mini chat over the host, on `stream`.
fn demo(stream: ChatcnStream, corner: MiniChatCorner, collapsed: bool) -> gui::Div {
    host(400.0).child(
        mini_chat()
            .title("Harbourline assistant")
            .placement(LayoutPlacement::Contained)
            .default_corner(corner)
            .default_collapsed(collapsed)
            .messages(move || stream.messages())
            .status(move || stream.status())
            .error(move || stream.error())
            .on_send(move |_| stream.start())
            .on_stop(move || stream.stop())
            .on_retry(move || stream.start())
            .on_close(|| {}),
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let empty = stream_of(answer(QUESTION, REPLY), false);
        let answered = stream_of(answer(QUESTION, REPLY), true);
        let pill = stream_of(answer(QUESTION, REPLY), true);
        let failed = stream_of(
            failing(
                QUESTION,
                "The assistant could not reach the shipment service. Try again in a moment.",
            ),
            true,
        );
        page_frame(
            "Mini chat",
            "A picture in picture chat over the app: drag it to a corner, move it from the keyboard, or shrink it to \
             a pill that follows the answer.",
            [
                example(
                    "Empty, in the default corner",
                    demo(empty, MiniChatCorner::BottomEnd, false),
                ),
                example(
                    "Answered, in the top start corner",
                    demo(answered, MiniChatCorner::TopStart, false),
                ),
                example("A pill following the answer", demo(pill, MiniChatCorner::TopEnd, true)),
                example(
                    "The answer failed",
                    stack(0.0).child(demo(failed, MiniChatCorner::BottomEnd, false)),
                ),
            ],
        )
    })
    .into_element()
}

/// The states, then the answers arrive.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    s.wait(Duration::from_secs(3));
    s.frame("answered")?;
    Ok(())
}
