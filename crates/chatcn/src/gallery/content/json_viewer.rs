//! JSON viewer: a tool's output as a tree, with search.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div};
use serde_json::json;

use crate::Json;
use crate::content::{JsonViewerProps, json_viewer};
use crate::gallery::{example, page_frame};

/// The sample a tool returned.
#[must_use]
pub fn sample() -> Json {
    json!({
        "number": 4182,
        "title": "Fix login redirect loop",
        "draft": false,
        "merged_at": null,
        "labels": [{ "name": "bug", "color": "d73a4a" }, { "name": "auth", "color": "0e8a16" }],
        "user": { "login": "octocat", "id": 1 },
        "body": "When the session cookie expires mid-flow the callback redirects to /login, which redirects back to the callback, forever. This change clears the stale cookie before redirecting.",
    })
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "JSON viewer",
            "A collapsible tree: search, copy a value or its path, expand and collapse all, from the keyboard too.",
            [example(
                "Tool output",
                div().width(560.0).child(json_viewer(
                    JsonViewerProps::default()
                        .data(sample())
                        .label("Pull request".to_owned()),
                )),
            )],
        )
    })
    .into_element()
}
