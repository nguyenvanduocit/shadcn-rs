//! Gallery for plug connect.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{PlugConnectProps, PlugConnectStatus, plug_connect};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("plug-connect")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Plug connect",
            "",
            [
                example(
                    "Plug connect",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let status = gui::Signal::new(PlugConnectStatus::Idle);
                            let timer = crate::generative_ui::parts::Timer::scoped();
                            plug_connect(move || {
                                let timer = timer.clone();
                                PlugConnectProps::default()
                                    .from("Studio".into())
                                    .to("Linear MCP".into())
                                    .status(status.get())
                                    .detail(if status.get() == PlugConnectStatus::Connected {
                                        "14 tools".into()
                                    } else {
                                        String::new()
                                    })
                                    .on_connect(move || {
                                        status.set(PlugConnectStatus::Connecting);
                                        timer.start(Duration::from_millis(520), move || {
                                            status.set(PlugConnectStatus::Connected)
                                        });
                                    })
                            })
                        },
                    ),
                ),
                example(
                    "Refused",
                    plug_connect(
                        PlugConnectProps::default()
                            .status(PlugConnectStatus::Error)
                            .from("Studio".into())
                            .to("Slack".into())
                            .detail("Token expired".into()),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Capture the interaction at rest and after it has settled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "plug-connect-action")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;

    Ok(())
}
