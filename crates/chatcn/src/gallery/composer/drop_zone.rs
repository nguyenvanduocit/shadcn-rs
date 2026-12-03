//! Drop zone: a region that says, before the drop, whether dragged files will be taken; the overlay's three states;
//! the full-page overlay.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError, Signal, div, icon, text, text_bound};

use crate::composer::{
    ComposerFile, DropState, DropZoneLabels, DropZoneProps, FileDrop, FileRules, FileSource, RejectReason, drop_zone,
    drop_zone_overlay,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let drop = FileDrop::new();
        let said = Signal::new("Drag a screenshot or a PDF here".to_owned());
        let rules = FileRules::accept("image/*,.pdf")
            .max_size(Some(20_000_000))
            .max_files(Some(4));
        let zone = drop_zone(
            DropZoneProps::default()
                .drop(drop)
                .rules(rules.clone())
                .on_files(move |files, _| said.set(format!("Attached {} file(s)", files.len())))
                .on_reject(move |r| {
                    said.set(format!(
                        "Refused {}: {}",
                        r.iter().map(|x| x.file.name.clone()).collect::<Vec<_>>().join(", "),
                        r.first().map_or("", |x| match x.reason {
                            RejectReason::Type => "type",
                            RejectReason::Size => "too large",
                            RejectReason::Count => "too many",
                        })
                    ));
                }),
            div()
                .height(160.0)
                .radius(move || c.get().radius.xl)
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .gap(8.0)
                .text_size(13.0)
                .icon_size(20.0)
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::Upload))
                .child(text_bound(move || said.get()).named("drop-zone-said")),
        );
        let controls = div()
            .display(Display::Flex)
            .gap(8.0)
            .child(button("drop-zone-drag-pdf", "Drag a PDF over", move || {
                drop.enter(vec![ComposerFile::new("q3-churn.pdf", "application/pdf", 3_400_000)]);
            }))
            .child(button("drop-zone-drag-many", "Drag 6 images over", move || {
                drop.enter(
                    (1..=6)
                        .map(|i| ComposerFile::new(format!("shot-{i}.png"), "image/png", 1_000))
                        .collect(),
                );
            }))
            .child(button("drop-zone-leave", "Leave", move || drop.leave()))
            .child(button("drop-zone-drop", "Drop", move || {
                let over = drop.over().unwrap_or_default();
                drop.land(over, FileSource::Drop);
            }));
        let states = div()
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
            .gap(16.0)
            .child(fixed(DropState::Accept(3), rules.clone()))
            .child(fixed(DropState::Reject(RejectReason::Type, 1), rules.clone()))
            .child(fixed(DropState::Reject(RejectReason::Count, 6), rules));
        let page_drop = FileDrop::new();
        let page = div()
            .position(Position::Relative)
            .height(180.0)
            .radius(move || c.get().radius.xl)
            .overflow(Overflow::Hidden)
            .background(move || c.get().surface)
            .child(
                div()
                    .padding(16.0)
                    .display(Display::Flex)
                    .gap(8.0)
                    .child(button("drop-zone-page-drag", "Drag a file over the page", move || {
                        page_drop.enter(vec![ComposerFile::new("notes.md", "text/markdown", 2_000)]);
                    }))
                    .child(button("drop-zone-page-leave", "Leave", move || page_drop.leave())),
            )
            .child(crate::composer::drop_zone_page(
                DropZoneProps::default()
                    .drop(page_drop)
                    .labels(DropZoneLabels::default().hint("Anywhere on the page".to_owned())),
            ));
        page_frame(
            "Drop zone",
            "Files dragged over a region are told before the drop whether they will be taken; refusals come back with \
             a reason.",
            [
                example(
                    "Drop zone",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(12.0)
                        .child(zone)
                        .child(controls),
                ),
                example("Accept and reject", states),
                example("Full page", page),
            ],
        )
    })
    .into_element()
}

/// An overlay held in `state`, over a card.
fn fixed(state: DropState, rules: FileRules) -> gui::Div {
    let c = use_chatcn();
    div()
        .position(Position::Relative)
        .height(128.0)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .child(drop_zone_overlay(
            move || state.clone(),
            rules,
            DropZoneLabels::default(),
        ))
}

/// A small outline button.
fn button(name: &'static str, label: &'static str, f: impl Fn() + 'static) -> shadcn::Button {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .child(text(label))
        .on_click(move |_| f())
}

/// Drag a PDF over (taken), drag six images (refused: count), drop.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("idle")?;
    crate::gallery::click_named(s, "drop-zone-drag-pdf")?;
    s.wait(std::time::Duration::from_millis(200));
    s.frame("accepting")?;
    crate::gallery::click_named(s, "drop-zone-drag-many")?;
    s.wait(std::time::Duration::from_millis(200));
    s.frame("refusing")?;
    crate::gallery::click_named(s, "drop-zone-drop")?;
    s.frame("dropped")?;
    crate::gallery::click_named(s, "drop-zone-page-drag")?;
    s.wait(std::time::Duration::from_millis(200));
    s.frame("page")?;
    Ok(())
}
