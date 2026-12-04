//! Card carousel: places to work from, a search that is still loading and one with no results.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{CardCarouselProps, CarouselItem, card_carousel};

/// A café: name, line, rating, reviews, facts, badge, and its picture's two colours.
type Cafe = (
    &'static str,
    &'static str,
    f64,
    u64,
    &'static [&'static str],
    Option<&'static str>,
    [u8; 3],
    [u8; 3],
);

/// Six cafés.
#[must_use]
pub fn places() -> Vec<CarouselItem> {
    let rows: [Cafe; 6] = [
        (
            "Sightglass",
            "Coffee bar, SoMa",
            4.6,
            2100,
            &["0.4 km", "Open until 19:00"],
            Some("Best Wi-Fi"),
            [120, 72, 48],
            [40, 28, 24],
        ),
        (
            "Saint Frank",
            "Coffee, Russian Hill",
            4.7,
            1300,
            &["1.8 km", "Quiet"],
            None,
            [168, 112, 72],
            [64, 40, 32],
        ),
        (
            "Ritual Coffee",
            "Roaster, Mission",
            4.4,
            1900,
            &["2.1 km", "Outlets at every table"],
            None,
            [40, 72, 88],
            [24, 24, 32],
        ),
        (
            "The Mill",
            "Bakery and coffee, NoPa",
            4.5,
            2800,
            &["3.0 km"],
            None,
            [72, 104, 56],
            [32, 40, 24],
        ),
        (
            "Andytown",
            "Coffee, Outer Sunset",
            4.6,
            980,
            &["7.2 km", "Ocean view"],
            None,
            [96, 120, 144],
            [32, 40, 56],
        ),
        (
            "Linea Caffe",
            "Espresso bar, Mission",
            4.5,
            640,
            &["2.4 km"],
            None,
            [144, 96, 64],
            [48, 32, 24],
        ),
    ];
    rows.iter()
        .enumerate()
        .map(|(i, (title, sub, rating, reviews, meta, badge, a, b))| {
            CarouselItem::new(format!("place-{i}"), *title)
                .subtitle(Some((*sub).to_owned()))
                .rating(Some(*rating))
                .reviews(Some(*reviews))
                .meta(meta.iter().map(|m| (*m).to_owned()).collect())
                .badge(badge.map(str::to_owned))
                .image(picture(224, 168, *a, *b))
        })
        .collect()
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Card carousel",
        "Results in a rail that snaps card by card; the arrows page it and stop at either end.",
        [
            example(
                "Results carousel",
                card_carousel(
                    CardCarouselProps::new(places())
                        .title(Some("Places to work from this afternoon".to_owned()))
                        .description(Some("Within 8 km of the office, sorted by Wi-Fi reviews".to_owned()))
                        .on_select(|_, _| {}),
                ),
            ),
            example(
                "Loading and empty",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(card_carousel(
                        CardCarouselProps::default()
                            .title(Some("Searching hotels near the venue".to_owned()))
                            .loading(true),
                    ))
                    .child(card_carousel(
                        CardCarouselProps::default()
                            .title(Some("Hotels under $200 near the venue".to_owned()))
                            .empty(Some("No hotels under $200 within 2 km. Try a wider radius.".to_owned())),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Pages the rail forward and back.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "card-carousel-next")?;
    s.frame("paged")?;
    click_named(s, "card-carousel-previous")?;
    s.frame("back")?;
    Ok(())
}
