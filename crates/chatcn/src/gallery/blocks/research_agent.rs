//! Research agent gallery example.
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use std::time::Duration;

use crate::blocks::{ResearchAgentProps, research_agent};
use crate::gallery::{example, page_frame};

/// Mount the block and its deterministic fixture.
pub fn render() -> Element {
    component(|| {
        let run=crate::ChatcnStream::play(crate::script().user("Compare repairable keyboards").assistant()
            .tool_call("web_search").input(serde_json::json!({"query":"repairable keyboard switches"}))
            .output(serde_json::json!({"results":[{"url":"https://example.com/guide","title":"Repair guide","snippet":"Use a socketed switch to make replacement easier."}]}))
            .text("The first useful distinction is between soldered and socketed switches.").build());
        let report=crate::ChatcnMessage::new("research-report",crate::Role::Assistant)
            .part(crate::ChatcnPart::Data{name:"research-report".into(),id:Some("keyboard-report".into()),
                data:serde_json::json!({"markdown":"# Repairable keyboards\n\nSocketed switches simplify servicing.\n\n## Maintenance\n\nChoose a replaceable switch and retain spare parts [1].",
                    "sources":[{"url":"https://example.com/guide","title":"Repair guide"}]})});
        page_frame("Research agent","Review streamed searches beside the report and its cited sources.",[
            example("Interactive example",div().height(540.0).child(research_agent(ResearchAgentProps::default().messages(move ||{
            let mut messages=run.messages();if !run.status().is_busy()&&!messages.is_empty(){messages.push(report.clone());}messages
        }).status(move ||run.status()).on_send(|(_,_)|{})))),
        ])
    }).into_element()
}

/// Capture the significant states of the demo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(2200));
    s.frame("results")?;
    Ok(())
}
