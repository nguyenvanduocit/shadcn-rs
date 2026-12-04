//! Task composer: start a coding task on a repository and branch, in a cloud sandbox, this machine or over SSH, with
//! a model and a number of attempts, then Ask or Code. Then starting, a start that failed, an offline host, no
//! repository connected and a long task.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{
    EnvironmentKind, EnvironmentOption, EnvironmentStatus, TaskComposerProps, TaskMode, TaskRepo, task_composer,
};
use crate::composer::{ModelOption, ModelProvider};
use crate::gallery::{click_named, example, page_frame};

fn repos() -> Vec<TaskRepo> {
    vec![
        TaskRepo::new(
            "ledger",
            "tidewater/harbor-ledger",
            vec![
                "main".to_owned(),
                "agent/retry-clock".to_owned(),
                "release/2.4".to_owned(),
            ],
        )
        .private(true),
        TaskRepo::new("docs", "tidewater/payouts-docs", vec!["main".to_owned()]),
    ]
}

fn places(ssh_offline: bool) -> Vec<EnvironmentOption> {
    vec![
        EnvironmentOption::new("cloud", EnvironmentKind::Cloud, "Cloud sandbox").detail(Some("us-east".to_owned())),
        EnvironmentOption::new("local", EnvironmentKind::Local, "This Mac").detail(Some("~/code".to_owned())),
        EnvironmentOption::new("ssh", EnvironmentKind::Ssh, "build-02")
            .detail(Some("ssh build-02.tidewater.internal".to_owned()))
            .status(if ssh_offline {
                EnvironmentStatus::Offline
            } else {
                EnvironmentStatus::Online
            })
            .status_text(ssh_offline.then(|| "Start the host or check the VPN, then choose it again.".to_owned())),
    ]
}

fn models() -> (Vec<ModelOption>, Vec<ModelProvider>) {
    (
        vec![
            ModelOption::new("sonnet", "Claude Sonnet 5.5", "anthropic"),
            ModelOption::new("haiku", "Claude Haiku 5.5", "anthropic"),
            ModelOption::new("maverick", "Llama 4 Maverick", "meta"),
        ],
        vec![
            ModelProvider::new("anthropic", "Anthropic"),
            ModelProvider::new("meta", "Meta"),
        ],
    )
}

fn base(ssh_offline: bool) -> TaskComposerProps {
    let (m, p) = models();
    TaskComposerProps::new(repos(), places(ssh_offline))
        .models(m)
        .providers(p)
        .placeholder("Describe a task, for example: make the payouts retry test deterministic\u{2026}".to_owned())
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let sent: Signal<Option<TaskMode>> = Signal::new(None);
        let demo = task_composer(move || base(false).submitting(sent.get()))
            .default_attempts(2_u32)
            .on_submit(move |t| sent.set(Some(t.mode)));
        let column = |items: Vec<Element>| {
            items.into_iter().fold(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .width(680.0),
                gui::Div::child,
            )
        };
        let states = column(vec![
            task_composer(base(false).submitting(Some(TaskMode::Code)))
                .default_value("Make the payouts retry test deterministic")
                .into_element(),
            task_composer(base(false).error(Some(
                "The sandbox could not clone harbor-ledger. Reconnect GitHub in Settings, then try again.".to_owned(),
            )))
            .default_value("Add a batch status column")
            .into_element(),
            task_composer(base(true)).default_environment("ssh").into_element(),
            task_composer(
                TaskComposerProps::default()
                    .disabled(true)
                    .disabled_reason(Some("No repository is connected.".to_owned())),
            )
            .disabled_action("Connect GitHub", || {})
            .into_element(),
            task_composer(base(false))
                .default_value(
                    "Split ledger payouts by currency: add a currency column to the ledger schema, group splits by \
                     currency before allocating, keep rounding per currency, and backfill existing rows with USD.",
                )
                .into_element(),
        ]);
        page_frame(
            "Task composer",
            "Where a coding task starts: what to do, the repository and branch, where it runs, the model, then Ask or Code.",
            [
                example("Task composer", div().width(680.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Type a task and run Code.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("empty")?;
    click_named(s, "prompt-input-textarea")?;
    s.type_text("Make the payouts retry test deterministic");
    s.settle()?;
    s.frame("typed")?;
    click_named(s, "task-composer-code")?;
    s.frame("sent")?;
    Ok(())
}
