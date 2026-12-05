//! Crawl progress gallery.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{CrawlPage, CrawlPageState, CrawlProgressProps, CrawlStatus, crawl_progress};

const SECTIONS: [&str; 4] = ["guides", "api", "docs", "changelog"];
const LEAVES: [&str; 4] = ["setup", "examples", "limits", "faq"];

/// A docs site three links deep: `fetched` pages are fetched (in breadth order), a few skipped or failed.
fn site(fetched: usize) -> Vec<CrawlPage> {
    let mut pages = vec![CrawlPage::new("/", "/", 0)];
    for s in SECTIONS {
        pages.push(CrawlPage::new(format!("/{s}"), format!("/{s}"), 1).parent(Some("/".into())));
        for l in LEAVES {
            pages.push(CrawlPage::new(format!("/{s}/{l}"), format!("/{s}/{l}"), 2).parent(Some(format!("/{s}"))));
        }
    }
    for s in SECTIONS.iter().take(2) {
        for l in LEAVES.iter().take(3) {
            let id = format!("/{s}/{l}/more");
            pages.push(CrawlPage::new(id.clone(), id, 3).parent(Some(format!("/{s}/{l}"))));
        }
    }
    pages.sort_by_key(|p| p.depth);
    let mut secs = 0_u64;
    for (i, p) in pages.iter_mut().enumerate() {
        if i >= fetched {
            break;
        }
        secs = secs.saturating_add(3);
        p.at = Some(Duration::from_secs(secs));
        p.state = match p.url.as_str() {
            "/docs/faq" => CrawlPageState::Skipped,
            "/api/limits" => CrawlPageState::Skipped,
            "/changelog/examples" => CrawlPageState::Failed,
            _ => CrawlPageState::Fetched,
        };
        p.reason = match p.url.as_str() {
            "/docs/faq" => Some("Same page as /faq (canonical)".into()),
            "/api/limits" => Some("Blocked by robots.txt".into()),
            "/changelog/examples" => Some("Server answered 500".into()),
            _ => None,
        };
    }
    if let Some(p) = pages.get_mut(fetched) {
        p.state = CrawlPageState::Fetching;
    }
    pages
}

/// A live crawl, then finished, queued and unreachable.
pub fn render() -> Element {
    let status = Signal::new(CrawlStatus::Crawling);
    page_frame(
        "Crawl progress",
        "Follow a website crawl ring by ring, with the reason beside every skipped page.",
        [
            example(
                "Crawling, with pause and stop",
                crawl_progress(move || {
                    CrawlProgressProps::default()
                        .root("docs.harbourline.example".into())
                        .pages(site(18))
                        .status(status.get())
                        .on_pause(move || status.set(CrawlStatus::Paused))
                        .on_resume(move || status.set(CrawlStatus::Crawling))
                        .on_stop(move || status.set(CrawlStatus::Done))
                }),
            ),
            example(
                "Finished",
                crawl_progress(
                    CrawlProgressProps::default()
                        .root("docs.harbourline.example".into())
                        .pages(site(99))
                        .status(CrawlStatus::Done),
                ),
            ),
            example(
                "Queued",
                crawl_progress(
                    CrawlProgressProps::default()
                        .root("handbook.tidegate.example".into())
                        .pages(vec![CrawlPage::new("/", "/", 0)])
                        .max_depth(Some(3))
                        .status(CrawlStatus::Idle),
                ),
            ),
            example(
                "Unreachable",
                crawl_progress(
                    CrawlProgressProps::default()
                        .root("intranet.tidegate.example".into())
                        .pages(vec![
                            CrawlPage::new("/", "/", 0)
                                .state(CrawlPageState::Failed)
                                .reason(Some("Address did not resolve".into())),
                        ])
                        .status(CrawlStatus::Error)
                        .error(Some(
                            "The start page did not resolve. Check the address or allow the crawler on the intranet, then retry."
                                .into(),
                        ))
                        .on_retry(|| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Pause, then resume.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("crawling")?;
    click_named(s, "crawl-progress-pause")?;
    s.frame("paused")?;
    click_named(s, "crawl-progress-resume")?;
    s.frame("resumed")?;
    Ok(())
}
