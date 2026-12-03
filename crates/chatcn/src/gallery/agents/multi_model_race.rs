//! Multi-model race: four models on one question, three finished in places and one still streaming; then
//! everyone waiting, and a failed lane beside a long name.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::agents::{MultiModelRaceProps, RaceLane, RaceStatus, multi_model_race};
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};

const ANSWER: &str = "On Sundays the last ferry leaves at 22:15 and does not wait.";

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Sonnet 3rd, Haiku 1st, Llama streaming, GPT 2nd.
pub fn lanes() -> Vec<RaceLane> {
    let done = |id: &str, model: &str, detail: &str, tokens, elapsed, first| {
        RaceLane::new(id, model)
            .detail(Some(detail.to_owned()))
            .status(RaceStatus::Done)
            .tokens(tokens)
            .elapsed(ms(elapsed))
            .first_token(Some(ms(first)))
            .text(ANSWER.to_owned())
    };
    vec![
        done("sonnet", "Claude Sonnet 5.5", "reasoning low", 160, 3_000, 400),
        done("haiku", "Claude Haiku 5.5", "default", 148, 1_500, 200),
        RaceLane::new("llama", "Llama 4 Maverick")
            .detail(Some("self hosted".to_owned()))
            .status(RaceStatus::Streaming)
            .tokens(150)
            .elapsed(ms(4_600))
            .first_token(Some(ms(900)))
            .text("On Sundays the last ferry leaves at".to_owned()),
        done("gpt", "GPT-6.1 Sol", "eu region", 155, 2_400, 600),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let picked: Signal<Option<String>> = Signal::new(None);
        let live = stack(672.0, 0.0).child(multi_model_race(move || {
            MultiModelRaceProps::new(lanes())
                .selected_id(picked.get())
                .on_select(move |id| picked.set(Some(id)))
        }));
        let waiting = lanes()
            .into_iter()
            .map(|l| RaceLane::new(l.id, l.model).detail(l.detail))
            .collect();
        let mixed = vec![
            RaceLane::new("a", "Claude Haiku 5.5")
                .status(RaceStatus::Done)
                .tokens(148)
                .elapsed(ms(1_500))
                .text(ANSWER.to_owned()),
            RaceLane::new(
                "b",
                "A self-hosted fine-tune with a very long model name for the ferry desk",
            )
            .status(RaceStatus::Failed("Rate limited, retry in 20 s".to_owned()))
            .elapsed(ms(800)),
            RaceLane::new("c", "GPT-6.1 Sol")
                .status(RaceStatus::Streaming)
                .tokens(60)
                .elapsed(ms(1_900))
                .text("On Sundays".to_owned()),
        ];
        let states = stack(672.0, 32.0)
            .child(multi_model_race(MultiModelRaceProps::new(waiting)))
            .child(multi_model_race(MultiModelRaceProps::new(mixed)));
        page_frame(
            "Multi-model race",
            "One prompt to several models: tracks grow as tokens arrive, places come from finish times.",
            [example("Multi-model race", live), example("States", states)],
        )
    })
    .into_element()
}

/// Pick the first lane's answer.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "multi-model-race-pick")?;
    s.frame("picked")?;
    Ok(())
}
