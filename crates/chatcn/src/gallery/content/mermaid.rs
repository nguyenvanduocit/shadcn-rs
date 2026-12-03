//! Mermaid: a flowchart, a sequence diagram and a syntax error.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div};

use crate::content::{MermaidProps, mermaid};
use crate::gallery::{example, page_frame};

/// The flowchart every demo draws.
pub const FLOW: &str = "flowchart TD\n  A[Request] --> B{Cached?}\n  B -->|yes| C(Serve from cache)\n  B -->|no| D[Fetch origin]\n  D --> E[Store] --> C";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let flow = mermaid(MermaidProps::default().chart(FLOW.to_owned()).title(Some("Cache lookup".to_owned())));
        let sequence = mermaid(
            MermaidProps::default()
                .chart("sequenceDiagram\n  participant U as User\n  participant A as API\n  U->>A: GET /me\n  A->>A: check session\n  A-->>U: 200 OK".to_owned())
                .title(Some("Sign-in".to_owned())),
        );
        let broken = mermaid(MermaidProps::default().chart("flowchart LR\n  A[open --> B".to_owned()));
        page_frame(
            "Mermaid",
            "Diagrams drawn from their source, with zoom, full screen and the source a click away.",
            [
                example("Flowchart", div().width(620.0).child(flow)),
                example("Sequence", div().width(620.0).child(sequence)),
                example("Error", div().width(620.0).child(broken)),
            ],
        )
    })
    .into_element()
}
