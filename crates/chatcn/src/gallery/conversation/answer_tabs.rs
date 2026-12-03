//! Answer tabs: a pour over question whose steps tick, sources and images arrive, then the answer streams with
//! citations; then every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, clock, div};

use super::stack;
use crate::agents::Source;
use crate::conversation::{AnswerImage, AnswerStatus, AnswerStep, AnswerStepStatus, AnswerTab, answer_tabs};
use crate::gallery::{example, page_frame};

const ANSWER: &str = "Start at **1:16**, 15 g of coffee to 240 g of water, and adjust by taste rather than by \
                      recipe [1] [2].\n\n- **Ratio sets strength.** Going from 1:16 to 1:15 makes the cup heavier; \
                      1:17 makes it lighter and closer to tea [2].\n- **Grind sets extraction.** Finer grounds slow \
                      the drawdown and pull more out of the coffee [3] [4].";

fn sources() -> Vec<Source> {
    [
        (
            "kettleandscale.com",
            "The V60 method, step by step",
            "Start every new bag at 1:16 and move half a step at a time.",
        ),
        (
            "theroastersnotebook.com",
            "Brew ratios explained without the jargon",
            "Ratio is a strength dial.",
        ),
        (
            "extractionmath.com",
            "Grind size, flow rate and what ends up in the cup",
            "Smaller particles slow the flow.",
        ),
        (
            "homebarista-notes.net",
            "Sour or bitter? A troubleshooting table",
            "Sour points to under extraction.",
        ),
    ]
    .into_iter()
    .map(|(d, t, s)| {
        Source::new(format!("https://{d}/"))
            .title(Some(t.to_owned()))
            .snippet(Some(s.to_owned()))
    })
    .collect()
}

fn images(n: usize) -> Vec<AnswerImage> {
    [
        "Bloom on a V60",
        "Pouring in circles",
        "Drawdown",
        "Grind sizes side by side",
        "Scale and kettle",
        "Spent bed",
    ]
    .into_iter()
    .take(n)
    .map(|a| AnswerImage::new(a).url(Some("https://kettleandscale.com/".to_owned())))
    .collect()
}

fn steps(at: usize) -> Vec<AnswerStep> {
    let all = [
        (
            "search",
            "Searched for V60 ratios and pour over grind size",
            "Two searches, 23 results",
            820,
        ),
        (
            "read",
            "Read 4 sources",
            "Three brewing guides and a troubleshooting note",
            1_400,
        ),
        ("compare", "Compare the recommended ratios", "", 300),
    ];
    all.iter()
        .enumerate()
        .map(|(i, (id, label, detail, ms))| {
            let status = match i.cmp(&at) {
                std::cmp::Ordering::Less => AnswerStepStatus::Done,
                std::cmp::Ordering::Equal => AnswerStepStatus::Running,
                std::cmp::Ordering::Greater => AnswerStepStatus::Pending,
            };
            AnswerStep::new(*id, *label)
                .detail((!detail.is_empty()).then(|| (*detail).to_owned()))
                .status(status)
                .duration_ms((status == AnswerStepStatus::Done).then_some(*ms))
        })
        .collect()
}

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(8.0)
        .width(460.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        // The demo's clock: steps tick, sources and images land, then the answer streams.
        let t = Signal::new(0_usize);
        for i in 1..=12_usize {
            let ms = u64::try_from(i).unwrap_or(0).saturating_mul(250);
            let _t = clock::after(Duration::from_millis(ms), move || t.set(i));
        }
        let demo = answer_tabs(move || {
            let n = t.get().saturating_sub(6);
            let words: Vec<&str> = ANSWER.split(' ').collect();
            let take = (n.saturating_mul(words.len()) / 6).min(words.len());
            words.get(..take).map(|w| w.join(" ")).unwrap_or_default()
        })
        .query("What ratio should I use for a V60, and why does grind size matter so much?".to_owned())
        .status(move || match t.get() {
            0..=5 => AnswerStatus::Pending,
            6..=11 => AnswerStatus::Streaming,
            _ => AnswerStatus::Done,
        })
        .sources(move || sources().into_iter().take(t.get().min(4)).collect::<Vec<_>>())
        .images(move || images(t.get().saturating_sub(1).min(6)))
        .steps(move || steps((t.get() / 3).min(3)));
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(40.0)
            .child(labelled(
                "Sources open",
                answer_tabs(ANSWER.to_owned())
                    .sources(sources())
                    .images(images(6))
                    .steps(steps(3))
                    .default_value(AnswerTab::Sources),
            ))
            .child(labelled(
                "Searching, steps open",
                answer_tabs(String::new())
                    .status(AnswerStatus::Pending)
                    .sources(sources().into_iter().take(2).collect::<Vec<_>>())
                    .images(Vec::new())
                    .steps(steps(1))
                    .default_value(AnswerTab::Steps),
            ))
            .child(labelled(
                "Stopped partway",
                answer_tabs("Start at **1:16**, 15 g of coffee to 240 g of water [1] [2].".to_owned())
                    .status(AnswerStatus::Error)
                    .error("The connection dropped after 2 of 6 sources. Retry to search again.".to_owned())
                    .on_retry(|| {})
                    .sources(sources().into_iter().take(2).collect::<Vec<_>>())
                    .steps(steps(2).into_iter().take(2).collect::<Vec<_>>()),
            ))
            .child(labelled(
                "No images came back",
                answer_tabs(ANSWER.to_owned())
                    .sources(sources())
                    .images(Vec::new())
                    .default_value(AnswerTab::Images),
            ))
            .child(labelled(
                "Capped height",
                answer_tabs(ANSWER.to_owned())
                    .sources(sources())
                    .images(images(6))
                    .steps(steps(3))
                    .max_height(160.0),
            ))
            .child(labelled(
                "Loading",
                answer_tabs(String::new()).loading(true).sources(Vec::new()),
            ));
        page_frame(
            "Answer tabs",
            "One response with Answer, Sources, Images and Steps tabs, counts that fill in while it streams, and \
             citations that open their source.",
            [
                example("Pour over", div().width(640.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// The search, the streamed answer, then the Sources tab.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("searching")?;
    s.wait(Duration::from_millis(3_200));
    s.frame("answered")?;
    crate::gallery::click_named(s, "answer-tab")?;
    s.wait(Duration::from_millis(250));
    s.frame("answer")?;
    Ok(())
}
