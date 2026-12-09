//! Inspect how recorded protocol events change the normalized transcript.
use crate::adapters::{
    AdapterActions, AdapterCapabilities, AdapterCommand, answer_ag_ui_interrupt, reduce_ag_ui_events,
};
use crate::gallery::{click_named, example, page_frame};
use gui::component::once;
use gui::list::{ListState, virtual_each};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text, text_bound};
use serde_json::json;
use std::rc::Rc;

fn playback() -> Element {
    once::component(|| {
        let mut events = vec![json!({"type":"MESSAGES_SNAPSHOT","messages":[
            {"id":"u1","role":"user","content":"Check when the rehearsal space is available."}
        ]})];
        events.extend(super::ag_ui::recording(0));
        let events = Rc::new(events);
        let at = Signal::new(1_usize);
        let count = events.len();
        let source = events.clone();
        let state = Signal::new(reduce_ag_ui_events(source.iter().take(1)));
        let clear = source.clone();
        let controls = div()
            .display(Display::Flex)
            .gap(8.0)
            .child(
                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                    .named("adapters-next")
                    .disabled(move || at.get() >= count)
                    .child(text("Next event"))
                    .on_click(move |_| {
                        let index = at.get_untracked();
                        if let Some(event) = source.get(index) {
                            gui::batch(|| {
                                state.update(|state| state.apply(event));
                                at.set(index.saturating_add(1));
                            });
                        }
                    }),
            )
            .child(
                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                    .named("adapters-reset")
                    .child(text("Reset"))
                    .on_click(move |_| {
                        gui::batch(|| {
                            state.set(reduce_ag_ui_events(clear.iter().take(1)));
                            at.set(1);
                        });
                    }),
            );
        let list = ListState::new(30.0);
        let c = crate::use_chatcn();
        let count_u64 = u64::try_from(count).unwrap_or(u64::MAX);
        let events_view = virtual_each(
            &list,
            move || count_u64,
            |index| index,
            move |row| {
                let index = usize::try_from(row.index_untracked()).unwrap_or(usize::MAX);
                let label = events
                    .get(index)
                    .and_then(|event| event.get("type"))
                    .and_then(crate::Json::as_str)
                    .unwrap_or("Event");
                div()
                    .padding(5.0)
                    .background(move || (at.get() == index.saturating_add(1)).then(|| c.get().inset))
                    .child(text(label).font_family(move || c.mono()).text_size(12.0))
            },
        )
        .height(300.0)
        .aria_label(Some("Protocol events".to_owned()));
        let actions = AdapterActions::from_dispatch(
            AdapterCapabilities {
                answer: true,
                ..Default::default()
            },
            move |command| {
                let AdapterCommand::Answer { approval_id, decision } = command else {
                    return false;
                };
                let mut accepted = false;
                state.update(|state| {
                    accepted = answer_ag_ui_interrupt(state, &approval_id, decision);
                });
                accepted
            },
        );
        let transcript = super::transcript(
            "Normalized messages",
            move || state.with(|state| super::visible_messages(&state.messages)),
            move || state.with(|state| state.status),
            actions,
        );
        let width = Signal::new(0.0);
        super::stack(12.0)
            .on_measured(move |gui::Placed { bounds, .. }| width.set(bounds.width))
            .child(controls)
            .child(
                super::stack(12.0)
                    .flex_direction(move || {
                        if width.get() >= 640.0 {
                            FlexDirection::Row
                        } else {
                            FlexDirection::Column
                        }
                    })
                    .child(
                        super::stack(8.0)
                            .flex_grow(1.0)
                            .child(text_bound(move || format!("Events · {} of {count}", at.get())))
                            .child(events_view),
                    )
                    .child(super::stack(0.0).flex_grow(2.0).child(transcript)),
            )
    })
    .into_element()
}

/// Build the protocol explorer.
pub fn render() -> Element {
    page_frame(
        "Adapters",
        "Step through an event log and inspect its native message parts.",
        [example("Protocol to message parts", playback())],
    )
    .into_element()
}

/// Show a frame before and after the first wire event.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("initial messages")?;
    click_named(s, "adapters-next")?;
    click_named(s, "adapters-next")?;
    s.frame("assistant turn")?;
    Ok(())
}
