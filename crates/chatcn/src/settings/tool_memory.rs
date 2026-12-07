//! Tool-memory.
use super::parts::{action, col, heading, quiet, row};
use crate::agents::parts::Latest;
use crate::evals::scores_parts::OnePress;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// What the memory tool did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolMemoryAction {
    /// Saved a new memory.
    #[default]
    Save,
    /// Changed a memory.
    Update,
    /// Forgot a memory.
    Forget,
}
/// Options and live data for tool-memory.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToolMemoryProps {
    /// What the tool did.
    pub action: ToolMemoryAction,
    /// The memory's text.
    pub memory: String,
    /// Its text before an update.
    pub previous: Option<String>,
    /// The tool call it renders (state, timing, disclosure).
    pub lifecycle: crate::agents::ToolCallProps,
    /// Undo the change.
    pub on_undo: Option<gui::Callback<()>>,
    /// Open the memory settings.
    pub on_manage: Option<gui::Callback<()>>,
}
impl Default for ToolMemoryProps {
    fn default() -> Self {
        Self {
            action: Default::default(),
            memory: Default::default(),
            previous: Default::default(),
            lifecycle: crate::agents::ToolCallProps::new("memory", crate::contract::ToolDisplayState::OutputAvailable),
            on_undo: Default::default(),
            on_manage: Default::default(),
        }
    }
}
impl ToolMemoryProps {
    setters!(action: ToolMemoryAction, memory: String, previous: Option<String>, lifecycle: crate::agents::ToolCallProps);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_undo(mut self, f: impl Fn() + 'static) -> Self {
        self.on_undo = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_manage(mut self, f: impl Fn() + 'static) -> Self {
        self.on_manage = Some(gui::Callback::new(move |()| f()));
        self
    }
}
/// Build the tool-memory.
pub fn tool_memory<M>(props: impl IntoValue<ToolMemoryProps, M>) -> Element {
    let props: Value<ToolMemoryProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let tool_source = props.clone();
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let guard = OnePress::new(move || data.with(|p| (p.action, p.memory.clone(), p.lifecycle.state)));
        let tool = crate::agents::tool_call(move || {
            let p = crate::read(&tool_source);
            let mut tool = p.lifecycle;
            tool.title = Some(
                match p.action {
                    ToolMemoryAction::Save => "Save memory",
                    ToolMemoryAction::Update => "Update memory",
                    ToolMemoryAction::Forget => "Forget memory",
                }
                .into(),
            );
            tool
        });
        col(6.0).named("tool-memory").child(tool.view(move || {
            col(6.0)
                .child(
                    quiet(c, move || {
                        data.with(|p| {
                            p.previous
                                .as_ref()
                                .map(|s| format!("Previously: {s}"))
                                .unwrap_or_default()
                        })
                    })
                    .line_through(true),
                )
                .child(heading(move || data.with(|p| p.memory.clone())))
                .child(show(
                    move || data.with(|p| p.lifecycle.state == crate::contract::ToolDisplayState::OutputAvailable),
                    move || {
                        row(6.0)
                            .child(show(
                                move || data.with(|p| p.on_undo.is_some()),
                                move || {
                                    action("tool-memory-undo", "Undo", move || {
                                        if let Some(f) = latest.now(|p| p.on_undo.clone())
                                            && guard.take()
                                        {
                                            f.call(());
                                        }
                                    })
                                },
                            ))
                            .child(show(
                                move || data.with(|p| p.on_manage.is_some()),
                                move || {
                                    action("tool-memory-manage", "Manage memories", move || {
                                        if let Some(f) = latest.now(|p| p.on_manage.clone()) {
                                            f.call(());
                                        }
                                    })
                                },
                            ))
                    },
                ))
        }))
    })
    .into_element()
}
