//! Car display gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            let map = car_map(
                CarMapProps::default()
                    .distance_to_turn("0.4 mi".into())
                    .road("Turn right on Marsh Lane".into())
                    .arrival("6:40 PM".into())
                    .distance("61 mi".into())
                    .stops(vec![CarMapStop {
                        id: "charge".into(),
                        at: 0.65,
                        label: "Fast charger".into(),
                    }]),
            );
            [example(
                "Dashboard",
                car_display(
                    CarDisplayProps::default().context(true),
                    car_grid([
                        div().child(car_dock(CarDockProps::default().active(vec!["map".into()]))),
                        car_tile(CarTilePlace::Main, || false, map),
                        car_tile(CarTilePlace::Side, || false, car_action("Add stop", true, || {})),
                    ]),
                ),
            )]
        };
        crate::gallery::page_frame("Car display", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("route")?;
    Ok(())
}
