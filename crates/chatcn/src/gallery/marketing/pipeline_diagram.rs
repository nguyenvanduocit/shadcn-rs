//! Pipeline diagram gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{PipelineDiagramProps, PipelineStep, pipeline_diagram};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Pipeline diagram",
        "Pause and resume the request diagram.",
        [
            example(
                "Demo",
                pipeline_diagram(
                    PipelineDiagramProps::default()
                        .title("Follow a request.".to_owned())
                        .steps(
                            [("input", "Input"), ("model", "Model"), ("output", "Output")]
                                .into_iter()
                                .map(|(id, label)| PipelineStep {
                                    id: id.to_owned(),
                                    label: label.to_owned(),
                                    description: String::new(),
                                    icon: None,
                                    items: Vec::new(),
                                    meta: String::new(),
                                })
                                .collect(),
                        ),
                ),
            ),
            example(
                "Paused column",
                pipeline_diagram(
                    PipelineDiagramProps::default()
                        .title("Follow an audio request.".to_owned())
                        .orientation(crate::marketing::PipelineOrientation::Vertical)
                        .paused(gui::Bind::default_value(true))
                        .steps(vec![PipelineStep {
                            id: "mic".to_owned(),
                            label: "Microphone".to_owned(),
                            description: "Capture audio".to_owned(),
                            meta: "16 kHz".to_owned(),
                            icon: None,
                            items: Vec::new(),
                        }]),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "pipeline-diagram-pause")?;

    s.frame("paused")?;
    Ok(())
}
