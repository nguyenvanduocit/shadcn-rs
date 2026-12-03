//! Compare responses: two changelog drafts written side by side, one picked by key, and every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, div};

use super::stack;
use crate::conversation::{Candidate, CandidateStatus, Choice, compare_responses};
use crate::gallery::{example, page_frame};
use crate::stream::{self, ChatcnStream, StreamStatus};
use crate::theme::use_chatcn;

const A: &str = "**Exports now run in the background**\n\nExports over 50,000 rows no longer time out. They run in \
                 the background, and we email you a link when the file is ready, usually within a few minutes. \
                 Smaller exports still download straight away.\n\nDownload links expire after 7 days.";
const B: &str = "**Large exports, without the timeouts**\n\n- Exports of up to 2 million rows now finish reliably. \
                 Anything over 50,000 rows runs in the background.\n- We email you a download link when the file \
                 is ready, usually within 5 minutes.\n- Smaller exports download straight away, as before.\n\nLinks \
                 expire after 7 days. Scheduled reports are unchanged.";

/// A candidate from a playing stream: its assistant text and whether it still writes.
fn from_stream(id: &'static str, s: ChatcnStream) -> Candidate {
    let text = s.with_messages(|m| m.last().map(crate::ChatcnMessage::text).unwrap_or_default());
    let status = match s.status() {
        StreamStatus::Streaming | StreamStatus::Submitted => CandidateStatus::Streaming,
        StreamStatus::Error => CandidateStatus::Error,
        StreamStatus::Ready => CandidateStatus::Done,
    };
    Candidate::new(id, text).status(status)
}

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(8.0)
        .min_width(0.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let a = ChatcnStream::play(stream::script().assistant().text(A).build());
        let b = ChatcnStream::play(
            stream::script()
                .wait(Duration::from_millis(400))
                .assistant()
                .text(B)
                .build(),
        );
        let question = div()
            .align_self(Align::End)
            .max_width(600.0)
            .padding_x(16.0)
            .padding_y(10.0)
            .radius(move || c.get().radius.xl)
            .background(move || c.get().fill)
            .text_size(14.0)
            .child(gui::text(
                "Write the changelog entry for the new export limits. Keep it short, most of our customers are \
                 finance teams.",
            ));
        let demo = stack(24.0)
            .width(768.0)
            .child(question)
            .child(compare_responses(move || [from_stream("a", a), from_stream("b", b)]));
        let streaming = |id: &str, text: &str| Candidate::new(id, text).status(CandidateStatus::Streaming);
        let states = stack(48.0)
            .width(pct(100.0))
            .child(labelled(
                "Both still writing",
                compare_responses([
                    streaming(
                        "a",
                        "**Exports now run in the background**\n\nExports over 50,000 rows no longer",
                    ),
                    streaming("b", ""),
                ]),
            ))
            .child(labelled(
                "One failed",
                compare_responses([
                    Candidate::new("a", A),
                    Candidate::new(
                        "b",
                        "**Large exports, without the timeouts**\n\n- Exports of up to 2 million rows",
                    )
                    .status(CandidateStatus::Error)
                    .error(Some(
                        "The model hit its output limit. Retry, or keep response 1.".to_owned(),
                    )),
                ])
                .on_retry(|_| {}),
            ))
            .child(
                div()
                    .display(Display::Grid)
                    .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
                    .column_gap(40.0)
                    .child(labelled(
                        "Rated about the same",
                        compare_responses([Candidate::new("a", A), Candidate::new("b", B)])
                            .default_choice(Some(Choice::Tie)),
                    ))
                    .child(labelled(
                        "Narrow column, stacked behind a toggle",
                        div()
                            .width(380.0)
                            .child(compare_responses([Candidate::new("a", A), Candidate::new("b", B)])),
                    )),
            );
        page_frame(
            "Compare responses",
            "Two answers written side by side; prefer one with 1 or 2, call it a tie or skip, and the kept answer \
             settles into the thread.",
            [example("Changelog drafts", demo), example("States", states)],
        )
    })
    .into_element()
}

/// Both writing, both done, then response 2 picked by key.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("writing")?;
    s.wait(Duration::from_secs(12));
    s.frame("done")?;
    crate::gallery::click_named(s, "compare-responses-scroll")?;
    s.type_text("2");
    s.wait(Duration::from_millis(400));
    s.frame("kept")?;
    Ok(())
}
