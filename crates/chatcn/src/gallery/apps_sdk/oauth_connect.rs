//! OAuth connect gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "OAuth connect",
            "Review the server and its individual permissions.",
            [
                example("Interactive widget", {
                    let status = gui::Signal::new(OAuthConnectStatus::Idle);
                    oauth_connect(
                        OAuthConnectProps::default()
                            .service(OAuthService {
                                name: "Calendar".to_owned(),
                                host: "calendar.example.test".to_owned(),
                                publisher: "Example Studio".to_owned(),
                                verified: true,
                                mark: String::new(),
                            })
                            .scopes(vec![
                                OAuthScope {
                                    id: "read".to_owned(),
                                    label: "Read events".to_owned(),
                                    required: true,
                                    ..Default::default()
                                },
                                OAuthScope {
                                    id: "write".to_owned(),
                                    label: "Create events".to_owned(),
                                    write: true,
                                    detail: "Adds new calendar entries.".to_owned(),
                                    ..Default::default()
                                },
                            ])
                            .status(move || status.get())
                            .on_connect(move |_| status.set(OAuthConnectStatus::Authorizing)),
                    )
                }),
                example(
                    "Alternate state",
                    oauth_connect(
                        OAuthConnectProps::default()
                            .status(OAuthConnectStatus::Connected)
                            .account("sam@example.test".to_owned()),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "oauth-connect-confirm")?;
    s.frame("changed")?;

    Ok(())
}
