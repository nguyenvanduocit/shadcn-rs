//! Environment picker: where to run a task. Cloud grows a size control in place and the estimate rolls with the
//! size; then this machine at no cost, an offline SSH host, starting, read only and loading.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{
    EnvironmentKind, EnvironmentOption, EnvironmentPickerProps, EnvironmentSize, EnvironmentStatus, environment_picker,
};
use crate::gallery::{click_named, example, page_frame};

/// The four places the demo offers.
pub(crate) fn options() -> Vec<EnvironmentOption> {
    vec![
        EnvironmentOption::new("local", EnvironmentKind::Local, "This machine")
            .detail(Some("~/code/harbor-ledger".to_owned()))
            .specs(Some("14 cores, 36 GB".to_owned())),
        EnvironmentOption::new("worktree", EnvironmentKind::Worktree, "New worktree")
            .detail(Some("../harbor-ledger-wt-4 on agent/batch-eta".to_owned()))
            .specs(Some("shares this machine".to_owned())),
        EnvironmentOption::new("cloud", EnvironmentKind::Cloud, "Cloud sandbox")
            .detail(Some("us-east".to_owned()))
            .sizes(vec![
                EnvironmentSize::new("2", "2 vCPU", "2 vCPU, 8 GB, 40 GB disk", 12),
                EnvironmentSize::new("4", "4 vCPU", "4 vCPU, 16 GB, 80 GB disk", 24),
                EnvironmentSize::new("8", "8 vCPU", "8 vCPU, 32 GB, 160 GB disk", 48),
                EnvironmentSize::new("gpu", "GPU", "8 vCPU, 1 L4 GPU, 32 GB", 140),
            ]),
        EnvironmentOption::new("ssh", EnvironmentKind::Ssh, "build-02")
            .detail(Some("deploy@build-02.tidewater.internal".to_owned()))
            .specs(Some("32 cores, 128 GB".to_owned()))
            .cents_per_hour(90),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let starting = Signal::new(false);
        let demo = environment_picker(move || EnvironmentPickerProps::new(options()).starting(starting.get()))
            .default_value("cloud")
            .default_size("4")
            .on_start(move |_, _| starting.set(true))
            .on_reconnect(|_| {});
        let offline = {
            let mut all = options();
            if let Some(ssh) = all.last_mut() {
                *ssh = ssh
                    .clone()
                    .status(EnvironmentStatus::Offline)
                    .status_text(Some("Unreachable since 09:12".to_owned()));
            }
            all
        };
        let column = |items: Vec<Element>| {
            items.into_iter().fold(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .width(520.0),
                gui::Div::child,
            )
        };
        let states = column(vec![
            environment_picker(EnvironmentPickerProps::new(options()))
                .on_start(|_, _| {})
                .into_element(),
            environment_picker(EnvironmentPickerProps::new(offline))
                .default_value("ssh")
                .on_reconnect(|_| {})
                .into_element(),
            environment_picker(EnvironmentPickerProps::new(options()).starting(true))
                .default_value("cloud")
                .on_start(|_, _| {})
                .into_element(),
            environment_picker(EnvironmentPickerProps::new(options()).disabled(true))
                .default_value("worktree")
                .into_element(),
            environment_picker(EnvironmentPickerProps::default().loading(true)).into_element(),
        ]);
        page_frame(
            "Environment picker",
            "Where the agent runs, what its machine is and what an hour costs.",
            [
                example("Environment picker", div().width(520.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Pick the larger size, then start.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("cloud chosen")?;
    click_named(s, "environment-size")?;
    s.wait(Duration::from_millis(350));
    s.settle()?;
    s.frame("smaller size")?;
    click_named(s, "environment-picker-start")?;
    s.frame("starting")?;
    Ok(())
}
