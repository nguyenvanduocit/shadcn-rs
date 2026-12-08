//! Hero live chat gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{HeroLiveChatProps, hero_live_chat};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Hero live chat",
        "Replay a response with a tool call.",
        [
            example(
                "Demo",
                hero_live_chat(
                    HeroLiveChatProps::default()
                        .title("Research with a paper trail.".to_owned())
                        .height(360.0)
                        .run(
                            crate::script()
                                .user("When does the library open?")
                                .assistant()
                                .tool_call("lookup_hours")
                                .output(serde_json::json!({"opens": "09:00"}))
                                .text("The library opens at 9 a.m.")
                                .build(),
                        ),
                ),
            ),
            example(
                "Stacked takeover",
                hero_live_chat(
                    HeroLiveChatProps::default()
                        .title("Ask a follow-up.".to_owned())
                        .stacked(true)
                        .height(290.0)
                        .run(
                            crate::script()
                                .user("Is the station open?")
                                .assistant()
                                .text("Yes, until 9 p.m.")
                                .build(),
                        )
                        .takeover_reply(Some(std::rc::Rc::new(|prompt| format!("You asked: {prompt}")))),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "hero-live-chat-replay")?;

    s.frame("replayed")?;
    Ok(())
}
