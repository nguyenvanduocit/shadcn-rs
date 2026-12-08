//! API key setup gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{ApiKeyProvider, ApiKeySetupProps, ApiKeyTestResult, api_key_setup};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "API key setup",
        "",
        [
            example(
                "API key setup",
                api_key_setup(ApiKeySetupProps::default().providers(vec![ApiKeyProvider {
                    id: "example".to_owned(),
                    name: "Example provider".to_owned(),
                    ..ApiKeyProvider::default()
                }])),
            ),
            example(
                "Testing",
                api_key_setup(
                    ApiKeySetupProps::default()
                        .providers(vec![ApiKeyProvider {
                            id: "example".to_owned(),
                            name: "Example provider".to_owned(),
                            ..ApiKeyProvider::default()
                        }])
                        .default_key("synthetic-example-key".to_owned())
                        .on_test(|_, _, _, _| {}),
                ),
            ),
            example(
                "Failed test",
                api_key_setup(
                    ApiKeySetupProps::default()
                        .providers(vec![ApiKeyProvider {
                            id: "example".to_owned(),
                            name: "Example provider".to_owned(),
                            ..ApiKeyProvider::default()
                        }])
                        .default_key("synthetic-example-key".to_owned())
                        .on_test(|_, _, _, _| {})
                        .result(Some(ApiKeyTestResult {
                            attempt: 1,
                            ..ApiKeyTestResult::default()
                        })),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
