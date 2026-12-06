//! Prompt playground gallery: the returns prompt with one variable still empty, where Run streams a scripted reply
//! and Save as version names it; then a failed run with its fix, a reply stopped halfway, a fresh playground and a
//! locked one.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::evals::{
    PlaygroundMessage, PlaygroundModel, PlaygroundRole, PlaygroundRun, PlaygroundTool, PlaygroundValue,
    PromptPlaygroundProps, RunStatus, prompt_playground,
};
use crate::gallery::{click_named, example, page_frame};

fn models() -> Vec<PlaygroundModel> {
    vec![
        PlaygroundModel::new("large", "Model large")
            .input_price(Some(3.0))
            .output_price(Some(15.0)),
        PlaygroundModel::new("fast", "Model fast")
            .input_price(Some(0.25))
            .output_price(Some(1.25)),
    ]
}

fn returns() -> PlaygroundValue {
    PlaygroundValue::new(
        "large",
        "You handle returns for {{shop}}. The return window is {{return_window}} days. Offer store credit past it.",
    )
    .messages(vec![PlaygroundMessage::new(
        PlaygroundRole::User,
        "I bought a jacket 34 days ago. Can I return it?",
    )])
    .variables(vec![("shop".into(), "Northwind".into())])
    .tools(vec!["lookup_order".into()])
}

fn tools() -> Vec<PlaygroundTool> {
    vec![
        PlaygroundTool::new("lookup_order").description(Some("Find an order by number.".into())),
        PlaygroundTool::new("issue_credit").description(Some("Give store credit.".into())),
    ]
}

const REPLY: &str = "Thanks for asking. Our return window is **30 days**, so this order is just past it. \
We can offer store credit for the full amount instead.";

/// One live playground: Run streams `REPLY` word by word on the clock.
fn live() -> Element {
    let run = Signal::new(PlaygroundRun::default());
    let stream = move || {
        run.set(PlaygroundRun::new(RunStatus::Waiting, ""));
        let words: Vec<String> = REPLY.split_inclusive(' ').map(str::to_owned).collect();
        let n = words.len();
        for (i, _) in words.iter().enumerate() {
            let words = words.clone();
            let at = Duration::from_millis(u64::try_from(i).unwrap_or(0).saturating_mul(40).saturating_add(400));
            let _ = gui::clock::after(at, move || {
                if !run.is_alive() || matches!(run.get_untracked().status, RunStatus::Stopped) {
                    return;
                }
                let text: String = words.iter().take(i.saturating_add(1)).cloned().collect();
                let status = if i.saturating_add(1) == n {
                    RunStatus::Done
                } else {
                    RunStatus::Streaming
                };
                let mut r = PlaygroundRun::new(status, text);
                if status == RunStatus::Done {
                    r = r.usage(Some((64, 31)));
                }
                run.set(r);
            });
        }
    };
    let next = Signal::new(16_u32);
    prompt_playground(move || {
        PromptPlaygroundProps::new(returns(), models())
            .tools(tools())
            .run(run.get())
            .on_run(move |_| stream())
            .on_stop(move |()| run.update(|r| r.status = RunStatus::Stopped))
            .on_save_version(move |_, _| {
                let k = next.get_untracked();
                next.set(k.saturating_add(1));
                Ok(format!("v{k}"))
            })
    })
}

/// The playgrounds.
pub fn render() -> Element {
    let mut filled = returns();
    filled.variables.push(("return_window".into(), "30".into()));
    page_frame(
        "Prompt playground",
        "System prompt, messages, variables, tools and sampling, with Run, Stop and Save as version.",
        [
            example("The returns prompt with one variable still empty", live()),
            example(
                "A failed run with its fix, a reply stopped halfway, a fresh playground and locked",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(prompt_playground(
                        PromptPlaygroundProps::new(filled.clone(), models()).run(
                            PlaygroundRun::new(RunStatus::Error, "").error(Some(
                                "The key has no access to Model large. Pick another model or ask an admin.".into(),
                            )),
                        ),
                    ))
                    .child(prompt_playground(
                        PromptPlaygroundProps::new(filled.clone(), models()).run(PlaygroundRun::new(
                            RunStatus::Stopped,
                            "Thanks for asking. Our return window is",
                        )),
                    ))
                    .child(prompt_playground(PromptPlaygroundProps::new(
                        PlaygroundValue::new("fast", ""),
                        models(),
                    )))
                    .child(prompt_playground(
                        PromptPlaygroundProps::new(filled, models())
                            .run(PlaygroundRun::new(RunStatus::Done, REPLY))
                            .disabled(true),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Run and let the reply stream.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "prompt-playground-run")?;
    s.wait(Duration::from_millis(2_000));
    s.settle()?;
    s.frame("replied")?;
    Ok(())
}
