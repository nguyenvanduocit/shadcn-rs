//! Uptime strip: a status page of 90 days with incidents, then compact rows per service, the bars variant and the
//! states of a new service and one with no checks yet.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, NamedKey, Scenario, ScenarioError, div};

use crate::gallery::observability::{day_after_aug_1, labelled, wobble};
use crate::gallery::{click_named, example, page_frame};
use crate::observability::{UptimeDay, UptimeStatus, UptimeStripProps, UptimeVariant, uptime_strip};

/// 90 days of a service, with incidents at `(day, status, uptime, what)`.
pub(crate) fn days(seed: u32, incidents: &[(u32, UptimeStatus, f64, &str)]) -> Vec<UptimeDay> {
    (0..90_u32)
        .map(|i| {
            let latency = 600.0 + wobble(seed, i) * 360.0;
            match incidents.iter().find(|(d, ..)| *d == i) {
                Some((_, s, up, what)) => UptimeDay::new(day_after_aug_1(i), *s)
                    .uptime(*up)
                    .incident(*what)
                    .latency(latency * 1.7),
                None => UptimeDay::new(day_after_aug_1(i), UptimeStatus::Operational)
                    .uptime(100.0)
                    .latency(latency),
            }
        })
        .collect()
}

fn support() -> Vec<UptimeDay> {
    days(
        1,
        &[
            (
                12,
                UptimeStatus::Degraded,
                99.3,
                "Tool calls to the order system slowed to 9 s for 40 min.",
            ),
            (
                46,
                UptimeStatus::Outage,
                96.2,
                "Model provider outage, 55 min. Fallback took over after 4 min.",
            ),
            (
                47,
                UptimeStatus::Degraded,
                99.8,
                "Elevated retries while traffic moved back.",
            ),
            (
                81,
                UptimeStatus::Degraded,
                99.6,
                "Search index rebuild, answers cited stale articles for 20 min.",
            ),
        ],
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let rows = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(720.0)
            .child(uptime_strip(
                UptimeStripProps::new("Ticket triage", days(2, &[(20, UptimeStatus::Degraded, 99.9, "Slow")]))
                    .variant(UptimeVariant::Compact),
            ))
            .child(uptime_strip(
                UptimeStripProps::new("Invoice checks", days(3, &[(40, UptimeStatus::Outage, 97.0, "Down")]))
                    .variant(UptimeVariant::Compact),
            ));
        let fresh: Vec<UptimeDay> = (0..90_u32)
            .map(|i| {
                if i < 78 {
                    UptimeDay::new(day_after_aug_1(i), UptimeStatus::NoData)
                } else {
                    UptimeDay::new(day_after_aug_1(i), UptimeStatus::Operational).uptime(100.0)
                }
            })
            .collect();
        page_frame(
            "Uptime strip",
            "Ninety days of status: point at a day, or arrow through the strip, for its card; incidents list under it.",
            [
                example(
                    "A status page",
                    div()
                        .width(720.0)
                        .child(uptime_strip(UptimeStripProps::new("Support agent", support()))),
                ),
                example("Compact rows", rows),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(24.0)
                        .width(720.0)
                        .child(labelled(
                            "Bars, height is response time",
                            uptime_strip(
                                UptimeStripProps::new("Support agent", support()).variant(UptimeVariant::Bars),
                            ),
                        ))
                        .child(labelled(
                            "New",
                            uptime_strip(UptimeStripProps::new("Refund agent", fresh)),
                        ))
                        .child(labelled(
                            "None",
                            uptime_strip(UptimeStripProps::new("Refund agent", Vec::new())),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Arrow through the first strip.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "uptime-strip-days")?;
    s.press(NamedKey::End, gui::Modifiers::default());
    s.settle()?;
    s.frame("the last day")?;
    s.press(NamedKey::ArrowLeft, gui::Modifiers::default());
    s.settle()?;
    s.frame("a day before")?;
    Ok(())
}
