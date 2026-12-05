//! Latency histogram: 640 requests against a 2 s target with a drill down, then compact rows per route, no target,
//! a few requests and none.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::observability::{labelled, wobble};
use crate::gallery::{click_named, example, page_frame};
use crate::observability::{LatencyHistogramProps, LatencySample, LatencyVariant, latency_histogram};

/// `n` requests around `typical` ms with a long tail.
pub(crate) fn samples(seed: u32, n: u32, typical: f64) -> Vec<LatencySample> {
    (0..n)
        .map(|i| {
            let a = wobble(seed, i);
            let b = wobble(seed.wrapping_add(7), i);
            let tail = if b > 0.92 { 1.0 + (b - 0.92) * 60.0 } else { 1.0 };
            let ms = typical * (0.4 + a * 1.2) * tail;
            LatencySample::new(format!("req_{seed}{i:04}"), ms.round()).label(if i % 3 == 0 {
                "POST /chat"
            } else {
                "POST /answer"
            })
        })
        .collect()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let routes = ["/chat", "/search", "/summarize"];
        let mut rows = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .width(480.0);
        for (k, route) in routes.into_iter().enumerate() {
            let seed = u32::try_from(k).unwrap_or(0).saturating_add(10);
            rows = rows.child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(12.0)
                    .child(gui::text(route).width(96.0).text_size(13.0))
                    .child(
                        div().flex_grow(1.0).child(latency_histogram(
                            LatencyHistogramProps::new(samples(seed, 200, 700.0 + 300.0 * f64::from(seed % 3)))
                                .variant(LatencyVariant::Compact)
                                .max_ms(Some(6_000.0)),
                        )),
                    ),
            );
        }
        page_frame(
            "Latency histogram",
            "The latency distribution with p50, p90 and p99 and a target zone; pick a bin to list its requests.",
            [
                example(
                    "Against a 2 s target",
                    div().width(760.0).child(latency_histogram(
                        LatencyHistogramProps::new(samples(1, 640, 900.0))
                            .target(Some(2_000.0))
                            .on_open(|_| {}),
                    )),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(24.0)
                        .width(760.0)
                        .child(labelled("Compact rows per route", rows))
                        .child(labelled(
                            "No target",
                            latency_histogram(LatencyHistogramProps::new(samples(4, 300, 600.0))),
                        ))
                        .child(labelled(
                            "Few",
                            latency_histogram(LatencyHistogramProps::new(samples(5, 6, 600.0)).height(80.0)),
                        ))
                        .child(labelled(
                            "None",
                            latency_histogram(LatencyHistogramProps::default().height(80.0)),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Pick a bin.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "latency-histogram-bin")?;
    s.frame("a bin picked")?;
    Ok(())
}
