//! Search logs and pause a virtualized viewport.

use std::time::Duration;

use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{LogLevel, LogLine, LogStatus, LogTailProps, log_tail};

/// Mount a long log and a disconnected state.
pub fn render() -> Element {
    let lines: Vec<LogLine> = (0..1_200_u32)
        .map(|index| LogLine {
            id: format!("line-{index}"),
            ts: format!("09:{:02}:{:02}", index / 60, index % 60),
            level: if index.is_multiple_of(17) {
                LogLevel::Warn
            } else {
                LogLevel::Info
            },
            source: Some("worker".to_owned()),
            message: format!("Processed order {index}"),
            fields: None,
        })
        .collect();
    page_frame(
        "Log tail",
        "Filter a worker's log and pause the newest lines.",
        [
            example(
                "Worker log",
                component(move || {
                    let lines = Signal::new(lines);
                    gui::clock::after(Duration::from_millis(500), move || {
                        lines.update(|lines| {
                            lines.push(LogLine {
                                id: "worker-ready".to_owned(),
                                ts: "09:20:00".to_owned(),
                                message: "Worker finished its queue".to_owned(),
                                ..LogLine::default()
                            })
                        });
                    });
                    log_tail(move || LogTailProps::default().height(230.0).lines(lines.get()))
                }),
            ),
            example(
                "Disconnected",
                log_tail(
                    LogTailProps::default()
                        .height(120.0)
                        .status(LogStatus::Disconnected)
                        .on_reconnect(|| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Pause and resume the viewport.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("live")?;
    click_named(s, "log-tail-pause")?;
    s.wait(Duration::from_millis(600));
    s.frame("paused")?;
    click_named(s, "log-tail-live")?;
    s.frame("resumed")?;
    Ok(())
}
