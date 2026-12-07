//! Deck generator gallery.

use std::collections::BTreeMap;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::writing::{
    DeckExportFile, DeckGeneratorProps, DeckLayout, DeckOutlineItem, DeckSlide, DeckStat, DeckStatus, DeckTheme,
    deck_generator,
};

fn outline() -> Vec<DeckOutlineItem> {
    vec![
        DeckOutlineItem::new("s1", "Offline sync, ready to roll out"),
        DeckOutlineItem::new("s2", "Where the beta landed"),
        DeckOutlineItem::new("s3", "What still fails"),
        DeckOutlineItem::new("s4", "The fix: compress on the device"),
        DeckOutlineItem::new("s5", "Rollout"),
        DeckOutlineItem::new("s6", "What inspectors said"),
    ]
}

fn slides() -> BTreeMap<String, DeckSlide> {
    let s = |id: &str, slide: DeckSlide| (id.to_owned(), slide);
    [
        s(
            "s1",
            DeckSlide::new(DeckLayout::Title)
                .title("Offline sync, ready to roll out")
                .body("Field inspections · Q4 review"),
        ),
        s(
            "s2",
            DeckSlide::new(DeckLayout::Stats)
                .title("Where the beta landed")
                .stats(vec![
                    DeckStat::new("1,140", "inspectors in the beta"),
                    DeckStat::new("0.6 %", "sync failures, from 4.1 %"),
                    DeckStat::new("4", "regions"),
                ]),
        ),
        s(
            "s3",
            DeckSlide::new(DeckLayout::Bullets)
                .title("What still fails")
                .bullets(vec![
                    "Photo uploads over 12 MB on 3G".into(),
                    "Retries that start before the queue drains".into(),
                    "Text records sync fine".into(),
                    "No data was lost in the beta".into(),
                ]),
        ),
        s(
            "s4",
            DeckSlide::new(DeckLayout::Split)
                .title("The fix: compress on the device")
                .body("2,048 px on the long edge, original kept until the upload is confirmed.")
                .bullets(vec!["Typical photo under 1.5 MB".into(), "Ships in 3.8".into()])
                .image("An inspector's phone showing a photo uploading over a weak signal"),
        ),
        s(
            "s5",
            DeckSlide::new(DeckLayout::Statement)
                .title("10 % on the 16th, everyone else two weeks later if failures stay under 1 %."),
        ),
        s(
            "s6",
            DeckSlide::new(DeckLayout::Quote)
                .title("“I stopped writing things on paper first.”")
                .body("Inspector, Northern region"),
        ),
    ]
    .into_iter()
    .collect()
}

/// A finished deck with themes, layouts and export, then the outline, drafting, an error and an empty deck.
pub fn render() -> Element {
    let deck = Signal::new(slides());
    let title = "Offline sync rollout";
    page_frame(
        "Deck generator",
        "An outline drafted into slides, one at a time.",
        [
            example(
                "Drafted",
                deck_generator(move || {
                    DeckGeneratorProps::new(title, outline())
                        .slides(deck.get())
                        .status(DeckStatus::Done)
                        .on_layout_change(move |id, layout| {
                            deck.update(|d| {
                                if let Some(s) = d.get_mut(&id) {
                                    s.layout = layout;
                                }
                            });
                        })
                        .on_regenerate(|_| {})
                        .on_export(|job| {
                            job.progress(1.0);
                            job.resolve(DeckExportFile::new("offline-sync-rollout.pdf").size(Some("2.4 MB".into())));
                        })
                }),
            ),
            example(
                "Outline",
                deck_generator(
                    DeckGeneratorProps::new(title, outline())
                        .status(DeckStatus::Outline)
                        .on_generate(|| {}),
                ),
            ),
            example(
                "Drafting slide 4",
                deck_generator(
                    DeckGeneratorProps::new(title, outline())
                        .slides({
                            let mut d = slides();
                            d.retain(|k, _| k.as_str() < "s4");
                            d.insert(
                                "s4".into(),
                                DeckSlide::new(DeckLayout::Split).title("The fix: compress on the device"),
                            );
                            d
                        })
                        .drafting_id(Some("s4".into()))
                        .status(DeckStatus::Generating),
                )
                .default_theme(DeckTheme::Serif),
            ),
            example(
                "A slide that failed",
                deck_generator(
                    DeckGeneratorProps::new(title, outline())
                        .slides({
                            let mut d = slides();
                            d.remove("s3");
                            d
                        })
                        .errors(BTreeMap::from([(
                            "s3".to_owned(),
                            "The model stopped partway. Try again, or shorten the outline line.".to_owned(),
                        )]))
                        .status(DeckStatus::Error)
                        .on_regenerate(|_| {}),
                )
                .default_selected(Some("s3".into()))
                .default_theme(DeckTheme::Contrast),
            ),
            example(
                "No outline yet",
                deck_generator(DeckGeneratorProps::new(title, Vec::new())),
            ),
        ],
    )
    .into_element()
}

/// Pick a slide, change its layout, then export.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "deck-generator-thumb")?;
    s.frame("picked")?;
    click_named(s, "deck-generator-export")?;
    s.frame("exported")?;
    Ok(())
}
