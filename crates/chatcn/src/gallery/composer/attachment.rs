//! Attachment: chips and cards in every upload state, and a list whose items leave after their exit.

use std::time::Duration;

use gui::component::{each, once};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::composer::{AttachmentProps, AttachmentStatus, AttachmentVariant, attachment, attachment_list};
use crate::gallery::{example, page_frame};

/// One demo file: its key, name, type, size and state.
#[derive(Clone, PartialEq, Eq)]
struct Demo {
    key: u32,
    name: &'static str,
    media_type: &'static str,
    size: u64,
    status: AttachmentStatus,
    percent: u8,
}

const fn demo(
    key: u32,
    name: &'static str,
    media_type: &'static str,
    size: u64,
    status: AttachmentStatus,
    percent: u8,
) -> Demo {
    Demo {
        key,
        name,
        media_type,
        size,
        status,
        percent,
    }
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let chips = Signal::new(vec![
            demo(1, "checkout-500.png", "image/png", 412_000, AttachmentStatus::Ready, 0),
            demo(2, "orders.csv", "text/csv", 48_000, AttachmentStatus::Uploading, 78),
            demo(
                3,
                "stripe-webhook.ts",
                "text/typescript",
                4_200,
                AttachmentStatus::Ready,
                0,
            ),
            demo(
                4,
                "incident-2026-10-19.pdf",
                "application/pdf",
                900_000,
                AttachmentStatus::Processing,
                0,
            ),
            demo(
                5,
                "session-recording.mov",
                "video/quicktime",
                88_000_000,
                AttachmentStatus::Error,
                0,
            ),
        ]);
        let cards = Signal::new(vec![
            demo(
                11,
                "q3-churn-analysis.pdf",
                "application/pdf",
                3_400_000,
                AttachmentStatus::Ready,
                0,
            ),
            demo(
                12,
                "migrate-runs-index.sql",
                "application/sql",
                2_100,
                AttachmentStatus::Uploading,
                42,
            ),
            demo(
                13,
                "export-2026-11.zip",
                "application/zip",
                120_000_000,
                AttachmentStatus::Error,
                0,
            ),
            demo(14, "notes.md", "text/markdown", 1_300, AttachmentStatus::Processing, 0),
        ]);
        let row = move |list: Signal<Vec<Demo>>, variant: AttachmentVariant| {
            attachment_list(
                None,
                each(
                    move || list.get(),
                    |d| d.key,
                    move |r| {
                        // A file's name, type and size are its identity (its key); its state is read live.
                        let (key, name, media_type, size) = r.with_item(|d| (d.key, d.name, d.media_type, d.size));
                        let (r1, r2, r3) = (r, r, r);
                        attachment(
                            AttachmentProps::new(name)
                                .media_type(media_type.to_owned())
                                .size(Some(size))
                                .variant(variant)
                                .status(move || r1.with_item(|d| d.status))
                                .progress(move || r2.with_item(|d| f32::from(d.percent) / 100.0))
                                .error(move || {
                                    r3.with_item(|d| {
                                        if d.size > 50_000_000 {
                                            "Too large, the limit is 50 MB"
                                        } else {
                                            ""
                                        }
                                        .to_owned()
                                    })
                                })
                                .on_retry(|| {})
                                .on_remove(move || list.update(|v| v.retain(|x| x.key != key))),
                        )
                    },
                ),
            )
        };
        page_frame(
            "Attachment",
            "Files attached to a message: chips and cards with upload progress, processing, errors you can retry, and \
             removal that leaves after its exit.",
            [
                example("Chips", row(chips, AttachmentVariant::Chip)),
                example("Cards", div().child(row(cards, AttachmentVariant::Card))),
            ],
        )
    })
    .into_element()
}

/// The states, then a removal.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("states")?;
    crate::gallery::click_named(s, "attachment-remove")?;
    s.wait(Duration::from_millis(80));
    s.frame("leaving")?;
    s.wait(Duration::from_millis(200));
    s.frame("removed")?;
    Ok(())
}
