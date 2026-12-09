//! Control glow gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            let state = gui::Signal::new(ControlGlowState::Agent);
            [example(
                "Agent takeover",
                div()
                    .height(200.0)
                    .position(Position::Relative)
                    .child(sample_screen())
                    .child(control_glow(move || {
                        ControlGlowProps::default()
                            .state(state.get())
                            .on_stop(Some(gui::Callback::new(move |()| state.set(ControlGlowState::User))))
                    })),
            )]
        };
        crate::gallery::page_frame("Control glow", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "control-glow-action")?;
    s.frame("takeover")?;
    s.wait(Duration::from_secs(2));
    s.frame("cleared")?;
    Ok(())
}
