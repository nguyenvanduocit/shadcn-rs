//! Map placeholder: two venues on their seeded street patterns, a skeleton and a place known only by its address.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{MapPlaceholderProps, map_placeholder};

fn pair(a: MapPlaceholderProps, b: MapPlaceholderProps) -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(16.0)
        .child(div().flex_grow(1.0).flex_basis(300.0).child(map_placeholder(a)))
        .child(div().flex_grow(1.0).flex_basis(300.0).child(map_placeholder(b)))
}

/// Moscone Center West.
#[must_use]
pub fn moscone() -> MapPlaceholderProps {
    MapPlaceholderProps::new("Moscone Center West")
        .address(Some("800 Howard St, San Francisco, CA 94103".to_owned()))
        .lat(Some(37.7842))
        .lng(Some(-122.4016))
        .meta(vec![
            "Conference venue".to_owned(),
            "12 min walk from your hotel".to_owned(),
        ])
        .on_open_url(|_| {})
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Map placeholder",
        "A place on a street pattern drawn from its coordinates, with directions and its address to copy.",
        [
            example(
                "Location cards",
                pair(
                    moscone(),
                    MapPlaceholderProps::new("Tsukiji Outer Market")
                        .address(Some("4 Chome-16-2 Tsukiji, Chuo City, Tokyo".to_owned()))
                        .lat(Some(35.6655))
                        .lng(Some(139.7707))
                        .meta(vec!["Opens 05:00".to_owned(), "Closed Sundays".to_owned()]),
                ),
            ),
            example(
                "Loading and address only",
                pair(
                    MapPlaceholderProps::new("").loading(true),
                    MapPlaceholderProps::new("Somewhere on Valencia St, San Francisco")
                        .address(Some("Valencia St, San Francisco, CA".to_owned())),
                ),
            ),
        ],
    )
    .into_element()
}

/// Copies the first address.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "map-placeholder-copy")?;
    s.frame("copied")?;
    Ok(())
}
