//! Ingestion pipeline gallery.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{IngestionFile, IngestionPipelineProps, IngestionStage, IngestionStatus, ingestion_pipeline};

fn job() -> Vec<IngestionFile> {
    let ms = Duration::from_millis;
    vec![
        IngestionFile::new("f1", "returns-policy-2026.pdf", 1_800_000)
            .status(IngestionStatus::Running)
            .stage(Some(IngestionStage::Index))
            .progress(Some(0.17))
            .pages(Some(12))
            .chunks(Some(96))
            .embedded(Some(96))
            .indexed(Some(16))
            .durations(vec![
                (IngestionStage::Upload, ms(420)),
                (IngestionStage::Parse, ms(2_100)),
                (IngestionStage::Chunk, ms(180)),
                (IngestionStage::Embed, ms(5_400)),
            ]),
        IngestionFile::new("f2", "partner-api-v4.html", 4_600_000)
            .status(IngestionStatus::Running)
            .stage(Some(IngestionStage::Embed))
            .progress(Some(0.44))
            .pages(Some(24))
            .chunks(Some(412))
            .embedded(Some(180)),
        IngestionFile::new("f3", "vendor-agreement-scan.pdf", 12_000_000)
            .status(IngestionStatus::Failed)
            .stage(Some(IngestionStage::Parse))
            .error(Some(
                "The scanned pages carry no text layer. Turn on OCR in the parser settings and retry.".into(),
            )),
        IngestionFile::new("f4", "dispute-playbook.pdf", 3_200_000)
            .status(IngestionStatus::Waiting)
            .stage(Some(IngestionStage::Parse))
            .progress(Some(0.37))
            .pages(Some(27))
            .reason(Some("Parser rate limit, resumes in 40 s".into())),
        IngestionFile::new("f5", "onboarding-checklist.docx", 640_000),
        IngestionFile::new("f6", "incident-webhook-delays.md", 92_000),
    ]
}

/// A live job with pause, retry and cancel; then finished, empty and loading.
pub fn render() -> Element {
    let files = Signal::new(job());
    let paused = Signal::new(false);
    page_frame(
        "Ingestion pipeline",
        "Follow files through upload, parse, chunk, embed and index, and retry from the stage that failed.",
        [
            example(
                "Six files, one needs OCR, one waits out a rate limit",
                ingestion_pipeline(move || {
                    IngestionPipelineProps::default()
                        .files(files.get())
                        .collection(Some("support-handbook".into()))
                        .model(Some("embed-large, 1,024 dims".into()))
                        .paused(paused.get())
                        .on_paused_change(move |p| paused.set(p))
                        .on_retry(move |id| {
                            files.update(|f| {
                                for x in f.iter_mut().filter(|x| x.id == id) {
                                    x.status = IngestionStatus::Running;
                                    x.error = None;
                                    x.progress = Some(0.0);
                                }
                            });
                        })
                        .on_cancel(move |id| {
                            files.update(|f| {
                                for x in f.iter_mut().filter(|x| x.id == id) {
                                    x.status = IngestionStatus::Canceled;
                                }
                            });
                        })
                        .on_cancel_all(|| {})
                }),
            ),
            example(
                "Finished with a failure",
                ingestion_pipeline(
                    IngestionPipelineProps::default()
                        .files(vec![
                            IngestionFile::new("d1", "faq.md", 20_000)
                                .status(IngestionStatus::Done)
                                .pages(Some(3))
                                .chunks(Some(9))
                                .embedded(Some(9))
                                .indexed(Some(9)),
                            IngestionFile::new("d2", "scan.pdf", 9_000_000)
                                .status(IngestionStatus::Failed)
                                .stage(Some(IngestionStage::Parse))
                                .error(Some("No text layer. Turn on OCR and retry.".into())),
                        ])
                        .collection(Some("support-handbook".into()))
                        .on_retry_all(|| {})
                        .on_remove(|_| {}),
                ),
            ),
            example(
                "Empty",
                ingestion_pipeline(IngestionPipelineProps::default().on_add_files(|| {})),
            ),
            example(
                "Loading",
                ingestion_pipeline(IngestionPipelineProps::default().loading(true)),
            ),
        ],
    )
    .into_element()
}

/// Open a file's stages, pause, retry the failed file.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "ingestion-pipeline-name")?;
    s.frame("details")?;
    click_named(s, "ingestion-pipeline-pause")?;
    click_named(s, "ingestion-pipeline-retry")?;
    s.frame("retried")?;
    Ok(())
}
