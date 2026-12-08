//! Bring your own keys gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{ByokKeyStatus, ByokKeysProps, ByokProvider, byok_keys};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Bring your own keys",
        "",
        [
            example(
                "Bring your own keys",
                byok_keys(ByokKeysProps::default().providers(vec![ByokProvider {
                    id: "example".to_owned(),
                    name: "Example provider".to_owned(),
                    has_key: true,
                    status: ByokKeyStatus::Working,
                    ..ByokProvider::default()
                }])),
            ),
            example(
                "Provider states",
                byok_keys(
                    ByokKeysProps::default()
                        .providers(vec![
                            ByokProvider {
                                id: "studio".to_owned(),
                                name: "Studio".to_owned(),
                                status: ByokKeyStatus::Invalid,
                                has_key: true,
                                ..ByokProvider::default()
                            },
                            ByokProvider {
                                id: "lab".to_owned(),
                                name: "Lab".to_owned(),
                                ..ByokProvider::default()
                            },
                        ])
                        .on_remove(|_| {})
                        .on_save(|_, _| {}),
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
