//! Agent config editor: an agent's name, model, system prompt, tools, temperature and output limit, beside the
//! saved versions. The footer says what changed against the version tagged Production, field by field ("2 changes
//! against v12: System prompt, Tools"), and the prompt's word diff marks added and removed words in colour and in a
//! hidden word each ("added", "removed"). Publish says what it did, or how to fix a failure, in a polite live
//! region; Discard goes back to Production; Load puts any version into the draft.
//!
//! Every field has a visible label; tool chips are checkboxes. Publishing is asynchronous: `on_publish` gets the
//! draft and a [`PublishReply`] to answer with, now or later; an answer to an older attempt, to a draft edited
//! since, or after the editor is gone, is dropped.

use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bind, Callback, Computed, Element, Live, Model, NamedKey, Role, Signal, Toggled, div, icon, text, text_bound,
};
use primitives::visually_hidden::{Hidden, visually_hidden};
use shadcn::{
    ButtonSize, ButtonVariant, Orientation, button, input, native_select, native_select_option, slider, textarea,
};

use crate::agents::format_ago;
use crate::agents::parts::Latest;
use crate::theme::{ChatcnHandle, use_chatcn};

/// An agent's configuration.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentConfig {
    /// Its name.
    pub name: String,
    /// The model's id.
    pub model: String,
    /// The system prompt.
    pub prompt: String,
    /// The ids of the tools it may call.
    pub tools: Vec<String>,
    /// Sampling temperature, 0 to 1.
    pub temperature: f32,
    /// The most tokens an answer may take.
    pub max_tokens: u32,
}

impl Eq for AgentConfig {}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            model: String::new(),
            prompt: String::new(),
            tools: Vec::new(),
            temperature: 0.3,
            max_tokens: 800,
        }
    }
}

impl AgentConfig {
    /// Agent `name` on `model`.
    #[must_use]
    pub fn new(name: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            model: model.into(),
            ..Self::default()
        }
    }

    setters!(name: String, model: String, prompt: String, tools: Vec<String>, temperature: f32, max_tokens: u32);

    /// The fields that differ from `other`, by their labels, in form order.
    #[must_use]
    pub fn changes_from(&self, other: &Self) -> Vec<&'static str> {
        let mut tools = (self.tools.clone(), other.tools.clone());
        tools.0.sort();
        tools.1.sort();
        [
            (self.name != other.name, "Name"),
            (self.model != other.model, "Model"),
            (self.prompt != other.prompt, "System prompt"),
            (tools.0 != tools.1, "Tools"),
            ((self.temperature - other.temperature).abs() > 0.001, "Temperature"),
            (self.max_tokens != other.max_tokens, "Max output tokens"),
        ]
        .into_iter()
        .filter_map(|(changed, label)| changed.then_some(label))
        .collect()
    }
}

/// A saved version.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentConfigVersion {
    /// Its id, sent to `on_restore`.
    pub id: String,
    /// Its label: "v12".
    pub label: String,
    /// Its tag: "Production", "Staging".
    pub tag: Option<String>,
    /// Who saved it.
    pub author: String,
    /// When, on the clock `now` is on.
    pub saved_at: Duration,
    /// What it holds.
    pub config: AgentConfig,
}

impl AgentConfigVersion {
    /// Version `id` labelled `label`, holding `config`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, config: AgentConfig) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tag: None,
            author: String::new(),
            saved_at: Duration::ZERO,
            config,
        }
    }

    setters!(tag: Option<String>, author: String, saved_at: Duration);
}

/// An option to choose: its id and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ConfigOption {
    /// Its id.
    pub id: String,
    /// Its words.
    pub label: String,
}

impl ConfigOption {
    /// Option `id` read as `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// How a publish went.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Publish {
    Idle,
    Publishing(u64),
    Done(String),
    Failed(String),
}

/// The answer to one publish: [`Self::done`] or [`Self::failed`], once, now or later.
#[derive(Clone, Copy, Debug)]
pub struct PublishReply {
    state: Signal<Publish>,
    attempt: u64,
}

impl PublishReply {
    fn answer(self, to: Publish) {
        if self.state.is_alive() && self.state.get_untracked() == Publish::Publishing(self.attempt) {
            self.state.set(to);
        }
    }

    /// It published; `words` say what ("Published v14.").
    pub fn done(self, words: impl Into<String>) {
        self.answer(Publish::Done(words.into()));
    }

    /// It failed; `how_to_fix` says why and what to do.
    pub fn failed(self, how_to_fix: impl Into<String>) {
        self.answer(Publish::Failed(how_to_fix.into()));
    }
}

/// What an agent config editor shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentConfigEditorProps {
    /// Saved versions, newest first; the one tagged Production is the baseline.
    pub versions: Vec<AgentConfigVersion>,
    /// The models offered.
    pub models: Vec<ConfigOption>,
    /// The tools offered.
    pub tools: Vec<ConfigOption>,
    /// Gets the draft and the reply to answer with.
    pub on_publish: Option<Callback<(AgentConfig, PublishReply)>>,
    /// Hears a version loaded into the draft.
    pub on_restore: Option<Callback<String>>,
    /// Now, on the versions' clock; `None` is gui's clock.
    pub now: Option<Duration>,
}

impl AgentConfigEditorProps {
    /// An editor over `versions`, choosing from `models` and `tools`.
    #[must_use]
    pub fn new(versions: Vec<AgentConfigVersion>, models: Vec<ConfigOption>, tools: Vec<ConfigOption>) -> Self {
        Self {
            versions,
            models,
            tools,
            on_publish: None,
            on_restore: None,
            now: None,
        }
    }

    setters!(now: Option<Duration>);

    /// Set [`on_publish`](Self::on_publish).
    #[must_use]
    pub fn on_publish(mut self, f: impl Fn(AgentConfig, PublishReply) + 'static) -> Self {
        self.on_publish = Some(Callback::new(move |(c, r): (AgentConfig, PublishReply)| f(c, r)));
        self
    }

    /// Set [`on_restore`](Self::on_restore): `f(version id)`.
    #[must_use]
    pub fn on_restore(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_restore = Some(Callback::new(f));
        self
    }

    /// The version the draft is compared with: the one tagged Production, else the newest.
    fn baseline(&self) -> Option<&AgentConfigVersion> {
        self.versions
            .iter()
            .find(|v| v.tag.as_deref() == Some("Production"))
            .or_else(|| self.versions.first())
    }
}

/// How a word changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WordChange {
    /// In both.
    Same,
    /// Only in the new text.
    Added,
    /// Only in the old text.
    Removed,
}

/// The words of `new` against `old`, in order, each kept, added or removed (a longest common subsequence of words;
/// past 4,000 words a side, all of `old` is removed and all of `new` added).
#[must_use]
pub fn word_diff(old: &str, new: &str) -> Vec<(WordChange, String)> {
    let a: Vec<&str> = old.split_whitespace().collect();
    let b: Vec<&str> = new.split_whitespace().collect();
    let words = |v: &[&str], k: WordChange| v.iter().map(|w| (k, (*w).to_owned())).collect::<Vec<_>>();
    if a.len() > 4_000 || b.len() > 4_000 {
        let mut out = words(&a, WordChange::Removed);
        out.extend(words(&b, WordChange::Added));
        return out;
    }
    let (n, m) = (a.len(), b.len());
    let width = m.saturating_add(1);
    // lcs[i * width + j]: the common words of a[i..] and b[j..].
    let mut lcs = vec![0u32; n.saturating_add(1).saturating_mul(width)];
    let at = |i: usize, j: usize| i.saturating_mul(width).saturating_add(j);
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let v = if a.get(i) == b.get(j) {
                lcs.get(at(i.saturating_add(1), j.saturating_add(1)))
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(1)
            } else {
                let down = lcs.get(at(i.saturating_add(1), j)).copied().unwrap_or(0);
                let right = lcs.get(at(i, j.saturating_add(1))).copied().unwrap_or(0);
                down.max(right)
            };
            if let Some(slot) = lcs.get_mut(at(i, j)) {
                *slot = v;
            }
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        match (a.get(i), b.get(j)) {
            (Some(x), Some(y)) if x == y => {
                out.push((WordChange::Same, (*x).to_owned()));
                i = i.saturating_add(1);
                j = j.saturating_add(1);
            }
            (Some(x), Some(_))
                if lcs.get(at(i.saturating_add(1), j)).copied().unwrap_or(0)
                    >= lcs.get(at(i, j.saturating_add(1))).copied().unwrap_or(0) =>
            {
                out.push((WordChange::Removed, (*x).to_owned()));
                i = i.saturating_add(1);
            }
            (_, Some(y)) => {
                out.push((WordChange::Added, (*y).to_owned()));
                j = j.saturating_add(1);
            }
            (Some(x), None) => {
                out.push((WordChange::Removed, (*x).to_owned()));
                i = i.saturating_add(1);
            }
            (None, None) => break,
        }
    }
    out
}

/// About how many tokens `text` takes: a token per four characters.
#[must_use]
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

/// An agent config editor being built: the draft is the caller's (`value`, `model`) or its own (`default_value`).
#[must_use]
pub struct AgentConfigEditor {
    props: gui::value::Value<AgentConfigEditorProps>,
    value: Bind<AgentConfig>,
}

/// An agent config editor over `props` (a value, or a closure).
pub fn agent_config_editor<M>(props: impl IntoValue<AgentConfigEditorProps, M>) -> AgentConfigEditor {
    AgentConfigEditor {
        props: props.into_value(),
        value: Bind::default(),
    }
}

impl AgentConfigEditor {
    /// The draft is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<AgentConfig>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The draft is the caller's, read from `value`; edits go to [`Self::on_value_change`].
    pub fn value<M>(mut self, value: impl IntoValue<AgentConfig, M>) -> Self {
        let value = value.into_value();
        self.value = self.value.with_value(move || crate::read(&value));
        self
    }

    /// The draft starts at `value`, kept by the editor.
    pub fn default_value(mut self, value: AgentConfig) -> Self {
        self.value = self.value.with_default(value);
        self
    }

    /// Hears every edit.
    pub fn on_value_change(mut self, f: impl Into<Callback<AgentConfig>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

/// A text the field and the draft keep equal both ways.
fn field_text(
    value: once::UseModel<AgentConfig>,
    get: impl Fn(&AgentConfig) -> String + Copy + 'static,
    set: impl Fn(&mut AgentConfig, String) + Copy + 'static,
) -> Signal<String> {
    let s = Signal::new(gui::untrack(|| value.with(get)).unwrap_or_default());
    gui::watch(
        move || value.with(get).unwrap_or_default(),
        move |v, _| s.set(v.clone()),
    );
    gui::watch(
        move || s.get(),
        move |t, _| {
            if gui::untrack(|| value.with(get)).as_ref() != Some(t) {
                value.update(|c| set(c, t.clone()));
            }
        },
    );
    s
}

impl IntoElement for AgentConfigEditor {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let value = once::use_model(value);
            let draft = Computed::new(move || value.get().unwrap_or_default());
            let base = Computed::new(move || data.with(|p| p.baseline().cloned()));
            let base_label = move || base.with(|b| b.as_ref().map(|v| v.label.clone()).unwrap_or_default());
            let changes = Computed::new(move || {
                base.with(|b| {
                    b.as_ref()
                        .map(|v| draft.with(|d| d.changes_from(&v.config)))
                        .unwrap_or_default()
                })
            });
            let publish = Signal::new(Publish::Idle);
            let attempts = Signal::new(0u64);
            // An edit clears the last result and orphans a publish in flight: its answer is for the draft before.
            gui::watch(
                move || draft.get(),
                move |_, _| {
                    if publish.get_untracked() != Publish::Idle {
                        publish.set(Publish::Idle);
                    }
                },
            );
            let name = field_text(value, |c| c.name.clone(), |c, t| c.name = t);
            let prompt = field_text(value, |c| c.prompt.clone(), |c, t| c.prompt = t);
            let max_tokens = field_text(
                value,
                |c| c.max_tokens.to_string(),
                |c, t| {
                    if let Ok(n) = t.trim().parse::<u32>() {
                        c.max_tokens = n;
                    }
                },
            );
            let temperature: Signal<Vec<f64>> = Signal::new(vec![f64::from(
                gui::untrack(|| value.with(|c| c.temperature)).unwrap_or(0.3),
            )]);
            gui::watch(
                move || value.with(|c| c.temperature).unwrap_or(0.3),
                move |t, _| {
                    if temperature.with_untracked(|v| v.first().copied()) != Some(f64::from(*t)) {
                        temperature.set(vec![f64::from(*t)]);
                    }
                },
            );
            let diff_open = Signal::new(true);
            let start_publish = move || {
                if matches!(publish.get_untracked(), Publish::Publishing(_)) {
                    return;
                }
                let Some(f) = latest.now(|p| p.on_publish.clone()) else {
                    return;
                };
                let attempt = attempts.get_untracked().saturating_add(1);
                attempts.set(attempt);
                publish.set(Publish::Publishing(attempt));
                let _ = f.call((
                    draft.get_untracked(),
                    PublishReply {
                        state: publish,
                        attempt,
                    },
                ));
            };
            let label = |words: &'static str| {
                text(words)
                    .text_size(13.0)
                    .font_weight(600)
                    .text_color(move || c.get().fg)
            };
            let main = div()
                .flex_grow(1.0)
                .min_width(0.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(16.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(16.0)
                        .child(
                            div()
                                .flex_grow(1.0)
                                .flex_basis(0.0)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(6.0)
                                .child(label("Name"))
                                .child(
                                    input()
                                        .named("agent-config-name")
                                        .model(name)
                                        .map(|t| t.aria_label("Name")),
                                ),
                        )
                        .child(
                            div()
                                .flex_grow(1.0)
                                .flex_basis(0.0)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(6.0)
                                .child(label("Model"))
                                .child(
                                    native_select(move || {
                                        data.with(|p| {
                                            p.models
                                                .iter()
                                                .map(|m| native_select_option(&m.id, &m.label))
                                                .collect::<Vec<_>>()
                                        })
                                    })
                                    .value(move || draft.with(|d| d.model.clone()))
                                    .on_change(move |m: String| value.update(|c| c.model = m))
                                    .class(|d, chevron| {
                                        (
                                            d.named("agent-config-model")
                                                .aria_label("Model")
                                                .width(Length::Fraction(1.0)),
                                            chevron,
                                        )
                                    }),
                                ),
                        ),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(6.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .justify_content(Justify::Between)
                                .align_items(Align::Center)
                                .child(label("System prompt"))
                                .child(
                                    text_bound(move || {
                                        format!("About {} tokens", draft.with(|d| estimate_tokens(&d.prompt)))
                                    })
                                    .named("agent-config-tokens")
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle),
                                ),
                        )
                        .child(
                            textarea()
                                .named("agent-config-prompt")
                                .model(prompt)
                                .map(|t| t.aria_label("System prompt"))
                                .min_height(180.0),
                        )
                        .child(show(
                            move || changes.with(|ch| ch.contains(&"System prompt")),
                            move || prompt_diff(c, data, draft, diff_open, base_label),
                        )),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .child(label("Tools"))
                        .child(
                            div()
                                .named("agent-config-tools")
                                .role(Role::Group)
                                .aria_label("Tools")
                                .display(Display::Flex)
                                .flex_wrap(true)
                                .gap(6.0)
                                .child(each(
                                    move || data.with(|p| p.tools.clone()),
                                    |t: &ConfigOption| t.id.clone(),
                                    move |row| tool_chip(c, value, draft, row),
                                )),
                        ),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(16.0)
                        .child(
                            div()
                                .flex_grow(1.0)
                                .flex_basis(0.0)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(10.0)
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .justify_content(Justify::Between)
                                        .child(label("Temperature"))
                                        .child(
                                            text_bound(move || format!("{:.1}", draft.with(|d| d.temperature)))
                                                .named("agent-config-temperature-value")
                                                .text_size(12.0)
                                                .tabular_nums(true)
                                                .text_color(move || c.get().fg_muted),
                                        ),
                                )
                                .child(
                                    slider(Orientation::Horizontal)
                                        .named("agent-config-temperature")
                                        .model(temperature)
                                        .min(0.0)
                                        .max(1.0)
                                        .step(0.1)
                                        .on_change(move |v: Vec<f64>| {
                                            if let Some(t) = v.first() {
                                                let t = format!("{t:.1}").parse::<f32>().unwrap_or(0.0);
                                                value.update(|c| c.temperature = t);
                                            }
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex_grow(1.0)
                                .flex_basis(0.0)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(6.0)
                                .child(label("Max output tokens"))
                                .child(
                                    input()
                                        .named("agent-config-max-tokens")
                                        .model(max_tokens)
                                        .map(|t| t.aria_label("Max output tokens")),
                                ),
                        ),
                )
                .child(footer(c, value, data, changes, base_label, publish, start_publish));
            div()
                .named("agent-config-editor")
                .display(Display::Flex)
                .gap(24.0)
                .align_items(Align::Start)
                .child(main)
                .child(versions(c, latest, data, value))
        })
        .into_element()
    }
}

/// The prompt's changes against the baseline, word by word, behind a toggle.
fn prompt_diff(
    c: ChatcnHandle,
    data: Computed<AgentConfigEditorProps>,
    draft: Computed<AgentConfig>,
    open: Signal<bool>,
    base_label: impl Fn() -> String + Copy + 'static,
) -> gui::Div {
    let words = Computed::new(move || {
        let old = data.with(|p| p.baseline().map(|v| v.config.prompt.clone()).unwrap_or_default());
        draft
            .with(|d| word_diff(&old, &d.prompt))
            .into_iter()
            .enumerate()
            .collect::<Vec<_>>()
    });
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            div()
                .named("agent-config-diff-toggle")
                .role(Role::Button)
                .focusable()
                .aria_expanded(move || Some(open.get()))
                .cursor(Cursor::Pointer)
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle)
                .on_click(move |_| open.update(|o| *o = !*o))
                .on_key_down(move |ev| {
                    let hit = ev.is(NamedKey::Enter) || ev.is(NamedKey::Space);
                    if hit {
                        open.update(|o| *o = !*o);
                    }
                    hit
                })
                .child(text_bound(move || {
                    let verb = if open.get() { "Hide" } else { "Show" };
                    format!("{verb} changes against {}", base_label())
                })),
        )
        .child(show(
            move || open.get(),
            move || {
                div()
                    .named("agent-config-diff")
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .column_gap(4.0)
                    .row_gap(2.0)
                    .padding(12.0)
                    .radius(move || c.get().radius.lg)
                    .background(move || c.get().inset)
                    .text_size(13.0)
                    .line_height(gui::LineHeight::Px(22.0))
                    .child(each(
                        move || words.get(),
                        |(i, w): &(usize, (WordChange, String))| (*i, w.0, w.1.clone()),
                        move |row| {
                            let kind = move || row.with_item(|(_, w)| w.0);
                            let word = move || row.with_item(|(_, w)| w.1.clone());
                            let hidden = move || match kind() {
                                WordChange::Added => "added ",
                                WordChange::Removed => "removed ",
                                WordChange::Same => "",
                            };
                            div()
                                .named("agent-config-diff-word")
                                .position(Position::Relative)
                                .padding_x(move || if kind() == WordChange::Same { 0.0 } else { 2.0 })
                                .radius(move || c.get().radius.xs)
                                .background(move || match kind() {
                                    WordChange::Added => Some(c.get().status.green.bg),
                                    WordChange::Removed | WordChange::Same => None,
                                })
                                .text_color(move || match kind() {
                                    WordChange::Added => c.get().fg,
                                    WordChange::Removed => c.get().status.red.fg,
                                    WordChange::Same => c.get().fg_muted,
                                })
                                .line_through(move || kind() == WordChange::Removed)
                                .child(show(
                                    move || kind() != WordChange::Same,
                                    move || {
                                        visually_hidden(
                                            div().child(text_bound(move || hidden().to_owned())),
                                            Hidden::Visually,
                                        )
                                    },
                                ))
                                .child(text_bound(word))
                        },
                    ))
            },
        ))
}

/// A tool the agent may call: a checkbox chip.
fn tool_chip(
    c: ChatcnHandle,
    value: once::UseModel<AgentConfig>,
    draft: Computed<AgentConfig>,
    row: gui::component::Row<ConfigOption, String>,
) -> gui::Div {
    let on = move || draft.with(|d| d.tools.contains(&row.key()));
    let flip = move || {
        let id = row.key();
        value.update(|c| {
            if let Some(at) = c.tools.iter().position(|t| *t == id) {
                c.tools.remove(at);
            } else {
                c.tools.push(id);
            }
        });
    };
    let i = Interaction::new();
    div()
        .named("agent-config-tool")
        .role(Role::CheckBox)
        .focusable()
        .interaction(i)
        .aria_label(move || Some(row.with_item(|t| t.label.clone())))
        .aria_checked(move || Some(Toggled::from(on())))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_x(10.0)
        .padding_y(6.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || on().then(|| c.get().fill_active))
        .text_color(move || if on() { c.get().fg } else { c.get().fg_subtle })
        .font_family(move || c.mono())
        .text_size(12.0)
        .icon_size(12.0)
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| gui::Ring::new(2.0, c.get().accent)))
        .on_click(move |_| flip())
        .on_key_down(move |ev| {
            let hit = ev.is(NamedKey::Space);
            if hit {
                flip();
            }
            hit
        })
        .child(show(on, || icon(gui::Icon::Check)))
        .child(text_bound(move || row.with_item(|t| t.label.clone())))
}

/// What changed, the publish result, Discard and Publish.
fn footer(
    c: ChatcnHandle,
    value: once::UseModel<AgentConfig>,
    data: Computed<AgentConfigEditorProps>,
    changes: Computed<Vec<&'static str>>,
    base_label: impl Fn() -> String + Copy + 'static,
    publish: Signal<Publish>,
    start_publish: impl Fn() + Copy + 'static,
) -> gui::Div {
    let none = move || changes.with(Vec::is_empty);
    let busy = move || matches!(publish.get(), Publish::Publishing(_));
    let summary = move || {
        changes.with(|ch| match ch.len() {
            0 => format!("Matches {}.", base_label()),
            n => format!(
                "{} against {}: {}",
                if n == 1 {
                    "1 change".to_owned()
                } else {
                    format!("{n} changes")
                },
                base_label(),
                ch.join(", ")
            ),
        })
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding_top(16.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .child(
                    text_bound(summary)
                        .named("agent-config-summary")
                        .flex_grow(1.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("agent-config-discard")
                        .disabled(move || none() || busy())
                        .on_click(move |_| {
                            if let Some(b) = data.with_untracked(|p| p.baseline().map(|v| v.config.clone())) {
                                value.set(b);
                            }
                        })
                        .child("Discard changes"),
                )
                .child(
                    button(ButtonVariant::Default, ButtonSize::Sm)
                        .named("agent-config-publish")
                        .disabled(move || none() || busy() || data.with(|p| p.on_publish.is_none()))
                        .on_click(move |_| start_publish())
                        .child(text_bound(move || {
                            if busy() { "Publishing…" } else { "Publish version" }.to_owned()
                        })),
                ),
        )
        .child(
            text_bound(move || match publish.get() {
                Publish::Done(w) | Publish::Failed(w) => w,
                Publish::Idle | Publish::Publishing(_) => String::new(),
            })
            .named("agent-config-result")
            .role(Role::Status)
            .aria_live(Live::Polite)
            .text_size(13.0)
            .text_color(move || {
                if matches!(publish.get(), Publish::Failed(_)) {
                    c.get().status.red.fg
                } else {
                    c.get().fg_muted
                }
            }),
        )
}

/// The saved versions, newest first, each loadable into the draft.
fn versions(
    c: ChatcnHandle,
    latest: Latest<AgentConfigEditorProps>,
    data: Computed<AgentConfigEditorProps>,
    value: once::UseModel<AgentConfig>,
) -> gui::Div {
    let now = move || data.with(|p| p.now).unwrap_or_else(gui::clock::current_time);
    div()
        .named("agent-config-versions")
        .width(240.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            text("Versions")
                .text_size(12.0)
                .font_weight(500)
                .padding_bottom(8.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            div()
                .role(Role::List)
                .aria_label("Versions")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(each(
                    move || data.with(|p| p.versions.clone()),
                    |v: &AgentConfigVersion| v.id.clone(),
                    move |row| {
                        div()
                            .named("agent-config-version")
                            .role(Role::ListItem)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .padding_y(8.0)
                            .border_bottom(1.0)
                            .border_color(move || c.get().border)
                            .child(
                                div()
                                    .flex_grow(1.0)
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .gap(2.0)
                                    .child(
                                        div()
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(6.0)
                                            .child(
                                                text_bound(move || row.with_item(|v| v.label.clone()))
                                                    .text_size(13.0)
                                                    .font_weight(600)
                                                    .text_color(move || c.get().fg),
                                            )
                                            .child(show(
                                                move || row.with_item(|v| v.tag.is_some()),
                                                move || {
                                                    text_bound(move || {
                                                        row.with_item(|v| v.tag.clone().unwrap_or_default())
                                                    })
                                                    .named("agent-config-tag")
                                                    .padding_x(6.0)
                                                    .padding_y(1.0)
                                                    .radius(move || c.get().radius.xs)
                                                    .background(move || c.get().fill)
                                                    .text_size(11.0)
                                                    .text_color(move || c.get().fg)
                                                },
                                            )),
                                    )
                                    .child(
                                        text_bound(move || {
                                            row.with_item(|v| {
                                                format!(
                                                    "{}, {}",
                                                    v.author,
                                                    format_ago(now().saturating_sub(v.saved_at))
                                                )
                                            })
                                        })
                                        .text_size(11.0)
                                        .text_color(move || c.get().fg_subtle),
                                    ),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .named("agent-config-load")
                                    .aria_label(move || Some(format!("Load {}", row.with_item(|v| v.label.clone()))))
                                    .on_click(move |_| {
                                        value.set(row.item_untracked().config);
                                        if let Some(f) = latest.now(|p| p.on_restore.clone()) {
                                            let _ = f.call(row.key());
                                        }
                                    })
                                    .child("Load"),
                            )
                    },
                )),
        )
}
