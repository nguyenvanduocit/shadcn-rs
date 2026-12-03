//! Thread summary: a catch-up card with points, decisions, open questions and files, written and its states.

use std::time::Duration;

use gui::clock;
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use super::stack;
use crate::conversation::{
    FileChange, SummaryFile, SummaryPoint, ThreadSummaryProps, ThreadSummaryStatus, thread_summary,
};
use crate::gallery::{example, page_frame};

const POINTS: [&str; 5] = [
    "Sessions move from Redis to a sessions table in Postgres, keyed by a hashed token.",
    "Reads stay under 2 ms at p95 with a partial index on unexpired rows.",
    "Log out everywhere now deletes rows instead of scanning Redis keys.",
    "A nightly job removes expired sessions in batches of 5,000.",
    "Cutover runs dual writes for 7 days before Redis is switched off.",
];

/// The full summary.
fn full() -> ThreadSummaryProps {
    ThreadSummaryProps::default()
        .meta(Some("86 messages since yesterday".to_owned()))
        .summary(
            POINTS
                .iter()
                .enumerate()
                .map(|(i, p)| SummaryPoint::new(*p).at(format!("m-{}", i.saturating_add(4))))
                .collect(),
        )
        .decisions(vec![
            SummaryPoint::new("Store only a SHA-256 of the token, never the token itself.").at("m-12"),
            SummaryPoint::new("Keep the 30 day sliding expiry, refreshed at most once an hour.").at("m-19"),
            SummaryPoint::new("No Redis fallback after cutover.").at("m-31"),
        ])
        .questions(vec![
            SummaryPoint::new("Do mobile clients need a path for sessions older than 30 days?").at("m-40"),
            SummaryPoint::new("Who gets paged when the cleanup job fails?").at("m-52"),
        ])
        .files(vec![
            SummaryFile::new("src/auth/session-store.ts", Some(FileChange::Added)).at("m-6"),
            SummaryFile::new("src/auth/middleware.ts", Some(FileChange::Modified)).at("m-8"),
            SummaryFile::new("db/migrations/0042_create_sessions_table.sql", Some(FileChange::Added)),
            SummaryFile::new("src/lib/redis-session.ts", Some(FileChange::Deleted)),
            SummaryFile::new("jobs/cleanup-expired-sessions.ts", Some(FileChange::Added)),
        ])
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let jumped = Signal::new(String::new());
        // Writing: reading for a moment, then points one by one.
        let shown = Signal::new(0_usize);
        let status = Signal::new(ThreadSummaryStatus::Loading);
        for n in 1..=POINTS.len() {
            let at = Duration::from_millis(u64::try_from(n).unwrap_or(0).saturating_mul(500).saturating_add(800));
            let _t = clock::after(at, move || {
                status.set(ThreadSummaryStatus::Streaming);
                shown.set(n);
            });
        }
        let end = Duration::from_millis(
            u64::try_from(POINTS.len().saturating_add(1))
                .unwrap_or(0)
                .saturating_mul(500)
                .saturating_add(800),
        );
        let _done = clock::after(end, move || status.set(ThreadSummaryStatus::Done));
        let writing = move || {
            ThreadSummaryProps::default()
                .meta(Some("86 messages".to_owned()))
                .loading_text("Reading 86 messages".to_owned())
                .status(status.get())
                .summary(POINTS.iter().take(shown.get()).map(|p| SummaryPoint::new(*p)).collect())
        };
        page_frame(
            "Thread summary",
            "A catch-up card for long threads: points, decisions, open questions and files, each linking back.",
            [
                example(
                    "Catch up",
                    stack(8.0)
                        .width(620.0)
                        .child(
                            thread_summary(full())
                                .default_open(true)
                                .on_jump(move |id| jumped.set(format!("Jump to {id}")))
                                .on_regenerate(|| {})
                                .on_dismiss(|| {}),
                        )
                        .child(gui::text_bound(move || jumped.get()).text_size(12.0)),
                ),
                example(
                    "Writing the summary",
                    stack(0.0).width(620.0).child(thread_summary(writing)),
                ),
                example(
                    "Collapsed, with new messages since",
                    stack(0.0).width(620.0).child(
                        thread_summary(full().new_messages(12))
                            .on_regenerate(|| {})
                            .on_jump(|_| {}),
                    ),
                ),
                example(
                    "Failed, and nothing to summarize",
                    stack(12.0)
                        .width(620.0)
                        .child(
                            thread_summary(ThreadSummaryProps::default().status(ThreadSummaryStatus::Error))
                                .on_retry(|| {}),
                        )
                        .child(thread_summary(ThreadSummaryProps::default())),
                ),
            ],
        )
    })
    .into_element()
}

/// The card, then the summary written.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(4_500));
    s.frame("written")?;
    Ok(())
}
