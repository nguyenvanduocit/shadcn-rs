//! Search results: web results with a view switcher, an image grid, and loading, empty and error.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};
use crate::research::{SearchDate, SearchResult, SearchResultsProps, SearchResultsVariant, search_results};

/// Six web results for the line length question.
#[must_use]
pub fn web() -> Vec<SearchResult> {
    let r = |url: &str, title: &str, site: &str, date: Option<SearchDate>, snippet: &str| {
        SearchResult::new(url, title)
            .site(Some(site.to_owned()))
            .date(date)
            .snippet(Some(snippet.to_owned()))
    };
    vec![
        r(
            "https://baymard.com/blog/line-length-readability",
            "Readability: the optimal line length",
            "Baymard Institute",
            Some(SearchDate::new(2022, 6, 14)),
            "Lines of text should be 50 to 75 characters long. When lines are too long, readers struggle to find the \
             start of the next line and lose their place.",
        ),
        r(
            "https://webtypography.net/2.1.2",
            "2.1.2 Choose a comfortable measure",
            "The Elements of Typographic Style Applied to the Web",
            None,
            "Anything from 45 to 75 characters is widely regarded as a satisfactory length of line for a \
             single-column page. The 66-character line is widely regarded as ideal.",
        ),
        r(
            "https://usabilitynews.org/the-effect-of-line-length-on-reading-online-news",
            "The effect of line length on reading online news",
            "Usability News",
            Some(SearchDate::new(2005, 7, 1)),
            "Passages with 95 characters per line were read fastest, but comprehension did not differ and \
             participants preferred shorter line lengths for reading on screens.",
        ),
        r(
            "https://w3.org/WAI/WCAG22",
            "Understanding Success Criterion 1.4.8: Visual Presentation",
            "W3C",
            Some(SearchDate::new(2023, 10, 5)),
            "Width is no more than 80 characters or glyphs (40 if CJK). Wide blocks of text make it hard to keep \
             your place when reading.",
        ),
        r(
            "https://practicaltypography.com/line-length",
            "Line length",
            "Practical Typography",
            None,
            "Line length should average 45 to 90 characters, including spaces. Longer lines are harder to read, so \
             they need more line spacing.",
        ),
    ]
}

fn images() -> Vec<SearchResult> {
    let tones: [([u8; 3], [u8; 3], &str); 6] = [
        ([40, 80, 150], [150, 200, 240], "Curved balcony bands"),
        ([20, 24, 30], [120, 130, 140], "Dark glass towers"),
        ([200, 205, 210], [240, 240, 240], "Angular white volume"),
        ([90, 96, 100], [230, 232, 235], "Towers in low fog"),
        ([60, 60, 64], [160, 160, 165], "Glass framing the sky"),
        ([120, 60, 10], [240, 170, 60], "Reflections at dusk"),
    ];
    tones
        .iter()
        .enumerate()
        .map(|(i, (a, b, title))| {
            let r =
                SearchResult::new(format!("https://unsplash.com/photos/{i}"), *title).site(Some("Unsplash".to_owned()));
            // The fourth picture is still loading: its frame holds the place.
            if i == 3 { r } else { r.image(picture(96, 72, *a, *b)) }
        })
        .collect()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let view = Signal::new(SearchResultsVariant::List);
        let demo = div().max_width(672.0).child(
            search_results(
                SearchResultsProps::new("optimal line length for reading on screens", web())
                    .total(Some(2_140))
                    .duration(Some(Duration::from_millis(420))),
            )
            .variant(view),
        );
        let grid = div().max_width(672.0).child(
            search_results(SearchResultsProps::new("stacked modular facade references", images()).total(Some(386)))
                .default_variant(SearchResultsVariant::Images),
        );
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .max_width(672.0)
            .child(search_results(
                SearchResultsProps::new("optimal line length", Vec::new()).loading(true),
            ))
            .child(search_results(SearchResultsProps::new(
                "line length studies from 1890",
                Vec::new(),
            )))
            .child(search_results(
                SearchResultsProps::new("line length", Vec::new())
                    .error(Some("The search provider did not answer in 10 s.".to_owned()))
                    .on_retry(|| {}),
            ));
        page_frame(
            "Search results",
            "Web results from a search tool as a full list, a compact list or an image grid.",
            [
                example("Web results", demo),
                example("Image grid", grid),
                example("Loading, empty and error", states),
            ],
        )
    })
    .into_element()
}

/// The list, then the compact view.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("list")?;
    click_named(s, "search-results-view")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.settle()?;
    s.frame("compact")?;
    Ok(())
}
