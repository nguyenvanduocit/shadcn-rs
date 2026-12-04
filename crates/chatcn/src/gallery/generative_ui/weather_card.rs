//! Weather card: a forecast, a loading skeleton and a failed lookup.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::{example, page_frame};
use crate::generative_ui::{WeatherCardProps, WeatherCondition as W, WeatherDay, WeatherHour, weather_card};

/// A spring day in Lisbon.
#[must_use]
pub fn lisbon() -> WeatherCardProps {
    let hours = [
        ("Now", 21.0, W::PartlyCloudy, 10.0),
        ("15:00", 22.0, W::PartlyCloudy, 10.0),
        ("16:00", 22.0, W::Cloudy, 20.0),
        ("17:00", 21.0, W::Cloudy, 40.0),
        ("18:00", 19.0, W::Rain, 60.0),
        ("19:00", 18.0, W::Rain, 50.0),
        ("20:00", 17.0, W::Cloudy, 20.0),
        ("21:00", 16.0, W::ClearNight, 0.0),
    ];
    let days = [
        ("Today", 14.0, 24.0, W::PartlyCloudy, 40.0),
        ("Tue", 12.0, 19.0, W::Rain, 80.0),
        ("Wed", 11.0, 18.0, W::Storm, 70.0),
        ("Thu", 13.0, 21.0, W::Cloudy, 20.0),
        ("Fri", 15.0, 25.0, W::Clear, 0.0),
        ("Sat", 16.0, 27.0, W::Clear, 0.0),
        ("Sun", 15.0, 23.0, W::Wind, 10.0),
    ];
    WeatherCardProps::new("Lisbon, Portugal")
        .updated(Some("Updated 14:05".to_owned()))
        .temp(Some(21.0))
        .high(Some(24.0))
        .low(Some(14.0))
        .feels_like(Some(20.0))
        .condition(Some(W::PartlyCloudy))
        .humidity(Some(62.0))
        .wind(Some("14 km/h NW".to_owned()))
        .hourly(
            hours
                .iter()
                .map(|(t, d, w, p)| WeatherHour::new(*t, *d).condition(Some(*w)).precip(Some(*p)))
                .collect(),
        )
        .daily(
            days.iter()
                .map(|(d, l, h, w, p)| WeatherDay::new(*d, *l, *h).condition(Some(*w)).precip(Some(*p)))
                .collect(),
        )
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Weather card",
        "Now, the next hours and a week of ranges on one shared scale.",
        [
            example("Forecast", weather_card(lisbon())),
            example(
                "Loading and error",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(weather_card(WeatherCardProps::new("Lisbon, Portugal").loading(true)))
                    .child(weather_card(
                        WeatherCardProps::new("Atlantis")
                            .error(Some(
                                "No forecast for this place. Check the name and try again.".to_owned(),
                            ))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// The page as it loads.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
