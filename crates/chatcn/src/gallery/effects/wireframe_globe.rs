//! Wireframe globe examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Wireframe globe",
        "Project graticules, geographic markers, and great-circle routes.",
        [
            example(
                "Preview",
                wireframe_globe(
                    WireframeGlobeProps::default()
                        .markers(vec![
                            GlobeMarker {
                                id: "fra".into(),
                                lat: 50.1,
                                lon: 8.7,
                                label: Some("Frankfurt".into()),
                                active: true,
                            },
                            GlobeMarker {
                                id: "iad".into(),
                                lat: 39.0,
                                lon: -77.5,
                                label: Some("Dulles".into()),
                                active: false,
                            },
                        ])
                        .routes(vec![("fra".into(), "iad".into())]),
                ),
            ),
            example(
                "Alternate state",
                wireframe_globe(
                    WireframeGlobeProps::default()
                        .variant(GlobeVariant::Dots)
                        .backface(GlobeBackface::Hidden)
                        .grid_step(20)
                        .speed(0.0),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "wireframe-globe-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
