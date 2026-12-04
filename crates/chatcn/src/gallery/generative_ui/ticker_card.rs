//! Ticker card: a stock quote, crypto with compact watchlist rows, and every state.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::{example, page_frame};
use crate::generative_ui::{MarketState, TickerCardProps, TickerLayout, TickerMarket, TickerPoint, ticker_card};

/// A walk of `n` points from `start` to `end`, wobbling by `wobble`, seeded by `seed` (a fixed shape, not random).
fn walk(n: usize, start: f64, end: f64, wobble: f64, seed: u32) -> Vec<TickerPoint> {
    let last = f64::from(u32::try_from(n.saturating_sub(1).max(1)).unwrap_or(1));
    (0..n)
        .map(|i| {
            let x = f64::from(u32::try_from(i).unwrap_or(0));
            let t = x / last;
            let w = (x * 0.7 + f64::from(seed)).sin() * 0.6 + (x * 0.23 + f64::from(seed) * 2.0).cos() * 0.4;
            TickerPoint::value(start + (end - start) * t + w * wobble * (1.0 - t * 0.3))
        })
        .collect()
}

/// Fieldnote's stock, closed for the day.
#[must_use]
pub fn fldn() -> TickerCardProps {
    TickerCardProps::new("FLDN", Some(189.84))
        .name(Some("Fieldnote Systems Inc.".to_owned()))
        .exchange(Some("NASDAQ".to_owned()))
        .previous_close(Some(186.12))
        .series(vec![
            ("1D".to_owned(), walk(78, 185.6, 189.84, 1.2, 1)),
            ("5D".to_owned(), walk(60, 181.0, 189.84, 2.0, 2)),
            ("1M".to_owned(), walk(22, 172.0, 189.84, 3.0, 3)),
        ])
        .market(Some(TickerMarket {
            state: MarketState::Closed,
            label: Some("Closed at 16:00 EDT".to_owned()),
        }))
        .updated(Some("Oct 23".to_owned()))
}

fn btc() -> TickerCardProps {
    TickerCardProps::new("BTC", Some(65_951.0))
        .name(Some("Bitcoin".to_owned()))
        .exchange(Some("Coinbase".to_owned()))
        .ranges(vec![
            "24H".to_owned(),
            "7D".to_owned(),
            "1M".to_owned(),
            "1Y".to_owned(),
        ])
        .series(vec![("24H".to_owned(), walk(90, 67_276.0, 65_951.0, 300.0, 4))])
        .decimals(Some(0))
        .market(Some(TickerMarket {
            state: MarketState::Open,
            label: Some("Trading 24/7".to_owned()),
        }))
        .updated(Some("Updated 14:05 UTC".to_owned()))
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let eurusd = TickerCardProps::new("EURUSD", Some(1.0842))
        .name(Some("Euro to US dollar".to_owned()))
        .previous_close(Some(1.086))
        .series(vec![("1D".to_owned(), walk(8, 1.086, 1.0842, 0.0008, 5))])
        .layout(TickerLayout::Compact);
    page_frame(
        "Ticker card",
        "A quote with its change in words, a price line to scrub, ranges and the market's state.",
        [
            example("Stock quote", ticker_card(fldn())),
            example(
                "Crypto and compact rows",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(div().flex_grow(1.0).flex_basis(320.0).child(ticker_card(btc())))
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(8.0)
                            .child(ticker_card(btc().layout(TickerLayout::Compact)))
                            .child(ticker_card(fldn().layout(TickerLayout::Compact)))
                            .child(ticker_card(eurusd)),
                    ),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(ticker_card(TickerCardProps::new("FLDN", None).loading(true)))
                    .child(ticker_card(
                        TickerCardProps::new("FLDN", None)
                            .error(Some("Rate limit reached. Try again in a minute.".to_owned()))
                            .on_retry(|| {}),
                    ))
                    .child(ticker_card(
                        fldn()
                            .price(Some(181.2))
                            .stale(Some("Delayed 15 min".to_owned()))
                            .default_range(Some("1Y".to_owned())),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Picks the stock's 5D range.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "ticker-card-range")?;
    s.frame("range")?;
    Ok(())
}
