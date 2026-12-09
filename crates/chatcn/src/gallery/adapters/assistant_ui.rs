//! Render the same assistant-ui thread before and after a host approval response.
use crate::adapters::{
    AdapterCapabilities, AssistantUiRequest, create_chatcn_part_components, use_chatcn_assistant_ui_actions,
};
use crate::gallery::{example, page_frame};
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};
use serde_json::json;

fn thread() -> Element {
    once::component(|| {
        let answered = Signal::new(None::<bool>);
        let snapshot = move || json!({"id":"a-reply","role":"assistant","status":{"type":if answered.get().is_some() {"complete"} else {"requires-action"}},
            "content":[
                {"type":"reasoning","text":"The requested schedule is free."},
                {"type":"text","text":"I can put the rehearsal on the calendar."},
                {"type":"tool-call","toolCallId":"calendar","toolName":"add_calendar_event","args":{"start":"14:00"},
                    "approval":{"id":"review-calendar","prompt":"Add the event to the calendar?","approved":answered.get(),
                        "options":[{"id":"allow-always","type":"allow-always"}]}}
            ]});
        let actions = use_chatcn_assistant_ui_actions(AdapterCapabilities { answer:true, ..Default::default() }, move || vec![snapshot()],
            move |request| {
                let AssistantUiRequest::RespondToApproval { response, .. } = request else { return false };
                let Some(answer) = response.get("approved").and_then(crate::Json::as_bool) else { return false };
                answered.set(Some(answer));
                true
            });
        let components = create_chatcn_part_components(Default::default());
        let c = crate::use_chatcn();
        super::stack(16.0)
            .background(move || c.get().bg).border(1.0).border_color(move || c.get().border)
            .radius(move || c.get().radius.xl).padding(18.0)
            .child(crate::conversation::message(crate::conversation::MessageProps::new(crate::Role::User))
                .text("Schedule the rehearsal.".to_owned()))
            .child(components.render(snapshot, actions))
    }).into_element()
}

/// Build the native thread preview.
pub fn render() -> Element {
    page_frame(
        "assistant-ui",
        "Render a runtime snapshot and route approval back to its tool part.",
        [example("Calendar tool approval", thread())],
    )
    .into_element()
}

/// Approve the tool and capture its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("review")?;
    crate::gallery::click_named(s, "tool-call-allow")?;
    s.frame("approved")?;
    Ok(())
}
