//! Gallery for seat-manager.
use crate::gallery::{example, page_frame};
use crate::settings::{SeatManagerProps, SeatMember, seat_manager};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    seat_manager(SeatManagerProps::default().seats(3).members(vec![
            SeatMember::default()
                .id("m1".into())
                .email("sam@example.test".into())
                .role("Member".into()),
        ]))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Seat-manager", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
