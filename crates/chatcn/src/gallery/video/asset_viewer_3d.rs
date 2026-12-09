//! Gallery for 3d asset viewer.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{AssetViewer3dProps, asset_viewer_3d, lathe_mesh};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "3D asset viewer",
        "Orbit a triangle mesh, change shading and request a turntable export.",
        [example(
            "Interactive preview",
            asset_viewer_3d(
                AssetViewer3dProps::default()
                    .mesh(Some(lathe_mesh(
                        &[(0.0, -0.8), (0.7, -0.5), (0.8, 0.2), (0.3, 0.7), (0.0, 0.8)],
                        24,
                    )))
                    .alt("Turned ceramic vessel".into()),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("mesh")?;
    click_named(s, "asset-viewer-3d-mode")?;
    s.frame("wireframe")?;
    Ok(())
}
