//! CLI agent replica: a session finding a flaky payouts test plays step by step; then a command waiting on
//! approval, a failed run with its output folded, a session at work, a new session and plain lines that wrap.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::agents::{DiffKind, DiffLine};
use crate::code::{
    CliActivity, CliAgentReplicaProps, CliLine, CliLineKind, CliStep, CliTodoState, CliToolState, CliVariant,
    cli_agent_replica,
};
use crate::gallery::{click_named, example, page_frame};

const CWD: &str = "~/code/harbor-ledger";

fn base() -> CliAgentReplicaProps {
    CliAgentReplicaProps::default()
        .title("skiff".to_owned())
        .version(Some("0.9.2".to_owned()))
        .cwd(Some(CWD.to_owned()))
        .model(Some("Claude Sonnet 5.5".to_owned()))
}

fn prompt(id: &str, t: &str) -> CliLine {
    CliLine::new(id, CliLineKind::Prompt(t.to_owned()))
}

fn say(id: &str, t: &str) -> CliLine {
    CliLine::new(id, CliLineKind::Text(t.to_owned()))
}

fn tool(id: &str, name: &str, args: &str, state: CliToolState, result: &[&str]) -> CliLine {
    CliLine::new(
        id,
        CliLineKind::Tool {
            name: name.to_owned(),
            args: args.to_owned(),
            state,
            result: result.iter().map(|r| (*r).to_owned()).collect(),
        },
    )
}

fn diff(id: &str, path: &str, lines: Vec<DiffLine>) -> CliLine {
    CliLine::new(
        id,
        CliLineKind::Diff {
            path: path.to_owned(),
            lines,
        },
    )
}

fn plan(items: &[(&str, CliTodoState)]) -> CliLine {
    CliLine::new(
        "plan",
        CliLineKind::Todo(items.iter().map(|(t, s)| ((*t).to_owned(), *s)).collect()),
    )
}

fn act(label: &str, ms: u64, tokens: u64) -> CliActivity {
    CliActivity::new(label, ms, tokens)
}

/// The payouts session as a script.
fn session() -> Vec<CliStep> {
    use CliTodoState::{Active, Done, Pending};
    use CliToolState::{Done as Ok, Running};
    let search = "pattern: \"retryWithBackoff\", path: \"src\"";
    vec![
        CliStep::line(600, tool("s", "Search", search, Running, &[])).with_activity(act("Searching", 900, 400)),
        CliStep::line(700, tool("s", "Search", search, Ok, &["Found 3 files"]))
            .with_activity(act("Thinking", 1_600, 700)),
        CliStep::line(500, tool("r", "Read", "src/payouts/retry.ts", Running, &[]))
            .with_activity(act("Reading", 2_200, 1_100)),
        CliStep::line(700, tool("r", "Read", "src/payouts/retry.ts", Ok, &["Read 64 lines"]))
            .with_activity(act("Thinking", 3_000, 1_500)),
        CliStep::line(
            900,
            say(
                "why",
                "The test runs on real timers. With full jitter the third attempt can wait up to 1.6 s, and three of \
                 them overrun the 2 s test timeout. I will inject the clock and seed the jitter so the test is exact.",
            ),
        )
        .with_activity(act("Thinking", 4_000, 1_800)),
        CliStep::line(
            700,
            plan(&[
                ("Take a clock in retryWithBackoff", Active),
                ("Seed the jitter in the test", Pending),
                ("Run the payouts tests", Pending),
            ]),
        )
        .with_activity(act("Editing", 4_800, 2_300)),
        CliStep::line(
            900,
            diff(
                "d",
                "src/payouts/retry.ts",
                vec![
                    DiffLine::new(
                        DiffKind::Context,
                        "export async function retryWithBackoff(fn, opts) {",
                        Some(12),
                        Some(12),
                    ),
                    DiffLine::new(
                        DiffKind::Removed,
                        "  const wait = (n) => sleep(base * 2 ** n * Math.random());",
                        Some(13),
                        None,
                    ),
                    DiffLine::new(
                        DiffKind::Added,
                        "  const wait = (n) => opts.clock.sleep(base * 2 ** n * opts.rand());",
                        None,
                        Some(13),
                    ),
                ],
            ),
        )
        .with_activity(act("Editing", 6_100, 2_900)),
        CliStep::line(
            600,
            plan(&[
                ("Take a clock in retryWithBackoff", Done),
                ("Seed the jitter in the test", Done),
                ("Run the payouts tests", Active),
            ]),
        )
        .with_activity(act("Testing", 7_000, 3_200)),
        CliStep::line(800, tool("t", "Bash", "pnpm vitest run src/payouts", Running, &[]))
            .with_activity(act("Testing", 8_200, 3_300)),
        CliStep::line(
            1_200,
            tool("t", "Bash", "pnpm vitest run src/payouts", Ok, &["24 passed (1.1 s)"]),
        )
        .with_activity(act("Thinking", 9_600, 3_500)),
        CliStep::line(
            700,
            plan(&[
                ("Take a clock in retryWithBackoff", Done),
                ("Seed the jitter in the test", Done),
                ("Run the payouts tests", Done),
            ]),
        ),
        CliStep::line(
            600,
            say(
                "done",
                "Fixed. The retry test now runs on a fake clock and passes 200 runs in a row.",
            ),
        ),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let first = prompt(
            "p",
            "The retry test in payouts fails about one run in ten on CI. Find out why and fix it.",
        );
        let demo = div().width(768.0).child(
            cli_agent_replica(base().lines(vec![first]).script(session()).model(Some(
                "Claude Sonnet 5.5 \u{00B7} high effort".to_owned(),
            )))
            .on_end(|| {}),
        );
        let approval = cli_agent_replica(
            base()
                .welcome(false)
                .placeholder(None)
                .hint(None)
                .lines(vec![
                    prompt("p", "Add the payout_batches table and backfill it"),
                    tool(
                        "w",
                        "Write",
                        "db/migrations/0042_payout_batches.sql",
                        CliToolState::Done,
                        &["Wrote 28 lines"],
                    ),
                    CliLine::new(
                        "a",
                        CliLineKind::Approval {
                            question: "Run this command?".to_owned(),
                            detail: "pnpm db:migrate --env staging".to_owned(),
                            options: vec![
                                "Yes".to_owned(),
                                "Yes, and do not ask again this session".to_owned(),
                                "No, and tell the agent what to do".to_owned(),
                            ],
                            chosen: Some(0),
                        },
                    ),
                ]),
        );
        let failed = cli_agent_replica(
            base().welcome(false).placeholder(None).hint(None).lines(vec![
                prompt("p", "Run the ledger tests"),
                tool(
                    "b",
                    "Bash",
                    "pnpm vitest run src/payouts",
                    CliToolState::Failed,
                    &[
                        "FAIL src/payouts/ledger.test.ts > settles a split payout",
                        "AssertionError: expected 4999 to be 5000",
                        "  at src/payouts/ledger.test.ts:44:31",
                        "  at processTicksAndRejections (node:internal/process/task_queues:95:5)",
                        "  at runTest (node_modules/vitest/dist/runner.js:812:11)",
                        "  at runSuite (node_modules/vitest/dist/runner.js:940:15)",
                        "Test Files  1 failed (1)",
                        "Tests  1 failed | 23 passed (24)",
                    ],
                ),
                say(
                    "why",
                    "1 test failed. Rounding happens before the split; move toCents after allocate and run again.",
                ),
            ]),
        );
        let working = cli_agent_replica(
            base()
                .welcome(false)
                .lines(vec![
                    prompt("p", "Why is settlement slow for accounts with over 10k entries?"),
                    tool(
                        "s",
                        "Search",
                        "pattern: \"settleAccount\", path: \"src\"",
                        CliToolState::Done,
                        &["Found 2 files"],
                    ),
                    tool("r", "Read", "src/payouts/settle.ts", CliToolState::Running, &[]),
                ])
                .activity(Some(act("Reading", 14_000, 3_400))),
        );
        let fresh = cli_agent_replica(
            base().placeholder(Some("Try \"explain src/payouts/settle.ts\"".to_owned())),
        );
        let long = "PAYOUT_BATCH_SIZE_LIMIT_FOR_INSTANT_TRANSFERS_IN_SANDBOX_ENVIRONMENTS";
        let plain = cli_agent_replica(
            base()
                .variant(CliVariant::Plain)
                .welcome(false)
                .placeholder(None)
                .hint(None)
                .lines(vec![
                    prompt("p", &format!("Rename {long} everywhere")),
                    diff(
                        "d",
                        "src/payouts/config/limits/instant-transfers.ts",
                        vec![
                            DiffLine::new(DiffKind::Removed, format!("export const {long} = 250"), Some(3), None),
                            DiffLine::new(
                                DiffKind::Added,
                                "export const SANDBOX_INSTANT_BATCH_LIMIT = 250",
                                None,
                                Some(3),
                            ),
                        ],
                    ),
                ]),
        );
        page_frame(
            "CLI agent replica",
            "A terminal coding agent's session drawn as UI: tool lines, diffs, the plan and approvals, played from a script.",
            [
                example("CLI agent replica", demo),
                example("Needs approval", div().width(480.0).child(approval)),
                example("Failed, output folded", div().width(480.0).child(failed)),
                example("Working", div().width(480.0).child(working)),
                example("New session", div().width(480.0).child(fresh)),
                example("Plain, long lines wrap", div().width(980.0).child(plain)),
            ],
        )
    })
    .into_element()
}

/// Play part of the session, unfold the failed output, then let the session finish.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    // Each step arms the next when it plays, so time passes in steps shorter than a step's delay.
    let pass = |s: &mut Scenario, ms: u64| -> Result<(), ScenarioError> {
        for _ in 0..ms / 250 {
            s.wait(Duration::from_millis(250));
            s.settle()?;
        }
        Ok(())
    };
    pass(s, 4_250)?;
    s.frame("playing")?;
    click_named(s, "cli-agent-more")?;
    s.settle()?;
    s.frame("unfolded")?;
    pass(s, 7_000)?;
    s.frame("finished")?;
    Ok(())
}
