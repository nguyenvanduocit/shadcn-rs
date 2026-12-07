//! A multiline mobile composer with attachment and tool controls.

use super::shell_parts::{action, card, col, control, field, modal, row};
use super::shell_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element, IntoElement};
use gui::{Key, NamedKey, Role, Signal, Toggled};
use shadcn::SheetSide;

/// Current composer activity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComposerMobileStatus {
    /// Accept a message.
    #[default]
    Idle,
    /// Send is pending.
    Submitting,
    /// A reply is streaming.
    Streaming,
}

/// A platform attachment source.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ComposerMobileSource {
    /// Stable source id.
    pub id: String,
    /// Source label.
    pub label: String,
}

/// A tool selectable from the sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ComposerMobileTool {
    /// Stable tool id.
    pub id: String,
    /// Tool label.
    pub label: String,
    /// Alternate input hint while active.
    pub placeholder: Option<String>,
}

/// One submit request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerMobileSubmission {
    /// Draft with its original whitespace.
    pub text: String,
    /// Selected tool ids.
    pub tools: Vec<String>,
}
/// Configuration for composer mobile.
#[non_exhaustive]
#[derive(Clone)]
pub struct ComposerMobileProps {
    /// Text draft.
    pub value: Bind<String>,
    /// Submit the draft and tools.
    pub on_submit: Option<Callback<ComposerMobileSubmission>>,
    /// Submission state.
    pub status: Value<ComposerMobileStatus>,
    /// Stop the response.
    pub on_stop: Option<Callback<()>>,
    /// Disable input and actions.
    pub disabled: Value<bool>,
    /// Fallback field placeholder.
    pub placeholder: Value<String>,
    /// Attachment sources.
    pub sources: Value<Vec<ComposerMobileSource>>,
    /// Optional tools.
    pub tools: Value<Vec<ComposerMobileTool>>,
    /// Enabled tool ids.
    pub active_tools: Bind<Vec<String>>,
    /// Report one tool change.
    pub on_tool_select: Option<Callback<(String, bool)>>,
    /// Request the selected attachment source.
    pub on_attach: Option<Callback<String>>,
    /// Content above the input.
    pub header: Option<Element>,
    /// Extra space for a platform keyboard.
    pub keyboard_inset: Value<f32>,
    /// Tool sheet state.
    pub sheet_open: Bind<bool>,
}

impl Default for ComposerMobileProps {
    fn default() -> Self {
        Self {
            value: Bind::default_value(String::new()),
            on_submit: None,
            status: Value::Fixed(ComposerMobileStatus::Idle),
            on_stop: None,
            disabled: Value::Fixed(false),
            placeholder: Value::Fixed("Message…".into()),
            sources: Value::Fixed(
                ["Camera", "Photos", "Files"]
                    .into_iter()
                    .map(|s| ComposerMobileSource {
                        id: s.to_lowercase(),
                        label: s.into(),
                    })
                    .collect(),
            ),
            tools: Value::Fixed(
                ["Web search", "Deep research", "Image", "Canvas"]
                    .into_iter()
                    .map(|s| ComposerMobileTool {
                        id: s.to_lowercase(),
                        label: s.into(),
                        ..Default::default()
                    })
                    .collect(),
            ),
            active_tools: Bind::default_value(Vec::new()),
            on_tool_select: None,
            on_attach: None,
            header: None,
            keyboard_inset: Value::Fixed(0.0),
            sheet_open: Bind::default_value(false),
        }
    }
}

impl ComposerMobileProps {
    setters!(header: Option<Element>);
    reactive!(status: ComposerMobileStatus, disabled: bool, placeholder: String, sources: Vec<ComposerMobileSource>, tools: Vec<ComposerMobileTool>, keyboard_inset: f32);
    handler!(on_submit: ComposerMobileSubmission, on_stop: (), on_tool_select: (String, bool), on_attach: String);
    binding!(value, String, value_model, default_value, on_value_change);
    binding!(
        active_tools,
        Vec<String>,
        active_tools_model,
        default_active_tools,
        on_tools_change
    );
    binding!(
        sheet_open,
        bool,
        sheet_open_model,
        default_sheet_open,
        on_sheet_open_change
    );
}

/// A multiline mobile composer with attachment and tool controls.
pub fn composer_mobile(props: ComposerMobileProps) -> Element {
    component(move || {
        let draft = use_model(props.value);
        let field = field(draft);
        let sheet_open = use_model(props.sheet_open);
        let active = use_model(props.active_tools);
        let disabled = props.disabled;
        let stop = props.on_stop;
        let submit = props.on_submit;
        let status = props.status;
        let sending = Signal::new(false);
        let reset_status = status.clone();
        let _reset = gui::watch(move || read(&reset_status), move |_, _| sending.set(false));
        let eligible = {
            let disabled = disabled.clone();
            let status = status.clone();
            move || {
                !read(&disabled)
                    && read(&status) == ComposerMobileStatus::Idle
                    && !field.text().trim().is_empty()
                    && !field.edit.with(|e| e.preedit().is_some())
                    && !sending.get()
            }
        };
        let can_submit = eligible.clone();
        let send = move || {
            if !gui::untrack(&eligible) {
                return;
            }
            if let Some(f) = &submit {
                sending.set(true);
                f.call(ComposerMobileSubmission {
                    text: field.text(),
                    tools: active.get_untracked().unwrap_or_default(),
                });
            }
        };
        let streaming = move || read(&status) == ComposerMobileStatus::Streaming;
        let stopping = streaming.clone();
        let stop_key = stop.clone();
        let send_key = send.clone();
        let tools = props.tools;
        let placeholder_tools = tools.clone();
        let input_tools = tools.clone();
        let change = props.on_tool_select;
        let select_tool = Callback::from(move |id: String| {
            let mut tools = active.get_untracked().unwrap_or_default();
            let on = !tools.contains(&id);
            if on {
                tools.push(id.clone());
            } else {
                tools.retain(|key| key != &id);
            }
            active.set(tools);
            if let Some(f) = &change {
                f.call((id, on));
            }
        });
        let chip_action = select_tool.clone();
        let attach = props.on_attach;
        let disabled_trigger = disabled.clone();
        let sheet = shadcn::sheet(SheetSide::Bottom, "Add to message", move |p| {
            p.named("composer-mobile-sheet").child(
                col(8.0)
                    .padding(12.0)
                    .child(row(8.0).child(each(
                        move || read(&props.sources),
                        |s| s.id.clone(),
                        move |item| {
                            let attach = attach.clone();
                            control("composer-mobile-source", move || item.with_item(|s| s.label.clone()))
                                .min_height(44.0)
                                .on_click(move |_| {
                                    if let Some(f) = &attach {
                                        f.call(item.with_item(|s| s.id.clone()));
                                    }
                                    sheet_open.set(false);
                                })
                        },
                    )))
                    .child(each(
                        move || read(&tools),
                        |t| t.id.clone(),
                        move |item| {
                            let toggle = select_tool.clone();
                            control("composer-mobile-tool", move || item.with_item(|t| t.label.clone()))
                                .role(Role::Switch)
                                .min_height(44.0)
                                .aria_checked(move || {
                                    Some(
                                        if active
                                            .with(|ids| item.with_item(|t| ids.contains(&t.id)))
                                            .unwrap_or_default()
                                        {
                                            Toggled::True
                                        } else {
                                            Toggled::False
                                        },
                                    )
                                })
                                .on_click(move |_| {
                                    toggle.call(item.with_item(|t| t.id.clone()));
                                })
                        },
                    )),
            )
        })
        .trigger(
            control("composer-mobile-add", || "Add".into())
                .min_height(44.0)
                .disabled(move || read(&disabled_trigger)),
        );
        card()
            .named("composer-mobile")
            .padding_bottom(move || 12.0 + read(&props.keyboard_inset).max(0.0))
            .children(props.header)
            .child(row(4.0).child(each(
                move || {
                    let ids = active.get().unwrap_or_default();
                    read(&placeholder_tools)
                        .into_iter()
                        .filter(|t| ids.contains(&t.id))
                        .collect::<Vec<_>>()
                },
                |t| t.id.clone(),
                move |item| {
                    let toggle = chip_action.clone();
                    control("composer-mobile-tool-chip", move || {
                        item.with_item(|t| format!("Turn off {}", t.label))
                    })
                    .on_click(move |_| {
                        toggle.call(item.with_item(|t| t.id.clone()));
                    })
                },
            )))
            .child(
                row(4.0)
                    .on_key_down(move |event| match event.key {
                        Key::Named(NamedKey::Enter) if event.modifiers.primary() && !event.modifiers.alt => {
                            send_key();
                            true
                        }
                        Key::Named(NamedKey::Escape) if stopping() => {
                            if let Some(f) = &stop_key {
                                f.call(());
                                true
                            } else {
                                false
                            }
                        }
                        _ => false,
                    })
                    .child(modal(sheet, sheet_open))
                    .child(
                        shadcn::textarea()
                            .field(field)
                            .named("composer-mobile-field")
                            .placeholder({
                                let placeholder_tools = input_tools;
                                move || {
                                    active
                                        .with(|ids| {
                                            read(&placeholder_tools)
                                                .into_iter()
                                                .find(|t| ids.contains(&t.id))
                                                .and_then(|t| t.placeholder)
                                        })
                                        .flatten()
                                        .unwrap_or_else(|| read(&props.placeholder))
                                }
                            })
                            .disabled(move || read(&disabled))
                            .flex_grow(1.0)
                            .text_size(16.0),
                    )
                    .child(show(
                        {
                            let streaming = streaming.clone();
                            move || !streaming()
                        },
                        move || {
                            let send = send.clone();
                            let can_submit = can_submit.clone();
                            action("composer-mobile-send", "Send", send)
                                .disabled(move || !can_submit())
                                .min_height(44.0)
                        },
                    ))
                    .child(show(streaming, move || {
                        let stop = stop.clone();
                        action("composer-mobile-stop", "Stop", move || {
                            if let Some(f) = &stop {
                                f.call(());
                            }
                        })
                        .min_height(44.0)
                    })),
            )
    })
    .into_element()
}
