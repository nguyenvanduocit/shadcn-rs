//! API snippet gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{ApiSnippetProps, ApiSnippetResponse, ApiSnippetSample, api_snippet};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "API snippet",
        "Run a sample and watch its reply arrive.",
        [
            example(
                "Demo",
                api_snippet(
                    ApiSnippetProps::default()
                        .title("Make your first request.".to_owned())
                        .height(130.0)
                        .endpoint("GET /v1/answers".to_owned())
                        .samples(vec![ApiSnippetSample {
                            id: "python".to_owned(),
                            label: "Python".to_owned(),
                            language: "python".to_owned(),
                            code: "client.answers.list()".to_owned(),
                        }])
                        .response(ApiSnippetResponse {
                            status: 200,
                            body: "{\"answers\": [\"Ready\"]}".to_owned(),
                            latency_ms: None,
                            hint: String::new(),
                        }),
                ),
            ),
            example(
                "Recoverable request error",
                api_snippet(
                    ApiSnippetProps::default()
                        .title("Handle limits.".to_owned())
                        .height(110.0)
                        .samples(vec![ApiSnippetSample {
                            id: "curl".to_owned(),
                            label: "cURL".to_owned(),
                            language: "sh".to_owned(),
                            code: "curl https://example.test/v1/answers".to_owned(),
                        }])
                        .response(ApiSnippetResponse {
                            status: 429,
                            body: "{\"error\":\"rate_limited\"}".to_owned(),
                            hint: "Wait a minute before trying again.".to_owned(),
                            ..Default::default()
                        }),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "api-snippet-run")?;
    s.wait(std::time::Duration::from_millis(1100));
    s.frame("response")?;
    Ok(())
}
