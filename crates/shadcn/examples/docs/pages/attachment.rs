use gui::prelude::*;
use gui::{Div, Icon, ScenarioError, Signal, div, text};
use shadcn::{
    AttachmentMediaVariant, AttachmentOrientation, AttachmentProps, AttachmentSize, AttachmentState, attachment,
    attachment_group, attachment_trigger, spinner,
};

use crate::{Render, Shot, demo, page, photo};

/// The demos' column: `mx-auto flex w-full max-w-sm flex-col py-12`.
fn column(gap: f32) -> Div {
    div()
        .margin_x(Length::Auto)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .max_width(384.0)
        .gap(gap)
        .padding_y(48.0)
}

/// A horizontal file attachment, `class="w-full"`, with media, name, details and actions.
fn file(card: shadcn::Attachment, icon: Option<Icon>, name: &str, meta: Option<&str>, actions: &[Icon]) -> Div {
    let card = match icon {
        Some(icon) => card.icon(icon),
        None => card.media(AttachmentMediaVariant::Icon, spinner()),
    }
    .content(name, meta);
    let card = if actions.is_empty() {
        card
    } else {
        card.actions(|row| actions.iter().fold(row, |row, &icon| row.action(icon)))
    };
    card.build().width(pct(100.0))
}

fn with_state(state: AttachmentState) -> AttachmentProps {
    AttachmentProps {
        state,
        ..AttachmentProps::default()
    }
}

pub fn render() -> Render {
    let photos = [
        ("workspace.png", "PNG · 820 KB", "photo-1497366754035-f200968a6e72"),
        ("desk-reference.jpg", "JPG · 1.1 MB", "photo-1497215728101-856f4ea42174"),
        (
            "office-reference.jpg",
            "JPG · 940 KB",
            "photo-1497366811353-6870744d04b2",
        ),
    ]
    .map(|(name, meta, id)| (name, meta, photo(id)));
    let opened = Signal::labeled("opened", 0_u32);
    Box::new(move || {
        let plain = AttachmentProps::default();
        let vertical = AttachmentProps {
            orientation: AttachmentOrientation::Vertical,
            ..plain
        };
        let uploading = with_state(AttachmentState::Uploading);
        let o = opened;
        let trigger = demo(
            "AttachmentTriggerDemo.vue",
            div()
                .margin_x(Length::Auto)
                .width(pct(100.0))
                .max_width(384.0)
                .padding_y(48.0)
                .child(
                    file(
                        attachment_trigger(plain),
                        Some(Icon::FileSearch),
                        "research-summary.pdf",
                        Some("Open preview dialog"),
                        &[Icon::Copy, Icon::X],
                    )
                    .on_click(move |_| o.update(|n| *n = n.saturating_add(1))),
                ),
        );
        let gallery = demo(
            "AttachmentDemo.vue",
            column(12.0)
                .child(attachment_group().children(photos.iter().map(|(name, meta, img)| {
                    attachment(vertical)
                        .image(img.clone())
                        .content(*name, Some(*meta))
                        .build()
                        .flex(Flex::NONE)
                })))
                .child(file(
                    attachment(uploading),
                    None,
                    "sales-dashboard.pdf",
                    Some("Uploading · 64%"),
                    &[Icon::X],
                ))
                .child(file(
                    attachment(plain),
                    Some(Icon::FileCode),
                    "message-renderer.vue",
                    Some("TypeScript · 12 KB"),
                    &[Icon::X],
                )),
        );
        let states = [
            (
                AttachmentState::Idle,
                Some(Icon::Clock),
                "selected-file.pdf",
                "Ready to upload",
            ),
            (AttachmentState::Uploading, None, "design-system.zip", "Uploading · 64%"),
            (
                AttachmentState::Processing,
                Some(Icon::FileText),
                "market-research.pdf",
                "Processing document",
            ),
            (
                AttachmentState::Error,
                Some(Icon::FileWarning),
                "financial-model.xlsx",
                "Upload failed. Try again.",
            ),
            (
                AttachmentState::Done,
                Some(Icon::Check),
                "uploaded-report.pdf",
                "Uploaded · 1.8 MB",
            ),
        ];
        let states = demo(
            "AttachmentStatesDemo.vue",
            column(8.0).children(states.map(|(s, which, name, meta)| {
                let p = with_state(s);
                let actions: &[Icon] = if s == AttachmentState::Error {
                    &[Icon::RefreshCw, Icon::X]
                } else {
                    &[Icon::X]
                };
                file(attachment(p), which, name, Some(meta), actions)
            })),
        );
        let sizes = [
            (AttachmentSize::Default, "Default attachment", Some("PDF · 2.4 MB")),
            (AttachmentSize::Sm, "Small attachment", Some("PDF · 2.4 MB")),
            (AttachmentSize::Xs, "Extra small attachment", None),
        ];
        let sizes = demo(
            "AttachmentSizesDemo.vue",
            column(12.0).children(sizes.map(|(size, name, meta)| {
                let p = AttachmentProps { size, ..plain };
                file(attachment(p), Some(Icon::FileText), name, meta, &[])
            })),
        );
        let workspace = photos.first().and_then(|(_, _, img)| img.clone());
        let files: [(&str, &str, Option<Icon>); 4] = [
            ("briefing-notes.pdf", "PDF · 1.4 MB", Some(Icon::FileText)),
            ("workspace.png", "PNG · 820 KB", None),
            ("customers.csv", "CSV · 18 KB", Some(Icon::Table)),
            ("renderer.vue", "Vue · 12 KB", Some(Icon::FileCode)),
        ];
        let group = demo(
            "AttachmentGroupDemo.vue",
            div()
                .margin_x(Length::Auto)
                .width(pct(100.0))
                .max_width(384.0)
                .padding_y(48.0)
                .child(
                    attachment_group()
                        .width(pct(100.0))
                        .children(files.map(|(name, meta, which)| {
                            let card = attachment(plain);
                            let card = match which {
                                Some(i) => card.icon(i),
                                None => card.image(workspace.clone()),
                            };
                            card.content(name, Some(meta))
                                .actions(|a| a.action(Icon::X))
                                .build()
                                .flex(Flex::NONE)
                                .width(256.0)
                        })),
                ),
        );
        let o = opened;
        let images = demo(
            "AttachmentImageDemo.vue",
            div()
                .margin_x(Length::Auto)
                .width(pct(100.0))
                .max_width(384.0)
                .padding_y(48.0)
                .child(
                    attachment_group()
                        .width(pct(100.0))
                        .children(photos.iter().map(|(name, meta, img)| {
                            attachment_trigger(vertical)
                                .image(img.clone())
                                .content(*name, Some(*meta))
                                .actions(|a| a.action(Icon::X))
                                .build()
                                .flex(Flex::NONE)
                                .on_click(move |_| o.update(|n| *n = n.saturating_add(1)))
                        })),
                ),
        );
        page(
            "Attachment",
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(
                    text(format!("Opened {} times", opened.get()))
                        .text_size(14.0)
                        .line_height(20.0),
                )
                .child(trigger)
                .child(gallery)
                .child(states)
                .child(sizes)
                .child(group)
                .child(images),
        )
    })
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("research-summary.pdf")?;
    s.hover(x, y);
    s.frame("hover pressable")?;
    s.click(x, y);
    s.frame("opened")?;
    Ok(())
}
