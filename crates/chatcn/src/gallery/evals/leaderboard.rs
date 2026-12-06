//! Leaderboard gallery: eight models with intervals and shared ranks, ratings, and the loading, empty and error
//! states.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{LeaderboardEntry, LeaderboardProps, LeaderboardScore, LeaderboardTask, ScoreKind, leaderboard};
use crate::gallery::{click_named, example, page_frame};

fn tasks() -> Vec<LeaderboardTask> {
    vec![
        LeaderboardTask::new("overall", "Overall"),
        LeaderboardTask::new("code", "Code"),
        LeaderboardTask::new("math", "Math"),
        LeaderboardTask::new("tools", "Tool use"),
    ]
}

fn entry(
    id: &str,
    model: &str,
    detail: &str,
    overall: (f64, f64),
    code: (f64, f64),
    prev: Option<usize>,
) -> LeaderboardEntry {
    let mut prevs = Vec::new();
    if let Some(p) = prev {
        prevs.push(("overall".to_owned(), p));
    }
    LeaderboardEntry::new(id, model)
        .detail(Some(detail.into()))
        .scores(vec![
            ("overall".into(), LeaderboardScore::pm(overall.0, overall.1)),
            ("code".into(), LeaderboardScore::pm(code.0, code.1)),
        ])
        .previous_rank(prevs)
}

fn entries() -> Vec<LeaderboardEntry> {
    vec![
        entry(
            "m1",
            "Orion Large",
            "Lab A, spring build",
            (0.781, 0.017),
            (0.80, 0.02),
            Some(2),
        ),
        entry("m2", "Vega Pro", "Lab B", (0.774, 0.018), (0.71, 0.02), Some(1)),
        entry("m3", "Vega Mini", "Lab B", (0.746, 0.019), (0.69, 0.02), Some(4)),
        entry(
            "mine",
            "support-tune-0312",
            "Our tune of Vega Mini",
            (0.738, 0.024),
            (0.66, 0.03),
            None,
        ),
        entry("m4", "Orion Small", "Lab A", (0.702, 0.020), (0.61, 0.02), Some(3)),
        entry("m5", "Lyra Flash", "Lab C", (0.668, 0.021), (0.58, 0.02), Some(5)),
        entry("m6", "Deep Nine", "Open weights", (0.591, 0.022), (0.52, 0.03), Some(7)),
        entry("m7", "Basalt 4", "Open weights", (0.584, 0.023), (0.50, 0.03), Some(6)),
    ]
}

/// The boards.
pub fn render() -> Element {
    page_frame(
        "Leaderboard",
        "Ranked models with their intervals on one axis; models that cannot be told apart share a rank.",
        [
            example(
                "Eight models with 95% intervals",
                leaderboard(
                    LeaderboardProps::default()
                        .entries(entries())
                        .tasks(tasks())
                        .highlight_id(Some("mine".into())),
                ),
            ),
            example(
                "Pairwise ratings",
                leaderboard(
                    LeaderboardProps::default()
                        .kind(ScoreKind::Number)
                        .tasks(vec![LeaderboardTask::new("arena", "Arena")])
                        .entries(vec![
                            LeaderboardEntry::new("a", "Orion Large")
                                .scores(vec![("arena".into(), LeaderboardScore::pm(1287.0, 8.0))]),
                            LeaderboardEntry::new("b", "Vega Pro")
                                .scores(vec![("arena".into(), LeaderboardScore::pm(1262.0, 9.0))]),
                            LeaderboardEntry::new("c", "Lyra Mid")
                                .scores(vec![("arena".into(), LeaderboardScore::pm(1219.0, 11.0))]),
                            LeaderboardEntry::new("d", "Vega Mini")
                                .scores(vec![("arena".into(), LeaderboardScore::pm(1214.0, 13.0))]),
                        ]),
                ),
            ),
            example(
                "Loading, empty and error",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(leaderboard(LeaderboardProps::default().tasks(tasks()).loading(true)))
                    .child(leaderboard(
                        LeaderboardProps::default().tasks(vec![LeaderboardTask::new("vision", "Vision")]),
                    ))
                    .child(leaderboard(
                        LeaderboardProps::default()
                            .tasks(tasks())
                            .error(Some(
                                "This month's run is still scoring. Try again when it finishes.".into(),
                            ))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Switch to the Code task.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    let (x, y) = crate::gallery::center_of(s, "leaderboard-row")?;
    s.hover(x, y);
    s.settle()?;
    s.frame("hovered")?;
    click_named(s, "leaderboard-task")?;
    s.frame("first task")?;
    Ok(())
}
