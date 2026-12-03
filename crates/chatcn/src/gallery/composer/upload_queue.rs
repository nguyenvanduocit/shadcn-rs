//! Upload queue: five files on a clock (two at a time, the PDF extracts its text, the archive fails and resumes,
//! then the queue folds into chips), every state in one queue, a single failure, and the attached row in a
//! composer.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::composer::{
    ComposerFile, PromptInputProps, UploadQueueFile, UploadQueueProps, UploadQueueVariant, UploadStatus, prompt_input,
    upload_queue,
};
use crate::gallery::{example, page_frame};

const MB: u64 = 1024 * 1024;

fn file(name: &str, media: &str, tenths_mb: u64) -> ComposerFile {
    ComposerFile::new(name, media, tenths_mb.saturating_mul(MB) / 10)
}

/// The five demo files.
fn demo_files() -> [(&'static str, ComposerFile); 5] {
    [
        ("csv", file("subscriptions_2026_q1.csv", "text/csv", 482)),
        ("png", file("cohort-retention.png", "image/png", 18)),
        ("xlsx", file("invoices_2026_03.xlsx", "application/vnd.ms-excel", 97)),
        ("pdf", file("Board deck March 2026.pdf", "application/pdf", 130)),
        ("zip", file("churn-interviews-transcripts.zip", "application/zip", 320)),
    ]
}

/// Uploading from `from` to `to` ms at `at`: the share sent.
fn share(at: u64, from: u64, to: u64) -> f32 {
    let span = to.saturating_sub(from).max(1);
    let done = at.saturating_sub(from).min(span);
    let tenths = u32::try_from(done.saturating_mul(1000).checked_div(span).unwrap_or(0)).unwrap_or(1000);
    #[expect(
        clippy::cast_precision_loss,
        clippy::as_conversions,
        reason = "per mille to a fraction"
    )]
    let f = tenths as f32 / 1000.0;
    f
}

/// The queue at `at` ms: two transfers at a time, the PDF extracts its text, the archive fails at 37% and resumes.
fn demo_at(at: u64) -> Vec<UploadQueueFile> {
    demo_files()
        .into_iter()
        .map(|(id, f)| {
            let rate = |ms: u64| f.size.saturating_mul(1000).checked_div(ms.max(1));
            let q = UploadQueueFile::new(id, f.clone());
            let up = |from: u64, to: u64| {
                q.clone()
                    .status(UploadStatus::Uploading)
                    .progress(share(at, from, to))
                    .bytes_per_second(rate(to.saturating_sub(from)))
            };
            let done = q.clone().status(UploadStatus::Done);
            match id {
                "csv" if at < 3000 => up(0, 3000),
                "png" if at < 600 => up(0, 600),
                "xlsx" if at < 600 => q.clone(),
                "xlsx" if at < 1800 => up(600, 1800),
                "pdf" if at < 1800 => q.clone(),
                "pdf" if at < 2800 => up(1800, 2800),
                "pdf" if at < 3600 => q
                    .clone()
                    .status(UploadStatus::Processing)
                    .processing_label(Some("Extracting text".to_owned())),
                "zip" if at < 3000 => q.clone(),
                "zip" if at < 3800 => q
                    .clone()
                    .status(UploadStatus::Uploading)
                    .progress(share(at, 3000, 3800) * 0.37)
                    .bytes_per_second(rate(2200)),
                "zip" if at < 4400 => q.clone().status(UploadStatus::Failed).error(Some(
                    "Connection lost at 37%. Retry to resume from where it stopped.".to_owned(),
                )),
                "zip" if at < 5200 => q
                    .clone()
                    .status(UploadStatus::Uploading)
                    .progress(0.37 + share(at, 4400, 5200) * 0.63)
                    .bytes_per_second(rate(1300)),
                _ => done,
            }
        })
        .collect()
}

/// Every state in one queue, and a long name.
fn states() -> Vec<UploadQueueFile> {
    vec![
        UploadQueueFile::new("a", file("subscriptions_2026_q1.csv", "text/csv", 482))
            .status(UploadStatus::Uploading)
            .progress(0.62)
            .bytes_per_second(Some(34 * MB / 10)),
        UploadQueueFile::new("b", file("invoices_2026_03.xlsx", "application/vnd.ms-excel", 97)),
        UploadQueueFile::new("c", file("Board deck March 2026.pdf", "application/pdf", 130))
            .status(UploadStatus::Processing)
            .processing_label(Some("Extracting text".to_owned())),
        UploadQueueFile::new("d", file("cohort-retention.png", "image/png", 18)).status(UploadStatus::Done),
        UploadQueueFile::new("e", file("churn-interviews-transcripts.zip", "application/zip", 320))
            .status(UploadStatus::Failed)
            .error(Some(
                "Connection lost at 37%. Retry to resume from where it stopped.".to_owned(),
            )),
        UploadQueueFile::new("f", file("events_export_march.json", "application/json", 650))
            .status(UploadStatus::Canceled),
        UploadQueueFile::new(
            "g",
            file(
                "Q1 2026 renewal call notes from the customer success team (final).docx",
                "application/msword",
                23,
            ),
        ),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let files = Signal::new(demo_at(0));
        for step in 1..=26_u64 {
            let at = step.saturating_mul(200);
            let _tick = gui::clock::after(Duration::from_millis(at), move || files.set(demo_at(at)));
        }
        let all = Signal::new(states());
        let demo = div().width(480.0).child(upload_queue(
            UploadQueueProps::default()
                .files(move || files.get())
                .on_cancel(move |id| files.update(|v| v.retain(|f| f.id != id)))
                .on_cancel_all(|| {})
                .on_retry(|_| {})
                .on_remove(move |id| files.update(|v| v.retain(|f| f.id != id))),
        ));
        let every = div()
            .display(Display::Flex)
            .align_items(Align::Start)
            .gap(16.0)
            .child(
                div().width(480.0).child(upload_queue(
                    UploadQueueProps::default()
                        .files(move || all.get())
                        .on_cancel(move |id| {
                            all.update(|v| {
                                for f in v.iter_mut().filter(|f| f.id == id) {
                                    f.status = UploadStatus::Canceled;
                                }
                            });
                        })
                        .on_cancel_all(|| {})
                        .on_retry(move |id| {
                            all.update(|v| {
                                for f in v.iter_mut().filter(|f| f.id == id) {
                                    f.status = UploadStatus::Queued;
                                }
                            });
                        })
                        .on_remove(move |id| all.update(|v| v.retain(|f| f.id != id))),
                )),
            )
            .child(
                div().width(480.0).child(upload_queue(
                    UploadQueueProps::default()
                        .files(vec![
                            UploadQueueFile::new(
                                "w",
                                file("warehouse_snapshot_2026-03-31.parquet", "application/octet-stream", 5120),
                            )
                            .status(UploadStatus::Failed)
                            .error(Some(
                                "Larger than the 100 MB limit. Export a filtered range, or split the file and try again."
                                    .to_owned(),
                            )),
                        ])
                        .on_retry(|_| {})
                        .on_remove(|_| {}),
                )),
            );
        let done: Vec<UploadQueueFile> = [
            file("subscriptions_2026_q1.csv", "text/csv", 482),
            file("Board deck March 2026.pdf", "application/pdf", 130),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, f)| UploadQueueFile::new(format!("done-{i}"), f).status(UploadStatus::Done))
        .collect();
        let attached = Signal::new(done);
        let row = div().width(580.0).child(
            prompt_input(PromptInputProps::default().placeholder("Ask about these files\u{2026}")).attachments(
                move || attached.with(|v| !v.is_empty()),
                move || {
                    upload_queue(
                        UploadQueueProps::default()
                            .variant(UploadQueueVariant::Plain)
                            .files(move || attached.get())
                            .on_remove(move |id| attached.update(|v| v.retain(|f| f.id != id))),
                    )
                    .default_expanded(false)
                },
            ),
        );
        page_frame(
            "Upload queue",
            "Several uploads at once: progress, speed and time left, processing, failures with retry, and a fold into \
             chips when every file is done.",
            [
                example("Five files for the analytics agent", demo),
                example("Every state, and a single failure", every),
                example("Attached row", row),
            ],
        )
    })
    .into_element()
}

/// Two at a time, the PDF processing, the archive failed, then the fold.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(1000));
    s.frame("two-at-a-time")?;
    s.wait(Duration::from_millis(2200));
    s.frame("processing")?;
    s.wait(Duration::from_millis(800));
    s.frame("failed")?;
    s.wait(Duration::from_millis(2200));
    s.frame("folded")?;
    crate::gallery::click_named(s, "upload-queue-show")?;
    s.frame("details")?;
    Ok(())
}
