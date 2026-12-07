//! Prompt playground: system prompt, messages, variables, tools and sampling on one screen, with Run, Stop and Save
//! as version.
//!
//! Run hands the app a [`PlaygroundRequest`] with every `{{variable}}` filled in and empty messages dropped; the
//! app streams the reply back through the `run` prop and Stop asks it to cancel. Variables found anywhere in the
//! system prompt or messages get a test value field; missing ones are marked invalid and named in text. Cost uses
//! the model's prices per million tokens, from the reply's usage when the app gives it and estimated otherwise.
//! Cmd or Ctrl+Enter runs from anywhere in the playground, Esc stops a running reply, and Enter in the save note
//! saves. The Thinking label waits 300 ms so a fast first token never flashes a loader.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, NamedKey, Role, Signal, TextField, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, FormControl, button, native_select, native_select_option};

use super::scores_parts::OnePress;
use crate::content::{MarkdownProps, markdown};
use crate::data::parts::now;
use crate::playground::{ModelParametersValue, fill_template, model_parameters, template_variables};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Who says a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PlaygroundRole {
    /// The person.
    #[default]
    User,
    /// The model.
    Assistant,
}

impl PlaygroundRole {
    const fn word(self) -> &'static str {
        match self {
            Self::User => "User",
            Self::Assistant => "Assistant",
        }
    }
}

/// A message in the setup.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PlaygroundMessage {
    /// Who says it.
    pub role: PlaygroundRole,
    /// What they say.
    pub text: String,
}

impl PlaygroundMessage {
    /// `text` said by `role`.
    #[must_use]
    pub fn new(role: PlaygroundRole, text: impl Into<String>) -> Self {
        Self {
            role,
            text: text.into(),
        }
    }
}

/// A model to run on.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct PlaygroundModel {
    /// Stable id.
    pub id: String,
    /// Shown name.
    pub label: String,
    /// US dollars per million prompt tokens.
    pub input_price: Option<f64>,
    /// US dollars per million reply tokens.
    pub output_price: Option<f64>,
}

impl PlaygroundModel {
    /// Model `label` under `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }
    setters!(input_price: Option<f64>, output_price: Option<f64>);
}

/// A tool the model may call.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PlaygroundTool {
    /// Its name.
    pub name: String,
    /// What it does.
    pub description: Option<String>,
}

impl PlaygroundTool {
    /// Tool `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
        }
    }
    setters!(description: Option<String>);
}

/// The whole setup.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct PlaygroundValue {
    /// The model's id.
    pub model: String,
    /// The system prompt.
    pub system: String,
    /// The conversation so far.
    pub messages: Vec<PlaygroundMessage>,
    /// Test values by name.
    pub variables: Vec<(String, String)>,
    /// The names of the tools turned on.
    pub tools: Vec<String>,
    /// Sampling.
    pub parameters: ModelParametersValue,
}

impl PlaygroundValue {
    /// A setup on `model` with `system`.
    #[must_use]
    pub fn new(model: impl Into<String>, system: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            system: system.into(),
            messages: vec![PlaygroundMessage::default()],
            ..Self::default()
        }
    }
    setters!(messages: Vec<PlaygroundMessage>, variables: Vec<(String, String)>, tools: Vec<String>, parameters: ModelParametersValue);
}

/// What Run hands the app.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct PlaygroundRequest {
    /// The model's id.
    pub model: String,
    /// The system prompt, filled.
    pub system: String,
    /// The messages, filled, empty ones dropped.
    pub messages: Vec<PlaygroundMessage>,
    /// The tools turned on.
    pub tools: Vec<String>,
    /// Sampling.
    pub parameters: ModelParametersValue,
}

/// Where the reply is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RunStatus {
    /// Nothing run yet.
    #[default]
    Idle,
    /// Sent; no token yet.
    Waiting,
    /// Tokens are arriving.
    Streaming,
    /// Finished.
    Done,
    /// Stopped halfway.
    Stopped,
    /// Failed.
    Error,
}

/// The reply as the app reports it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PlaygroundRun {
    /// Where it is.
    pub status: RunStatus,
    /// The text so far.
    pub text: String,
    /// Exact `(prompt, reply)` tokens, when the provider gave them.
    pub usage: Option<(u64, u64)>,
    /// What failed and how to fix it.
    pub error: Option<String>,
}

impl PlaygroundRun {
    /// A run at `status` with `text`.
    #[must_use]
    pub fn new(status: RunStatus, text: impl Into<String>) -> Self {
        Self {
            status,
            text: text.into(),
            usage: None,
            error: None,
        }
    }
    setters!(usage: Option<(u64, u64)>, error: Option<String>);
}

/// Saves a version: `Ok` with its label, `Err` with how to fix it.
pub type SaveVersion = Rc<dyn Fn(&PlaygroundValue, &str) -> Result<String, String>>;

/// A prompt playground's props.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct PromptPlaygroundProps {
    /// The setup, controlled.
    pub value: Option<PlaygroundValue>,
    /// The first setup when the element keeps it.
    pub default_value: PlaygroundValue,
    /// Told every edit.
    pub on_value_change: Option<Callback<PlaygroundValue>>,
    /// The models to pick from.
    pub models: Vec<PlaygroundModel>,
    /// Tools; hidden when empty.
    pub tools: Vec<PlaygroundTool>,
    /// The reply, as the app streams it.
    pub run: PlaygroundRun,
    /// Run asks the app for a reply.
    pub on_run: Option<Callback<PlaygroundRequest>>,
    /// Stop asks the app to cancel.
    pub on_stop: Option<Callback<()>>,
    /// Save as version; without it the button is hidden.
    pub on_save_version: Option<SaveVersion>,
    /// Locks every control.
    pub disabled: bool,
}

impl std::fmt::Debug for PromptPlaygroundProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PromptPlaygroundProps")
            .field("run", &self.run)
            .finish_non_exhaustive()
    }
}

impl PartialEq for PromptPlaygroundProps {
    fn eq(&self, o: &Self) -> bool {
        self.value == o.value
            && self.default_value == o.default_value
            && self.on_value_change == o.on_value_change
            && self.models == o.models
            && self.tools == o.tools
            && self.run == o.run
            && self.on_run == o.on_run
            && self.on_stop == o.on_stop
            && match (&self.on_save_version, &o.on_save_version) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && self.disabled == o.disabled
    }
}

impl PromptPlaygroundProps {
    /// A playground starting from `value` over `models`.
    #[must_use]
    pub fn new(value: PlaygroundValue, models: Vec<PlaygroundModel>) -> Self {
        Self {
            default_value: value,
            models,
            ..Self::default()
        }
    }
    setters!(value: Option<PlaygroundValue>, tools: Vec<PlaygroundTool>, run: PlaygroundRun, disabled: bool);

    /// Tell `f` every edit.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(PlaygroundValue) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// Run with `f`.
    #[must_use]
    pub fn on_run(mut self, f: impl Fn(PlaygroundRequest) + 'static) -> Self {
        self.on_run = Some(Callback::new(f));
        self
    }

    /// Stop with `f`.
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_stop = Some(Callback::new(f));
        self
    }

    /// Save versions with `f`.
    #[must_use]
    pub fn on_save_version(mut self, f: impl Fn(&PlaygroundValue, &str) -> Result<String, String> + 'static) -> Self {
        self.on_save_version = Some(Rc::new(f));
        self
    }
}

/// Every variable used in the system prompt or messages, in order of first use.
fn variables_of(v: &PlaygroundValue) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for t in std::iter::once(v.system.as_str()).chain(v.messages.iter().map(|m| m.text.as_str())) {
        for var in template_variables(t) {
            if !out.iter().any(|(n, _)| *n == var.name) {
                out.push((var.name, var.default));
            }
        }
    }
    out
}

fn missing_of(v: &PlaygroundValue) -> Vec<String> {
    variables_of(v)
        .into_iter()
        .filter(|(n, d)| {
            d.is_none()
                && v.variables
                    .iter()
                    .find(|(k, _)| k == n)
                    .is_none_or(|(_, x)| x.trim().is_empty())
        })
        .map(|(n, _)| n)
        .collect()
}

/// The request Run sends for `v`.
#[must_use]
pub fn playground_request(v: &PlaygroundValue) -> PlaygroundRequest {
    PlaygroundRequest {
        model: v.model.clone(),
        system: fill_template(&v.system, &v.variables),
        messages: v
            .messages
            .iter()
            .filter(|m| !m.text.trim().is_empty())
            .map(|m| PlaygroundMessage::new(m.role, fill_template(&m.text, &v.variables)))
            .collect(),
        tools: v.tools.clone(),
        parameters: v.parameters.clone(),
    }
}

fn estimate(s: &str) -> u64 {
    u64::try_from(s.chars().count().div_ceil(4)).unwrap_or(u64::MAX)
}

/// A field kept in step with a value read from props.
fn synced(read: impl Fn() -> String + 'static) -> TextField {
    let field = TextField::new(gui::untracked(&read));
    let _ = gui::watch(read, move |v: &String, _| {
        if field.with_value(|t| t != v) {
            field.set_text(v.clone());
        }
    });
    field
}

type Edit = Rc<dyn Fn(&dyn Fn(&mut PlaygroundValue))>;

/// A prompt playground.
#[must_use]
#[expect(clippy::too_many_lines, reason = "the playground's panes in reading order")]
pub fn prompt_playground<M>(props: impl IntoValue<PromptPlaygroundProps, M>) -> Element {
    let source: Value<PromptPlaygroundProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local = Signal::new(gui::untracked(|| data.with(|p| p.default_value.clone())));
        let value = Computed::new(move || data.with(|p| p.value.clone()).unwrap_or_else(|| local.get()));
        let s1 = source.clone();
        let edit: Edit = Rc::new(move |f: &dyn Fn(&mut PlaygroundValue)| {
            let mut v = value.get_untracked();
            f(&mut v);
            let p = now(&s1);
            if p.value.is_none() {
                local.set(v.clone());
            }
            if let Some(cb) = p.on_value_change {
                let _ = cb.call(v);
            }
        });
        let disabled = Computed::new(move || data.with(|p| p.disabled));
        let status = Computed::new(move || data.with(|p| p.run.status));
        let running = Computed::new(move || matches!(status.get(), RunStatus::Waiting | RunStatus::Streaming));
        let missing = Computed::new(move || value.with(missing_of));
        // The Thinking label shows only after 300 ms of waiting.
        // Each wait has its own number, so a timer from an earlier wait never shows the label for a later one.
        let thinking = Signal::new(false);
        let wait_no = Signal::new(0_u64);
        let arm = move |s: RunStatus| {
            let n = wait_no.get_untracked().wrapping_add(1);
            wait_no.set(n);
            if s == RunStatus::Waiting {
                let _ = gui::clock::after(Duration::from_millis(300), move || {
                    if thinking.is_alive() && wait_no.get_untracked() == n {
                        thinking.set(true);
                    }
                });
            }
        };
        arm(gui::untracked(|| status.get()));
        let _ = gui::watch(
            move || status.get(),
            move |s: &RunStatus, _| {
                thinking.set(false);
                arm(*s);
            },
        );
        let s2 = source.clone();
        // One run per press: a Run re-entered while the app's `on_run` runs is dropped; a run waiting or streaming takes none.
        let asked = OnePress::new(move || data.with(|p| p.run.clone()));
        let run = Rc::new(move || {
            let p = now(&s2);
            if p.disabled || matches!(p.run.status, RunStatus::Waiting | RunStatus::Streaming) {
                return;
            }
            asked.run(|| {
                if let Some(f) = p.on_run {
                    let _ = f.call(value.with_untracked(playground_request));
                }
            });
        });
        let s3 = source.clone();
        let stop = Rc::new(move || {
            if let Some(f) = now(&s3).on_stop {
                let _ = f.call(());
            }
        });
        let saved: Signal<Option<Result<String, String>>> = Signal::new(None);
        let note = TextField::new(String::new());
        let s4 = source;
        let save = Rc::new(move || {
            let Some(f) = now(&s4).on_save_version else {
                return;
            };
            let n = note.text();
            let r = value.with_untracked(|v| f(v, n.trim()));
            if r.is_ok() {
                note.set_text(String::new());
            }
            saved.set(Some(r));
        });
        let (r1, r3, r4) = (run.clone(), run.clone(), run.clone());
        let r2 = run;
        let st1 = stop.clone();
        let params = Signal::new(gui::untracked(|| value.with(|v| v.parameters.clone())));
        let _ = gui::watch(
            move || value.with(|v| v.parameters.clone()),
            move |v: &ModelParametersValue, _| {
                if params.with_untracked(|p| p != v) {
                    params.set(v.clone());
                }
            },
        );
        let e_param = edit.clone();
        let e_model = edit.clone();
        let e_tools = edit.clone();
        let e_sys = edit.clone();
        let e_vars = edit.clone();
        let system = synced(move || value.with(|v| v.system.clone()));
        div()
            .named("prompt-playground")
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(14.0)
            .padding(14.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Enter) && (ev.modifiers.command || ev.modifiers.control) {
                    r1();
                    true
                } else if ev.is(NamedKey::Escape) && running.get_untracked() {
                    st1();
                    true
                } else {
                    false
                }
            })
            .child(
                div()
                    .flex_grow(3.0)
                    .flex_basis(380.0)
                    .min_width(0.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(10.0)
                    .child(
                        native_select(move || {
                            data.with(|p| {
                                p.models
                                    .iter()
                                    .map(|m| native_select_option(&m.id, &m.label))
                                    .collect::<Vec<_>>()
                            })
                        })
                        .value(move || value.with(|v| v.model.clone()))
                        .disabled(move || disabled.get())
                        .on_change(move |id: String| e_model(&move |v: &mut PlaygroundValue| v.model = id.clone()))
                        .class(|d, chevron| {
                            (
                                d.named("prompt-playground-model").aria_label("Model").width(220.0),
                                chevron,
                            )
                        }),
                    )
                    .child(
                        shadcn::textarea()
                            .field(system)
                            .named("prompt-playground-system")
                            .placeholder("System prompt")
                            .disabled(move || disabled.get())
                            .on_change(move |t: String| e_sys(&move |v: &mut PlaygroundValue| v.system = t.clone()))
                            .map(move |t| {
                                let r3 = r3.clone();
                                t.aria_label("System prompt")
                                    .min_height(90.0)
                                    .max_height(260.0)
                                    .text_size(13.0)
                                    .on_key_down(move |ev| run_key(ev, &*r3))
                            }),
                    )
                    .child(messages(value, disabled, edit.clone(), r4))
                    .child(variables(c, value, missing, disabled, e_vars))
                    .child(show(
                        move || data.with(|p| !p.tools.is_empty()),
                        move || {
                            let e_tools = e_tools.clone();
                            div()
                                .role(Role::Group)
                                .aria_label("Tools")
                                .display(Display::Flex)
                                .flex_wrap(true)
                                .gap(6.0)
                                .child(each(
                                    move || data.with(|p| p.tools.iter().map(|t| t.name.clone()).collect::<Vec<_>>()),
                                    Clone::clone,
                                    move |row| {
                                        let name = row.key();
                                        let e = e_tools.clone();
                                        let n2 = name.clone();
                                        let n3 = name.clone();
                                        let on = move || value.with(|v| v.tools.contains(&n2));
                                        let on2 = on.clone();
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .named("prompt-playground-tool")
                                            .child(text(name))
                                            .disabled(move || disabled.get())
                                            .on_click(move |_| {
                                                let n = n3.clone();
                                                e(&move |v: &mut PlaygroundValue| {
                                                    if v.tools.contains(&n) {
                                                        v.tools.retain(|t| *t != n);
                                                    } else {
                                                        v.tools.push(n.clone());
                                                    }
                                                });
                                            })
                                            .into_div()
                                            .aria_pressed(move || Some(on()))
                                            .background(move || {
                                                if on2() {
                                                    c.get().fill_active
                                                } else {
                                                    gui::Color::TRANSPARENT
                                                }
                                            })
                                    },
                                ))
                        },
                    ))
                    .child(
                        model_parameters()
                            .value(params)
                            .disabled(move || disabled.get())
                            .on_value_change(move |p| {
                                e_param(&move |v: &mut PlaygroundValue| v.parameters = p.clone())
                            }),
                    ),
            )
            .child(
                div()
                    .flex_grow(2.0)
                    .flex_basis(300.0)
                    .min_width(0.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(10.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .child(
                                show(
                                    move || running.get(),
                                    move || {
                                        let stop = stop.clone();
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .named("prompt-playground-stop")
                                            .child(icon(Icon::OctagonX).aria_hidden(true))
                                            .child(text("Stop"))
                                            .on_click(move |_| stop())
                                    },
                                )
                                .or_else(move || {
                                    let r2 = r2.clone();
                                    button(ButtonVariant::Default, ButtonSize::Sm)
                                        .named("prompt-playground-run")
                                        .child(text("Run"))
                                        .disabled(move || disabled.get() || asked.held())
                                        .on_click(move |_| r2())
                                })
                                .into_element(),
                            )
                            .child(text("Ctrl+Enter").text_size(11.5).text_color(move || c.get().fg_subtle))
                            .child(div().flex_grow(1.0))
                            .child(
                                text_bound(move || {
                                    cost_line(
                                        &data.with(|p| p.models.clone()),
                                        &value.get(),
                                        &data.with(|p| p.run.clone()),
                                    )
                                })
                                .named("prompt-playground-cost")
                                .text_size(12.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                            ),
                    )
                    .child(output(c, data, status, thinking))
                    .child(show(
                        move || data.with(|p| p.on_save_version.is_some()),
                        move || {
                            let save = save.clone();
                            let s2 = save.clone();
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(6.0)
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .gap(6.0)
                                        .child(
                                            shadcn::input()
                                                .field(note)
                                                .named("prompt-playground-note")
                                                .placeholder("What changed")
                                                .disabled(move || disabled.get())
                                                .map(move |t| {
                                                    let save = save.clone();
                                                    t.aria_label("Version note").flex_grow(1.0).on_key_down(move |ev| {
                                                        if ev.is(NamedKey::Enter)
                                                            && !ev.modifiers.command
                                                            && !ev.modifiers.control
                                                        {
                                                            save();
                                                            true
                                                        } else {
                                                            false
                                                        }
                                                    })
                                                }),
                                        )
                                        .child(
                                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                                .named("prompt-playground-save")
                                                .child(text("Save as version"))
                                                .disabled(move || disabled.get())
                                                .on_click(move |_| s2()),
                                        ),
                                )
                                .child(
                                    text_bound(move || match saved.get() {
                                        None => String::new(),
                                        Some(Ok(l)) => format!("Saved as {l}."),
                                        Some(Err(e)) => format!("Not saved. {e}"),
                                    })
                                    .named("prompt-playground-saved")
                                    .role(Role::Status)
                                    .aria_live(gui::Live::Polite)
                                    .text_size(12.0)
                                    .text_color(move || {
                                        if matches!(saved.get(), Some(Err(_))) {
                                            c.get().status.red.fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    }),
                                )
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}

fn cost_line(models: &[PlaygroundModel], v: &PlaygroundValue, run: &PlaygroundRun) -> String {
    if run.status == RunStatus::Idle {
        return String::new();
    }
    let req = playground_request(v);
    let (input, output, exact) = run.usage.map_or_else(
        || {
            let i = req
                .messages
                .iter()
                .fold(estimate(&req.system), |acc, m| acc.saturating_add(estimate(&m.text)));
            (i, estimate(&run.text), false)
        },
        |(i, o)| (i, o, true),
    );
    let about = if exact { "" } else { "about " };
    let mut s = format!("{about}{input} in · {output} out tokens");
    if let Some(m) = models.iter().find(|m| m.id == v.model)
        && let (Some(ip), Some(op)) = (m.input_price, m.output_price)
    {
        let fl = super::context_window_map::fl64;
        let cost = (fl(input) * ip + fl(output) * op) / 1_000_000.0;
        s.push_str(&format!(" · ${cost:.4}"));
    }
    s
}

/// Cmd or Ctrl+Enter inside a text area runs (the area would otherwise take the Enter).
fn run_key(ev: &gui::KeyEvent, run: &dyn Fn()) -> bool {
    if ev.is(NamedKey::Enter) && (ev.modifiers.command || ev.modifiers.control) {
        run();
        true
    } else {
        false
    }
}

fn messages(value: Computed<PlaygroundValue>, disabled: Computed<bool>, edit: Edit, run: Rc<dyn Fn()>) -> Div {
    let add = edit.clone();
    div()
        .named("prompt-playground-messages")
        .role(Role::List)
        .aria_label("Messages")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(each(
            move || value.with(|v| (0..v.messages.len()).collect::<Vec<_>>()),
            |i| *i,
            move |row| {
                let i = row.key();
                let msg = Computed::new(move || value.with(|v| v.messages.get(i).cloned()).unwrap_or_default());
                let field = synced(move || msg.with(|m| m.text.clone()));
                let (e1, e2, e3) = (edit.clone(), edit.clone(), edit.clone());
                let run = run.clone();
                div()
                    .role(Role::ListItem)
                    .display(Display::Flex)
                    .gap(6.0)
                    .align_items(Align::Start)
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("prompt-playground-role")
                            .aria_label(move || {
                                Some(format!(
                                    "{}, switch role of message {}",
                                    msg.with(|m| m.role.word()),
                                    i.saturating_add(1)
                                ))
                            })
                            .child(text_bound(move || msg.with(|m| m.role.word().to_owned())))
                            .disabled(move || disabled.get())
                            .on_click(move |_| {
                                e1(&move |v: &mut PlaygroundValue| {
                                    if let Some(m) = v.messages.get_mut(i) {
                                        m.role = if m.role == PlaygroundRole::User {
                                            PlaygroundRole::Assistant
                                        } else {
                                            PlaygroundRole::User
                                        };
                                    }
                                });
                            })
                            .into_div()
                            .width(92.0),
                    )
                    .child(
                        shadcn::textarea()
                            .field(field)
                            .named("prompt-playground-message")
                            .placeholder("Message")
                            .disabled(move || disabled.get())
                            .on_change(move |t: String| {
                                e2(&move |v: &mut PlaygroundValue| {
                                    if let Some(m) = v.messages.get_mut(i) {
                                        m.text = t.clone();
                                    }
                                });
                            })
                            .map(move |t| {
                                t.aria_label(move || Some(format!("Message {}", i.saturating_add(1))))
                                    .min_height(56.0)
                                    .flex_grow(1.0)
                                    .text_size(13.0)
                                    .on_key_down({
                                        let run = run.clone();
                                        move |ev| run_key(ev, &*run)
                                    })
                            }),
                    )
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::IconSm)
                            .named("prompt-playground-remove-message")
                            .aria_label(move || Some(format!("Remove message {}", i.saturating_add(1))))
                            .child(icon(Icon::X).aria_hidden(true))
                            .disabled(move || disabled.get())
                            .on_click(move |_| {
                                e3(&move |v: &mut PlaygroundValue| {
                                    if i < v.messages.len() {
                                        v.messages.remove(i);
                                    }
                                });
                            }),
                    )
            },
        ))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named("prompt-playground-add-message")
                .child(icon(Icon::Plus).aria_hidden(true))
                .child(text("Add message"))
                .disabled(move || disabled.get())
                .on_click(move |_| {
                    add(&|v: &mut PlaygroundValue| {
                        let role = match v.messages.last().map(|m| m.role) {
                            Some(PlaygroundRole::User) => PlaygroundRole::Assistant,
                            _ => PlaygroundRole::User,
                        };
                        v.messages.push(PlaygroundMessage::new(role, ""));
                    });
                }),
        )
}

fn variables(
    c: ChatcnHandle,
    value: Computed<PlaygroundValue>,
    missing: Computed<Vec<String>>,
    disabled: Computed<bool>,
    edit: Edit,
) -> Div {
    div()
        .named("prompt-playground-variables")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(each(
            move || value.with(|v| variables_of(v).into_iter().map(|(n, _)| n).collect::<Vec<_>>()),
            Clone::clone,
            move |row| {
                let name = row.key();
                let e = edit.clone();
                let n2 = name.clone();
                let n3 = name.clone();
                let n4 = name.clone();
                let field = synced(move || {
                    value.with(|v| {
                        v.variables
                            .iter()
                            .find(|(k, _)| *k == n2)
                            .map(|(_, x)| x.clone())
                            .unwrap_or_default()
                    })
                });
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(
                        text(format!("{{{{{name}}}}}"))
                            .width(150.0)
                            .text_size(12.5)
                            .font_family(move || c.mono())
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        shadcn::input()
                            .field(field)
                            .named("prompt-playground-variable")
                            .disabled(move || disabled.get())
                            .invalid(move || missing.with(|m| m.contains(&n3)))
                            .on_change(move |t: String| {
                                let n = n4.clone();
                                e(
                                    &move |v: &mut PlaygroundValue| match v.variables.iter_mut().find(|(k, _)| *k == n)
                                    {
                                        Some(slot) => slot.1 = t.clone(),
                                        None => v.variables.push((n.clone(), t.clone())),
                                    },
                                );
                            })
                            .map(move |t| {
                                let name = name.clone();
                                t.aria_label(move || Some(format!("Test value for {name}")))
                                    .flex_grow(1.0)
                            }),
                    )
            },
        ))
        .child(
            text_bound(move || {
                missing.with(|m| {
                    if m.is_empty() {
                        String::new()
                    } else {
                        format!("Missing: {}", m.join(", "))
                    }
                })
            })
            .named("prompt-playground-missing")
            .role(Role::Status)
            .aria_live(gui::Live::Polite)
            .text_size(12.0)
            .text_color(move || c.get().status.amber.fg),
        )
}

fn output(
    c: ChatcnHandle,
    data: Computed<PromptPlaygroundProps>,
    status: Computed<RunStatus>,
    thinking: Signal<bool>,
) -> Div {
    div()
        .named("prompt-playground-output")
        .role(Role::Region)
        .aria_label("Reply")
        // Busy while the reply is on its way; the finished reply is announced by its markdown.
        .aria_busy(move || matches!(status.get(), RunStatus::Waiting | RunStatus::Streaming))
        .min_height(200.0)
        .max_height(440.0)
        .overflow_y(Overflow::Scroll)
        .padding(12.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(show(
            move || status.get() == RunStatus::Idle,
            move || {
                text("Run to see the reply.")
                    .text_size(12.5)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(show(
            move || status.get() == RunStatus::Waiting && thinking.get(),
            move || {
                div()
                    .named("prompt-playground-thinking")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(
                        icon(Icon::LoaderCircle)
                            .aria_hidden(true)
                            .size(14.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(text("Thinking").text_size(12.5).text_color(move || c.get().fg_muted))
            },
        ))
        .child(show(
            move || {
                matches!(
                    status.get(),
                    RunStatus::Streaming | RunStatus::Done | RunStatus::Stopped | RunStatus::Error
                ) && data.with(|p| !p.run.text.is_empty())
            },
            move || {
                markdown(
                    MarkdownProps::default()
                        .text(move || data.with(|p| p.run.text.clone()))
                        .streaming(move || status.get() == RunStatus::Streaming),
                )
            },
        ))
        .child(show(
            move || status.get() == RunStatus::Stopped,
            move || {
                text("Stopped.")
                    .named("prompt-playground-stopped")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(show(
            move || status.get() == RunStatus::Error,
            move || {
                text_bound(move || data.with(|p| p.run.error.clone().unwrap_or_else(|| "The run failed.".to_owned())))
                    .named("prompt-playground-error")
                    .role(Role::Alert)
                    .text_size(12.5)
                    .text_color(move || c.get().status.red.fg)
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_fills_variables_and_drops_empty_messages() {
        let v = PlaygroundValue::new("m", "You help {{shop}}.")
            .messages(vec![
                PlaygroundMessage::new(PlaygroundRole::User, "Return {{order}}?"),
                PlaygroundMessage::default(),
            ])
            .variables(vec![("shop".into(), "Northwind".into())]);
        let r = playground_request(&v);
        assert_eq!(r.system, "You help Northwind.");
        assert_eq!(r.messages.len(), 1);
        assert_eq!(missing_of(&v), vec!["order".to_owned()]);
    }
}
