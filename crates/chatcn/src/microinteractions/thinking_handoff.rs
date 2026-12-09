//! Thinking handoff interaction.

use super::run_check::{button, column, note, pointer_motion, row};
use super::swipe_reply::MicrointeractionContent;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div};
use shadcn::ShimmerExt;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ThinkingHandoffProps {
    /// thinking setting.
    pub thinking: bool,
    /// thoughts setting.
    pub thoughts: Vec<String>,
    /// children setting.
    pub children: Option<MicrointeractionContent>,
}
impl Default for ThinkingHandoffProps {
    fn default() -> Self {
        Self {
            thinking: Default::default(),
            thoughts: Default::default(),
            children: Default::default(),
        }
    }
}
impl ThinkingHandoffProps {
    setters!(thinking: bool, thoughts: Vec<String>, children: Option<MicrointeractionContent>);
}

/// Build the thinking handoff.
pub fn thinking_handoff<M>(props: impl IntoValue<ThinkingHandoffProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let active = move || p.with(|x| x.thinking);
        let elapsed = crate::hooks::use_elapsed(active);
        let open = Signal::new(false);
        let _restart = gui::watch(active, move |_, _| open.set(false));
        let thought_list = move |recent: bool| {
            let lines = Computed::new(move || {
                p.with(|x| {
                    let start = if recent { x.thoughts.len().saturating_sub(3) } else { 0 };
                    x.thoughts
                        .iter()
                        .skip(start)
                        .enumerate()
                        .map(|(index, text)| (start.saturating_add(index), text.clone()))
                        .collect::<Vec<_>>()
                })
            });
            crate::commerce::parts::windowed(
                24.0,
                if recent { 72.0 } else { 216.0 },
                lines,
                |line| line.0.to_string(),
                |line| div().child(note(move || line.with(|x| x.1.clone()))),
            )
            .into_element()
        };
        column()
            .named("thinking-handoff")
            .child(show(active, move || {
                column().child(thought_list(true)).child(
                    row()
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .child(gui::text("Thinking").font_weight(550).shimmer(crate::motion::shimmer()))
                        .child(note(move || format!("{}s", elapsed.seconds())).aria_hidden(true)),
                )
            }))
            .child(show(
                move || !active(),
                move || {
                    let region = gui::NodeRef::new();
                    column()
                        .child(
                            button(
                                "thinking-handoff-steps",
                                move || {
                                    elapsed.took().map_or_else(
                                        || "Reasoning".into(),
                                        |time| format!("Thought for {}", crate::hooks::elapsed::format_duration(time)),
                                    )
                                },
                                move || open.update(|x| *x = !*x),
                            )
                            .controls(region)
                            .aria_expanded(move || Some(open.get())),
                        )
                        .child(show(
                            move || open.get(),
                            move || div().node_ref(region).child(thought_list(false)),
                        ))
                        .child(
                            div()
                                .named("thinking-handoff-answer")
                                .animation(move || pointer_motion().then(|| crate::motion::enter(0.28)))
                                .child(dynamic_view(
                                    move || p.with(|x| x.children.clone()),
                                    |body| div().child(body.map(|content| content.render())),
                                )),
                        )
                },
            ))
            .text_color(move || c.get().fg)
            .into_element()
    })
    .into_element()
}
