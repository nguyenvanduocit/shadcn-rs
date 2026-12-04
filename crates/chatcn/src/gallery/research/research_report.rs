//! Research report: a long report with a contents list that follows the reader, citations and export.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text_bound};

use crate::gallery::{click_named, example, page_frame};
use crate::research::{ReportBlock, ReportSection, ReportSource, ResearchReportProps, research_report};
use crate::theme::use_chatcn;

/// The report's sources.
#[must_use]
pub fn sources() -> Vec<ReportSource> {
    let s = |t: &str, u: &str| ReportSource::new(t, u);
    vec![
        s(
            "The Elements of Typographic Style",
            "https://typography.example/elements",
        )
        .snippet(Some(
            "Anything from 45 to 75 characters is widely regarded as a satisfactory length of line, and 66 is ideal."
                .to_owned(),
        ))
        .quote(Some("66 is ideal".to_owned())),
        s(
            "WCAG 2.2: Visual presentation",
            "https://www.w3.org/WAI/WCAG22/visual-presentation",
        ),
        s(
            "The effects of line length on reading online news",
            "https://usability.example/line-length",
        ),
        s(
            "Reading online text: line length and comprehension",
            "https://journals.example/reading-online",
        ),
        s("Readers prefer medium line lengths", "https://ux.example/medium-lines"),
        s("Eye movements and line returns", "https://vision.example/line-returns"),
        s(
            "Comprehension across line lengths",
            "https://psych.example/comprehension",
        ),
        s("Line returns cost time", "https://reading.example/returns"),
    ]
}

/// The report's sections.
#[must_use]
pub fn sections() -> Vec<ReportSection> {
    vec![
        ReportSection::new(
            "summary",
            "Summary",
            vec![
                "The common advice of 45 to 75 characters per line comes from print, where 66 characters is often \
                 called ideal [1]. Accessibility guidance sets a ceiling rather than a target: no more than 80 \
                 characters for Latin scripts [2]."
                    .into(),
                "Screen studies complicate the picture. Several experiments found that long lines of 95 to 100 \
                 characters were read faster [3, 4], yet comprehension did not improve and readers preferred shorter \
                 lines [4]. Speed alone is a poor goal for interface text, so comfort and preference should carry more \
                 weight."
                    .into(),
                ReportBlock::List {
                    ordered: false,
                    items: vec![
                        "**Comfort:** readers prefer medium lines and find them easier to follow [4, 5].".to_owned(),
                        "**Speed:** long lines can be read slightly faster on screen, mostly because there are fewer \
                         line returns [3, 8]."
                            .to_owned(),
                        "**Comprehension:** most studies find no reliable difference between short and long lines [4, 7]."
                            .to_owned(),
                    ],
                },
            ],
        ),
        ReportSection::new(
            "typographers",
            "What typographers recommend",
            vec![
                "Book typography settled on a measure of about 66 characters [1]. The range is wide because type size, \
                 leading and the reader's task all move it."
                    .into(),
                ReportBlock::Quote("Anything from 45 to 75 characters is widely regarded as satisfactory.".to_owned()),
            ],
        ),
        ReportSection::new(
            "screens",
            "What the screen studies found",
            vec![
                ReportBlock::Table {
                    head: vec!["Study".to_owned(), "Fastest".to_owned(), "Preferred".to_owned()],
                    rows: vec![
                        vec!["Online news [3]".to_owned(), "95 cpl".to_owned(), "55 cpl".to_owned()],
                        vec!["Reading online [4]".to_owned(), "100 cpl".to_owned(), "70 cpl".to_owned()],
                    ],
                },
                "Every line return is a long eye movement that often lands slightly off and needs a correction [6], \
                 so fewer returns save time."
                    .into(),
            ],
        ),
        ReportSection::new(
            "recommendations",
            "Recommendations for interfaces",
            vec![ReportBlock::List {
                ordered: true,
                items: vec![
                    "Cap prose at about `68ch`.".to_owned(),
                    "Let code and tables use the full width.".to_owned(),
                    "Test with readers, not only timings.".to_owned(),
                ],
            }],
        ),
    ]
}

/// The report's props.
#[must_use]
pub fn report() -> ResearchReportProps {
    ResearchReportProps::new("How long should a line of text be on screen?", sections())
        .dek(Some(
            "Print typography and screen studies agree more than they seem to. Long lines read slightly faster, \
             shorter lines are preferred and understood just as well, so interfaces should default to about 65 \
             characters."
                .to_owned(),
        ))
        .sources(sources())
        .sources_read(Some(64))
        .date(Some("Oct 21, 2026".to_owned()))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let said = Signal::new(String::new());
        let demo = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(
                div()
                    .height(680.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(research_report(move || {
                        report()
                            .on_download(move |name, md| said.set(format!("Download {name}: {} bytes", md.len())))
                            .on_open(move |url| said.set(format!("Open {url}")))
                    })),
            )
            .child(
                text_bound(move || said.get())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
            );
        page_frame(
            "Research report",
            "A long report with a table of contents that follows you, citations and export.",
            [example("Report", demo)],
        )
    })
    .into_element()
}

/// Jump to a section from the contents.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("top")?;
    let links: Vec<gui::Bounds> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("research-report-contents-link"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .collect();
    if let Some(b) = links.get(2) {
        s.click(b.x + b.width / 2.0, b.y + b.height / 2.0);
        s.settle()?;
        s.frame("jumped")?;
    } else {
        click_named(s, "research-report-copy")?;
    }
    Ok(())
}
