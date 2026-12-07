//! Summary length gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::writing::{SummaryLengthProps, SummaryLevel, summary_length};

const TLDR: &str = "A lapsed TLS certificate on the payments proxy took checkout down for 47 minutes on 21 October; \
                    about 3,800 orders were lost.";
const BRIEF: &str = "Checkout failed for 47 minutes on 21 October when the TLS certificate on the payments proxy \
                     expired at 09:12 UTC. Auto renewal had been failing silently since the proxy moved clusters in \
                     August.\n\nAbout 3,800 orders were lost. Ines Okafor renewed the certificate by hand at 09:59, \
                     and certificate expiry now pages on call 14 days ahead.";
const STANDARD: &str = "Checkout failed for 47 minutes on 21 October. The TLS certificate on the payments proxy \
                        expired at 09:12 UTC, and every card payment after that was refused at the proxy.\n\nAuto \
                        renewal had been failing silently since the proxy moved clusters in August: the renewal job \
                        still pointed at the old cluster and its failures went to a channel nobody read.\n\nAbout \
                        3,800 orders were lost. Ines Okafor renewed the certificate by hand at 09:59. Certificate \
                        expiry now pages on call 14 days ahead, and renewal failures page at once.";

fn levels() -> Vec<SummaryLevel> {
    vec![
        SummaryLevel::new("tldr", "TL;DR").text(TLDR),
        SummaryLevel::new("brief", "Brief").text(BRIEF),
        SummaryLevel::new("standard", "Standard").text(STANDARD),
        SummaryLevel::new("detailed", "Detailed").text(format!(
            "{STANDARD}\n\nTimeline: 09:12 the certificate expires; 09:15 the first alert on checkout errors; 09:31 \
             the proxy is found to refuse handshakes; 09:59 a new certificate is installed by hand; 10:04 checkout \
             recovers. Follow ups: move renewal into the proxy's own deploy, alert on renewal failures, and add a \
             synthetic checkout every minute."
        )),
    ]
}

/// The four lengths of a postmortem, a length being written, a failed one with Retry, disabled, and three stops.
pub fn render() -> Element {
    let source = Some("Postmortem: checkout outage on 21 October · 14 pages".to_owned());
    let failed = Signal::new(Some(
        "The detailed version needs the full 14 pages, and the source upload stopped at page 9. Upload the rest, \
         then retry."
            .to_owned(),
    ));
    let mut writing = levels();
    if let Some(l) = writing.get_mut(2) {
        l.text = None;
        l.words = None;
    }
    if let Some(l) = writing.get_mut(3) {
        l.text = None;
        l.words = None;
    }
    let mut three = levels();
    three.remove(2);
    page_frame(
        "Summary length",
        "One summary at several lengths on a stepped ruler.",
        [
            example(
                "Postmortem",
                summary_length(SummaryLengthProps::new(levels()).source(source)).default_value("brief".into()),
            ),
            example(
                "Writing a longer length",
                summary_length(SummaryLengthProps::new(writing)).default_value("standard".into()),
            ),
            example(
                "A length failed",
                summary_length(move || {
                    let mut l = levels();
                    if let Some(d) = l.get_mut(3) {
                        d.text = None;
                        d.words = None;
                        d.error = failed.get();
                    }
                    SummaryLengthProps::new(l).on_retry(move |_| failed.set(None))
                })
                .default_value("detailed".into()),
            ),
            example(
                "Disabled while the source changes",
                summary_length(SummaryLengthProps::new(levels()).disabled(true)),
            ),
            example(
                "Three stops",
                summary_length(SummaryLengthProps::new(three)).default_value("detailed".into()),
            ),
        ],
    )
    .into_element()
}

/// Pick the detailed length, then retry the failed one.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "summary-length-retry")?;
    s.frame("retried")?;
    Ok(())
}
