//! Deploy status: a preview deploy runs install, build, test and deploy with the running step's log tailing, then
//! the URL; a failed build with Redeploy and a confirmed rollback; the states; and one line per deploy in a reply.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{
    DeployEnvironment, DeployState, DeployStatusProps, DeployStep, PreviousDeploy, StepStatus, deploy_status,
    deploy_status_inline,
};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

const SHA: &str = "8f3c2a91d4be07c5a2e6f13b9d0c7e44a1b5f290";
const URL: &str = "https://console-git-feat-runs-pagination.brightwell.dev";

const BUILD_LOG: &[&str] = &[
    "\u{1b}[2m$ pnpm build\u{1b}[0m\n",
    "  \u{1b}[1m\u{25b2} Next.js 15\u{1b}[0m\n",
    "   Creating an optimized production build ...\n",
    " \u{1b}[32m\u{2713}\u{1b}[0m Compiled successfully\n",
    "   Collecting page data ...\n",
    " \u{1b}[32m\u{2713}\u{1b}[0m Generating static pages (14/14)\n",
];

fn names() -> [(&'static str, &'static str); 4] {
    [
        ("install", "Install dependencies"),
        ("build", "Build"),
        ("test", "Run tests"),
        ("deploy", "Deploy"),
    ]
}

/// The demo's deploy after `k` ticks.
fn at(k: usize) -> DeployStatusProps {
    let durations = [14_200_u64, 38_400, 9_100, 4_300];
    // Ticks each step takes.
    let spans = [3_usize, 7, 3, 2];
    let mut start = 1_usize;
    let mut steps = Vec::new();
    let mut running = false;
    for (((id, name), d), span) in names().into_iter().zip(durations).zip(spans) {
        let end = start.saturating_add(span);
        let step = if k < start {
            DeployStep::new(id, name, StepStatus::Queued)
        } else if k < end {
            running = true;
            let log = if id == "build" {
                BUILD_LOG
                    .iter()
                    .take(k.saturating_sub(start).saturating_add(1))
                    .copied()
                    .collect()
            } else {
                format!("\u{1b}[2m$ {name}\u{1b}[0m\n")
            };
            DeployStep::new(id, name, StepStatus::Running)
                .elapsed_ms(
                    u64::try_from(k.saturating_sub(start))
                        .unwrap_or(0)
                        .saturating_mul(1_000),
                )
                .log(log)
        } else {
            DeployStep::new(id, name, StepStatus::Done).duration_ms(Some(d))
        };
        steps.push(step);
        start = end;
    }
    let status = if k == 0 {
        DeployState::Queued
    } else if running {
        DeployState::Building
    } else {
        DeployState::Ready
    };
    DeployStatusProps::new(status)
        .commit(Some(SHA.to_owned()))
        .commit_message(Some("Paginate the runs list".to_owned()))
        .branch(Some("feat/runs-pagination".to_owned()))
        .elapsed_ms(u64::try_from(k).unwrap_or(0).saturating_mul(1_000))
        .url((status == DeployState::Ready).then(|| URL.to_owned()))
        .steps(steps)
}

fn failed() -> DeployStatusProps {
    let log = "   46 |   const { data } = useRuns({ cursor })\n   47 |   const runs = data?.items ?? []\n\u{1b}[31m>\u{1b}[0m  48 |   const next = data?.nextCursor\n      |                       \u{1b}[31m^\u{1b}[0m\n   49 |   return <RunsTable runs={runs} next={next} />\n\n\u{1b}[31mError\u{1b}[0m: Command \"pnpm build\" exited with 1\n";
    DeployStatusProps::new(DeployState::Failed)
        .environment(DeployEnvironment::Production)
        .commit(Some(SHA.to_owned()))
        .commit_message(Some("Paginate the runs list".to_owned()))
        .branch(Some("main".to_owned()))
        .steps(vec![
            DeployStep::new("install", "Install dependencies", StepStatus::Done)
                .duration_ms(Some(14_000))
                .log("Packages: +412\n".to_owned()),
            DeployStep::new("build", "Build", StepStatus::Failed)
                .duration_ms(Some(32_000))
                .log(log.to_owned()),
            DeployStep::new("test", "Run tests", StepStatus::Skipped),
            DeployStep::new("deploy", "Deploy", StepStatus::Skipped),
        ])
        .error_text(Some(
            "nextCursor is missing from the RunsPage type in src/app/runs/page.tsx:48. Add it to the API type, or ask \
             the agent to fix it on feat/runs-pagination, then redeploy. Production still serves the last good deploy."
                .to_owned(),
        ))
        .previous_deploy(Some(PreviousDeploy::new("3f9c2e1a77")))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let k = Signal::new(0_usize);
        tick(Duration::from_millis(700), move || {
            let n = k.get_untracked();
            if n >= 16 {
                return false;
            }
            k.set(n.saturating_add(1));
            true
        });
        let demo = deploy_status(move || at(k.get())).on_cancel(|| {}).on_open(|_| {});
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .width(520.0)
            .child(deploy_status(at(0)).on_cancel(|| {}))
            .child(
                deploy_status(
                    DeployStatusProps::new(DeployState::Canceled)
                        .commit(Some(SHA.to_owned()))
                        .branch(Some("feat/runs-pagination".to_owned())),
                )
                .on_retry(|| {}),
            )
            .child(
                deploy_status(
                    at(16)
                        .environment(DeployEnvironment::Production)
                        .previous_deploy(Some(PreviousDeploy::new("3f9c2e1a77"))),
                )
                .on_rollback(|_| {}),
            )
            .child(
                deploy_status(
                    at(16)
                        .environment(DeployEnvironment::Production)
                        .previous_deploy(Some(PreviousDeploy::new("3f9c2e1a77")))
                        .rolling_back(true),
                )
                .on_rollback(|_| {}),
            )
            .child(deploy_status(
                DeployStatusProps::new(DeployState::Ready)
                    .commit(Some(SHA.to_owned()))
                    .url(Some(URL.to_owned()))
                    .duration_ms(Some(52_000)),
            ));
        let inline = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Start)
            .gap(8.0)
            .child(deploy_status_inline(at(6)))
            .child(deploy_status_inline(at(16)).on_open(|_| {}))
            .child(deploy_status_inline(failed()).on_retry(|| {}).on_open_details(|| {}));
        page_frame(
            "Deploy status",
            "A deployment the agent started: its steps, a live log tail, the URL, and cancel, redeploy or roll back.",
            [
                example("Preview deploy", div().width(520.0).child(demo)),
                example(
                    "Failed build",
                    div()
                        .width(520.0)
                        .child(deploy_status(failed()).on_retry(|| {}).on_rollback(|_| {})),
                ),
                example("States", states),
                example("Inline in a reply", inline),
            ],
        )
    })
    .into_element()
}

/// Let the deploy finish, then ask to roll the failed one back.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("building")?;
    s.wait(Duration::from_millis(12_000));
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "deploy-status-rollback")?;
    s.frame("confirm rollback")?;
    Ok(())
}
