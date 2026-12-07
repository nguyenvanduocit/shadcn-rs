//! Template composer: prompt templates with fillable slots inline in the sentence. `{{name}}` and
//! `{{name:default}}` mark the slots (a slot with a default is optional). Picking a template (the Templates button,
//! or `/` in the empty composer) lays the sentence out with each slot as an inline field named for what goes there;
//! a filled slot drops its chip for a dotted rule so the prompt reads like prose. Send with required slots empty
//! does not send: it moves to the first blank, marks the rest and names them under the composer. Edit as text turns
//! the template into a plain draft with blanks kept as `[Label]`. With no template it is [`prompt_input`].
//!
//! Keys: Tab and Shift+Tab move between slots (past the last, Tab moves on as usual), Right and Left at a slot's
//! edge cross into the neighbouring slot, Backspace in an empty slot goes back one, Enter sends or jumps to the first
//! blank, Escape stops a streaming reply. Focus moves are instant; a filled slot settles over 200 ms.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Element, FocusHandle, Icon, KeyEvent, Live, NamedKey, Role, Signal, TextField, div, icon, text,
    text_bound, text_input,
};

use super::mention_menu::{MentionMenuHandle, MenuSide, trigger_at};
use super::prompt_input::{PromptEditor, PromptInputHandle, PromptInputProps, prompt_input, prompt_input_button};
use super::send_button::{SendButtonProps, SendStatus, send_button};
use super::slash_menu::{SlashCommand, SlashMenuProps, slash_menu};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Per slot details.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlotInfo {
    /// Its label; the name, spaced and capitalized, by default.
    pub label: Option<String>,
    /// It may stay empty.
    pub optional: bool,
}

impl SlotInfo {
    setters!(label: Option<String>, optional: bool);
}

/// A template.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ComposerTemplate {
    /// Unique among the templates.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is for.
    pub description: Option<String>,
    /// The sentence with `{{name}}` and `{{name:default}}` slots.
    pub template: String,
    /// Per slot details, by slot name.
    pub slots: Vec<(String, SlotInfo)>,
}

impl ComposerTemplate {
    /// A template `id` named `name` over `template`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, template: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            template: template.into(),
            ..Self::default()
        }
    }

    setters!(description: Option<String>, slots: Vec<(String, SlotInfo)>);

    /// The sentence in parts. A slot is a `}}` and the nearest `{{` before it, with a name and on one line: an
    /// unmatched `{{`, or one with an empty name, stays text, and no text is ever dropped.
    #[must_use]
    pub fn parts(&self) -> Vec<TemplatePart> {
        let mut out: Vec<TemplatePart> = Vec::new();
        let mut text = String::new();
        let mut rest = self.template.as_str();
        while let Some(close) = rest.find("}}") {
            let head = rest.get(..close).unwrap_or("");
            let slot = head.rfind("{{").and_then(|open| {
                let inner = head.get(open.saturating_add(2)..).unwrap_or("");
                let name = crate::composer::rich_prompt_input::slot_name(inner)?;
                let default = inner.split_once(':').map(|(_, d)| d.trim().to_owned());
                Some((open, name.to_owned(), default))
            });
            match slot {
                Some((open, name, default)) => {
                    text.push_str(head.get(..open).unwrap_or(""));
                    if !text.is_empty() {
                        out.push(TemplatePart::Text(std::mem::take(&mut text)));
                    }
                    out.push(TemplatePart::Slot { name, default });
                }
                None => {
                    text.push_str(head);
                    text.push_str("}}");
                }
            }
            rest = rest.get(close.saturating_add(2)..).unwrap_or("");
        }
        text.push_str(rest);
        if !text.is_empty() {
            out.push(TemplatePart::Text(text));
        }
        out
    }

    /// The slots in order, each once: name, label, default, optional.
    #[must_use]
    pub fn slot_list(&self) -> Vec<Slot> {
        let mut out: Vec<Slot> = Vec::new();
        for p in self.parts() {
            if let TemplatePart::Slot { name, default } = p
                && !out.iter().any(|s| s.name == name)
            {
                let info = self
                    .slots
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, i)| i.clone())
                    .unwrap_or_default();
                let label = info.label.clone().unwrap_or_else(|| labelled(&name));
                out.push(Slot {
                    optional: info.optional || default.is_some(),
                    name,
                    label,
                    default,
                });
            }
        }
        out
    }
}

/// A slot of a template.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Slot {
    /// Its name.
    pub name: String,
    /// Its label.
    pub label: String,
    /// Its default value.
    pub default: Option<String>,
    /// It may stay empty.
    pub optional: bool,
}

/// A part of a template's sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplatePart {
    /// Words.
    Text(String),
    /// A slot.
    Slot {
        /// Its name.
        name: String,
        /// Its default.
        default: Option<String>,
    },
}

/// `order_number` as `Order number`.
fn labelled(name: &str) -> String {
    let spaced = name.replace(['_', '-'], " ");
    let mut cs = spaced.chars();
    cs.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(cs).collect())
}

/// What is sent.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TemplateSubmit {
    /// The finished prompt.
    pub text: String,
    /// The template's id, if one was used.
    pub template: Option<String>,
    /// What was typed in each slot.
    pub values: Vec<(String, String)>,
}

/// Every string the element shows or says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TemplateComposerLabels {
    /// The Templates button.
    pub templates: String,
    /// The Edit as text button.
    pub edit_as_text: String,
    /// The close button.
    pub close: String,
    /// The placeholder without a template.
    pub placeholder: String,
}

impl Default for TemplateComposerLabels {
    fn default() -> Self {
        Self {
            templates: "Templates".to_owned(),
            edit_as_text: "Edit as text".to_owned(),
            close: "Close template".to_owned(),
            placeholder: "Ask anything, or type / for a template\u{2026}".to_owned(),
        }
    }
}

/// What the template composer shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct TemplateComposerProps {
    /// The free composer: status, disabled, `on_stop`; its `on_submit` is not used (see [`Self::on_submit`]).
    pub prompt: PromptInputProps,
    /// The templates.
    pub templates: Vec<ComposerTemplate>,
    /// The active template from outside (controlled): a value or a closure.
    pub template: Option<Value<Option<String>>>,
    /// The template it starts with.
    pub default_template: Option<String>,
    /// What the slots start with.
    pub default_values: Vec<(String, String)>,
    /// `/` in the empty composer opens the templates.
    pub slash_opens: bool,
    /// Show the blocked send hint now.
    pub show_missing: Value<bool>,
    /// Every string.
    pub labels: TemplateComposerLabels,
    /// Called once every required slot is filled (or with free text).
    pub on_submit: Option<Callback<TemplateSubmit>>,
    /// Hears the active template.
    pub on_template_change: Option<Callback<Option<String>>>,
    /// Hears the slots' values.
    pub on_values_change: Option<Callback<Vec<(String, String)>>>,
}

impl Default for TemplateComposerProps {
    fn default() -> Self {
        Self {
            prompt: PromptInputProps::default(),
            templates: Vec::new(),
            template: None,
            default_template: None,
            default_values: Vec::new(),
            slash_opens: true,
            show_missing: Value::Fixed(false),
            labels: TemplateComposerLabels::default(),
            on_submit: None,
            on_template_change: None,
            on_values_change: None,
        }
    }
}

impl TemplateComposerProps {
    setters!(
        prompt: PromptInputProps,
        templates: Vec<ComposerTemplate>,
        default_template: Option<String>,
        default_values: Vec<(String, String)>,
        slash_opens: bool,
        labels: TemplateComposerLabels,
    );

    /// Set [`template`](Self::template): a value or a closure.
    #[must_use]
    pub fn template<M>(mut self, template: impl IntoValue<Option<String>, M>) -> Self {
        self.template = Some(template.into_value());
        self
    }

    /// Set [`show_missing`](Self::show_missing): a value or a closure.
    #[must_use]
    pub fn show_missing<M>(mut self, shown: impl IntoValue<bool, M>) -> Self {
        self.show_missing = shown.into_value();
        self
    }

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(TemplateSubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// Set [`on_template_change`](Self::on_template_change).
    #[must_use]
    pub fn on_template_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_template_change = Some(Callback::new(f));
        self
    }

    /// Set [`on_values_change`](Self::on_values_change).
    #[must_use]
    pub fn on_values_change(mut self, f: impl Fn(Vec<(String, String)>) + 'static) -> Self {
        self.on_values_change = Some(Callback::new(f));
        self
    }
}

/// The state every part reads.
#[derive(Clone, Copy)]
struct State {
    active: Signal<Option<String>>,
    values: Signal<Vec<(String, String)>>,
    /// A send was blocked: blanks are marked and named.
    blocked: Signal<bool>,
    /// The free text, carried into "Edit as text".
    draft: Signal<String>,
}

impl State {
    fn value(&self, name: &str) -> String {
        self.values.with(|v| {
            v.iter()
                .find(|(n, _)| n == name)
                .map(|(_, x)| x.clone())
                .unwrap_or_default()
        })
    }

    fn set_value(&self, name: &str, value: String) {
        let same = self
            .values
            .with_untracked(|v| v.iter().any(|(n, x)| n == name && *x == value));
        if same {
            return;
        }
        self.values.update(|v| match v.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = value,
            None => v.push((name.to_owned(), value)),
        });
    }
}

/// The required slots of `t` still empty.
fn blanks(t: &ComposerTemplate, values: &[(String, String)]) -> Vec<Slot> {
    t.slot_list()
        .into_iter()
        .filter(|s| {
            !s.optional
                && values
                    .iter()
                    .find(|(n, _)| *n == s.name)
                    .is_none_or(|(_, v)| v.trim().is_empty())
        })
        .collect()
}

/// The finished prompt: values in, defaults for optional slots left empty, `[Label]` for blanks when `keep`.
fn compose(t: &ComposerTemplate, values: &[(String, String)], keep: bool) -> String {
    let slots = t.slot_list();
    t.parts()
        .into_iter()
        .map(|p| match p {
            TemplatePart::Text(s) => s,
            TemplatePart::Slot { name, default } => {
                let v = values
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| v.trim().to_owned())
                    .unwrap_or_default();
                if !v.is_empty() {
                    v
                } else if let Some(d) = default {
                    d
                } else if keep {
                    format!(
                        "[{}]",
                        slots
                            .iter()
                            .find(|s| s.name == name)
                            .map_or(name.clone(), |s| s.label.clone())
                    )
                } else {
                    String::new()
                }
            }
        })
        .collect()
}

/// A template composer being built.
#[must_use]
pub struct TemplateComposer {
    props: TemplateComposerProps,
}

/// A template composer. Names: `template-composer`, the sentence `template-composer-sentence`, each slot
/// `template-slot`, the blocked send hint `template-composer-missing`.
pub fn template_composer(props: TemplateComposerProps) -> TemplateComposer {
    TemplateComposer { props }
}

impl IntoElement for TemplateComposer {
    #[expect(clippy::too_many_lines, reason = "one composer, wired in one place")]
    fn into_element(self) -> Element {
        let Self { props } = self;
        once::component(move || {
            let c = use_chatcn();
            let props = Rc::new(props);
            let first_values: Vec<(String, String)> = props.default_values.clone();
            let state = State {
                active: Signal::new(props.default_template.clone()),
                values: Signal::new(first_values),
                blocked: Signal::new(false),
                draft: Signal::new(String::new()),
            };
            if let Some(t) = props.template.clone() {
                gui::watch(move || crate::read(&t), move |id, _| state.active.set(id.clone()));
            }
            if let Some(f) = props.on_template_change.clone() {
                gui::watch(
                    move || state.active.get(),
                    move |id, _| {
                        let _ = f.call(id.clone());
                    },
                );
            }
            if let Some(f) = props.on_values_change.clone() {
                gui::watch(
                    move || state.values.get(),
                    move |v, _| {
                        let _ = f.call(v.clone());
                    },
                );
            }
            // A template picked: its defaults fill what is still empty, and the blocked mark clears.
            let fill = {
                let props = Rc::clone(&props);
                move |id: &Option<String>| {
                    state.blocked.set(false);
                    if let Some(t) = id.as_ref().and_then(|id| props.templates.iter().find(|t| t.id == *id)) {
                        for s in t.slot_list() {
                            if let Some(d) = s.default
                                && gui::untrack(|| state.value(&s.name)).is_empty()
                            {
                                state.set_value(&s.name, d);
                            }
                        }
                    }
                }
            };
            fill(&state.active.get_untracked());
            gui::watch(move || state.active.get(), move |id, _| fill(id));
            let find = {
                let props = Rc::clone(&props);
                move |id: &str| props.templates.iter().find(|t| t.id == id).cloned()
            };
            let send = {
                let props = Rc::clone(&props);
                let find = find.clone();
                move || {
                    let Some(id) = state.active.get_untracked() else { return };
                    let Some(t) = find(&id) else { return };
                    let values = state.values.get_untracked();
                    if !blanks(&t, &values).is_empty() {
                        state.blocked.set(true);
                        return;
                    }
                    state.blocked.set(false);
                    let busy = gui::untrack(|| crate::read(&props.prompt.status)) != SendStatus::Idle
                        || gui::untrack(|| crate::read(&props.prompt.disabled));
                    if busy {
                        return;
                    }
                    if let Some(f) = &props.on_submit {
                        let _ = f.call(TemplateSubmit {
                            text: compose(&t, &values, false),
                            template: Some(id),
                            values,
                        });
                    }
                }
            };
            let send: Rc<dyn Fn()> = Rc::new(send);
            let picker = MentionMenuHandle::new();
            let free = {
                let props = Rc::clone(&props);
                move || free_text(c, state, Rc::clone(&props), picker)
            };
            let templated = {
                let props = Rc::clone(&props);
                let send = Rc::clone(&send);
                let find = find.clone();
                move |id: &String| match find(id) {
                    Some(t) => sentence_card(c, state, Rc::clone(&props), t, Rc::clone(&send)),
                    None => div().into_element(),
                }
            };
            let missing = {
                let props = Rc::clone(&props);
                let find = find.clone();
                move || -> Vec<Slot> {
                    let shown = state.blocked.get() || crate::read(&props.show_missing);
                    if !shown {
                        return Vec::new();
                    }
                    let Some(t) = state.active.get().and_then(|id| find(&id)) else {
                        return Vec::new();
                    };
                    state.values.with(|v| blanks(&t, v))
                }
            };
            let missing_shown = missing.clone();
            let hint_shown = state.active;
            div()
                .named("template-composer")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .width(pct(100.0))
                .min_width(0.0)
                .child(dynamic_view(
                    move || state.active.get(),
                    move |id: &Option<String>| match id {
                        Some(id) => templated(id),
                        None => free(),
                    },
                ))
                .child(
                    div()
                        .named("template-composer-missing")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .display(move || {
                            if missing_shown().is_empty() {
                                Display::None
                            } else {
                                Display::Flex
                            }
                        })
                        .align_items(Align::Center)
                        .gap(6.0)
                        .padding_x(4.0)
                        .text_size(12.0)
                        .icon_size(14.0)
                        .text_color(move || c.get().status.amber.fg)
                        .child(icon(Icon::CircleAlert).aria_hidden(true))
                        .child(text_bound(move || {
                            let names: Vec<String> = missing().into_iter().map(|s| s.label.to_lowercase()).collect();
                            match names.as_slice() {
                                [] => String::new(),
                                [one] => format!("Fill in {one} to send"),
                                [rest @ .., last] => format!("Fill in {} and {last} to send", rest.join(", ")),
                            }
                        })),
                )
                .child(show(move || hint_shown.get().is_some(), move || footnote(c)))
        })
        .into_element()
    }
}

/// The key hints under a template.
fn footnote(c: ChatcnHandle) -> gui::Div {
    let keys = |ks: &[&str], label: &str| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .child(shadcn::kbd_group().children(ks.iter().map(|k| shadcn::kbd().child(text((*k).to_owned())))))
            .child(text(label.to_owned()))
    };
    div()
        .named("template-composer-hints")
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .padding_x(4.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_subtle)
        .child(keys(&["tab"], "Next slot"))
        .child(keys(&["\u{21e7}", "tab"], "Previous"))
}

/// The free composer: `/` in it while empty opens the templates.
fn free_text(c: ChatcnHandle, state: State, props: Rc<TemplateComposerProps>, picker: MentionMenuHandle) -> Element {
    let field = TextField::new(state.draft.get_untracked());
    gui::watch(move || field.text(), move |t, _| state.draft.set(t.clone()));
    // Back from a template (Edit as text, Templates): the draft keeps focus.
    if !state.draft.with_untracked(String::is_empty) {
        gui::on_mounted(move || field.focus.focus());
    }
    let slash = props.slash_opens;
    let open = move || {
        slash
            && field.focus.is_focused()
            && field
                .edit
                .with(|e| trigger_at(e.text(), e.caret, '/').is_some_and(|t| t.start == 0))
    };
    let commands: Vec<SlashCommand> = props
        .templates
        .iter()
        .map(|t| {
            SlashCommand::new(t.id.clone(), t.description.clone().unwrap_or_else(|| t.name.clone()))
                .category(Some(props.labels.templates.clone()))
        })
        .collect();
    let names: Vec<(String, String)> = props.templates.iter().map(|t| (t.id.clone(), t.name.clone())).collect();
    let menu = slash_menu(
        SlashMenuProps::default()
            .commands(commands)
            .query(move || {
                field
                    .edit
                    .with(|e| trigger_at(e.text(), e.caret, '/').map(|t| t.query).unwrap_or_default())
            })
            .open(open)
            .show_usage(false)
            .anchored(true)
            .side(MenuSide::Auto)
            .handle(Some(picker))
            .on_select(move |cmd| {
                let _ = &names;
                field.set_text("");
                state.draft.set(String::new());
                state.active.set(Some(cmd.name));
            })
            .on_open_change(move |_| field.set_text("")),
    );
    let menu = Rc::new(menu);
    let label = props.labels.templates.clone();
    let editor = PromptEditor::default()
        .field(field)
        .keys(move |_: &PromptInputHandle, ev: &KeyEvent| picker.key(ev))
        .area(move |_, a| a.active_descendant(move || picker.active_node()))
        .over(move |_| {
            div()
                .position(Position::Relative)
                .width(pct(100.0))
                .height(pct(100.0))
                .child((*menu).clone())
        });
    let placeholder = props.labels.placeholder.clone();
    let submit_to = props.on_submit.clone();
    let p = props.prompt.clone().placeholder(placeholder).on_submit(move |s| {
        if let Some(f) = &submit_to {
            let _ = f.call(TemplateSubmit {
                text: s.text,
                template: None,
                values: Vec::new(),
            });
        }
    });
    let _ = c;
    prompt_input(p)
        .default_value(state.draft.get_untracked())
        .editor(editor)
        .tools(move || {
            prompt_input_button(Icon::Layers, label.clone())
                .named("template-composer-templates")
                .with_label()
                .on_click(move || {
                    field.set_text("/");
                    field.focus.focus();
                })
        })
        .into_element()
}

/// A template laid out as a sentence with inline slots, its header, its toolbar.
fn sentence_card(
    c: ChatcnHandle,
    state: State,
    props: Rc<TemplateComposerProps>,
    t: ComposerTemplate,
    send: Rc<dyn Fn()>,
) -> Element {
    let slots = t.slot_list();
    // One field and focus per slot, made for this template's session and gone with it.
    let fields: Vec<(String, TextField)> = slots
        .iter()
        .map(|s| {
            let f = TextField::new(state.values.with_untracked(|v| {
                v.iter()
                    .find(|(n, _)| *n == s.name)
                    .map(|(_, x)| x.clone())
                    .unwrap_or_default()
            }));
            let name = s.name.clone();
            gui::watch(move || f.text(), move |x, _| state.set_value(&name, x.clone()));
            (s.name.clone(), f)
        })
        .collect();
    let fields = Rc::new(fields);
    // Send, or move to the first blank when the send was blocked.
    let send: Rc<dyn Fn()> = {
        let fields = Rc::clone(&fields);
        let t = t.clone();
        Rc::new(move || {
            send();
            if state.blocked.get_untracked() {
                let first = state.values.with_untracked(|v| blanks(&t, v)).into_iter().next();
                if let Some(f) = first.and_then(|s| fields.iter().find(|(n, _)| *n == s.name).map(|(_, f)| *f)) {
                    f.focus.focus();
                }
            }
        })
    };
    let focus_of = {
        let fields = Rc::clone(&fields);
        move |i: usize| fields.get(i).map(|(_, f)| f.focus)
    };
    let disabled = props.prompt.disabled.clone();
    let mut seen: Vec<String> = Vec::new();
    let mut sentence = text("")
        .named("template-composer-sentence")
        .text_size(15.0)
        .line_height(LineHeight::Px(28.0))
        .text_color(move || c.get().fg_muted);
    for part in t.parts() {
        match part {
            TemplatePart::Text(s) => sentence = sentence.span(s),
            TemplatePart::Slot { name, .. } => {
                let Some(i) = slots.iter().position(|s| s.name == name) else {
                    continue;
                };
                let Some((slot, (_, field))) = slots.get(i).zip(fields.get(i)) else {
                    continue;
                };
                if seen.contains(&name) {
                    // A repeated slot mirrors the first and stays out of the tab order.
                    let n = name;
                    sentence = sentence.child(
                        text_bound(move || state.value(&n))
                            .aria_hidden(true)
                            .text_color(move || c.get().fg)
                            .font_weight(500),
                    );
                    continue;
                }
                seen.push(name);
                let (prev, next) = (i.checked_sub(1).and_then(&focus_of), focus_of(i.saturating_add(1)));
                let first_blank = Rc::clone(&send);
                sentence = sentence.child(slot_field(
                    c,
                    state,
                    slot.clone(),
                    *field,
                    prev,
                    next,
                    first_blank,
                    disabled.clone(),
                ));
            }
        }
    }
    let total = slots.len();
    let filled_names: Vec<String> = slots.iter().map(|s| s.name.clone()).collect();
    let count = move || {
        let n = state.values.with(|v| {
            filled_names
                .iter()
                .filter(|name| v.iter().any(|(k, x)| k == *name && !x.trim().is_empty()))
                .count()
        });
        format!("{n} of {total} filled")
    };
    let labels = props.labels.clone();
    let (edit_t, edit_values) = (t.clone(), state.values);
    let status = props.prompt.status.clone();
    let stop = props.prompt.on_stop.clone();
    let off = props.prompt.disabled.clone();
    let send_now = Rc::clone(&send);
    let header = div()
        .named("template-composer-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .icon_size(14.0)
        .child(
            icon(Icon::Layers)
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(text(t.name.clone()).text_size(13.0).font_weight(500))
        .child(
            text_bound(count)
                .named("template-composer-count")
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(div().flex_grow(1.0))
        .child(
            prompt_input_button(Icon::Pencil, labels.edit_as_text.clone())
                .named("template-composer-edit")
                .disabled({
                    let d = off.clone();
                    move || crate::read(&d)
                })
                .on_click(move || {
                    let draft = edit_values.with_untracked(|v| compose(&edit_t, v, true));
                    state.draft.set(draft);
                    state.active.set(None);
                }),
        )
        .child(
            prompt_input_button(Icon::X, labels.close.clone())
                .named("template-composer-close")
                .on_click(move || state.active.set(None)),
        );
    let (st, empty_off) = (status.clone(), off.clone());
    let toolbar = div()
        .named("template-composer-toolbar")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .child(
            prompt_input_button(Icon::Layers, labels.templates)
                .with_label()
                .named("template-composer-templates")
                .on_click(move || {
                    state.draft.set("/".to_owned());
                    state.active.set(None);
                }),
        )
        .child(div().flex_grow(1.0))
        .child(send_button(
            SendButtonProps::default()
                .shortcut("Enter")
                .status(move || crate::read(&st))
                .empty(move || crate::read(&empty_off))
                .on_send(move || send_now())
                .on_stop(move || {
                    if let Some(f) = &stop {
                        let _ = f.call(());
                    }
                }),
        ));
    let escape_status = status;
    let escape_stop = props.prompt.on_stop.clone();
    let faded = off;
    div()
        .named("template-composer-card")
        .role(Role::Group)
        .aria_label(t.name)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding(12.0)
        .padding_x(16.0)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Sm))
        .opacity(move || if crate::read(&faded) { 0.6 } else { 1.0 })
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Escape) && crate::read(&escape_status) != SendStatus::Idle {
                if let Some(f) = &escape_stop {
                    let _ = f.call(());
                }
                return true;
            }
            false
        })
        .child(header)
        .child(sentence)
        .child(toolbar)
        .into_element()
}

/// One slot: a field inline in the sentence, a chip while empty, a dotted rule once filled.
#[expect(
    clippy::too_many_arguments,
    reason = "a slot's neighbours and the send it can trigger"
)]
fn slot_field(
    c: ChatcnHandle,
    state: State,
    slot: Slot,
    field: TextField,
    prev: Option<FocusHandle>,
    next: Option<FocusHandle>,
    send: Rc<dyn Fn()>,
    disabled: Value<bool>,
) -> Element {
    let filled = move || field.with_value(|v| !v.trim().is_empty());
    let invalid = move || state.blocked.get() && !slot.optional && !filled();
    let label_len = slot.label.chars().count();
    let width = move || {
        let n = field.with_value(|v| v.chars().count());
        let shown = if n == 0 { label_len } else { n };
        f32::from(u16::try_from(shown).unwrap_or(u16::MAX))
            .mul_add(7.6, 14.0)
            .min(560.0)
    };
    let label = slot.label.clone();
    let required = !slot.optional;
    let off = disabled;
    text_input(&field)
        .named("template-slot")
        .aria_label(label.clone())
        .aria_required(required)
        .aria_invalid(invalid)
        .placeholder(label)
        .placeholder_color(move || {
            Some(if invalid() {
                c.get().status.amber.fg
            } else {
                c.get().fg_subtle
            })
        })
        .disabled(move || crate::read(&off))
        .width(width)
        .max_width(pct(100.0))
        .height(26.0)
        .margin_x(2.0)
        .padding_x(6.0)
        .radius(move || c.get().radius.sm)
        .text_size(15.0)
        .font_weight(500)
        .text_color(move || c.get().fg)
        .background(move || {
            let t = c.get();
            if invalid() {
                Some(t.status.amber.bg)
            } else if filled() {
                None
            } else {
                Some(t.fill)
            }
        })
        .border_bottom(move || if filled() { 1.0 } else { 0.0 })
        .border_color(move || {
            if invalid() {
                c.get().status.amber.fg
            } else {
                c.get().border_strong
            }
        })
        .ring(move || invalid().then(|| Ring::new(1.0, c.get().status.amber.fg).offset(-1.0)))
        .transition(Properties::COLORS)
        .duration_ms(motion::DISCLOSE * 1000.0)
        .ease(motion::EASE_OUT)
        .on_key_down(move |ev| {
            let m = ev.modifiers;
            let (caret, len, has_sel) = field
                .edit
                .with_untracked(|e| (e.caret, e.text().len(), e.has_selection()));
            if ev.is(NamedKey::Enter) && !m.shift {
                send();
                return true;
            }
            let plain = !m.shift && !m.alt && !m.primary() && !has_sel;
            if ev.is(NamedKey::ArrowRight) && plain && caret == len {
                return next.is_some_and(|h| {
                    h.focus();
                    true
                });
            }
            if ev.is(NamedKey::ArrowLeft) && plain && caret == 0 {
                return prev.is_some_and(|h| {
                    h.focus();
                    true
                });
            }
            if ev.is(NamedKey::Backspace) && len == 0 {
                return prev.is_some_and(|h| {
                    h.focus();
                    true
                });
            }
            false
        })
        .into_element()
}

/// The names of the required slots still empty, in the sentence's order.
#[must_use]
pub fn template_blanks(t: &ComposerTemplate, values: &[(String, String)]) -> Vec<String> {
    blanks(t, values).into_iter().map(|s| s.name).collect()
}

/// The finished prompt for `values`, blanks kept as `[Label]` (what Edit as text gives).
#[must_use]
pub fn template_draft(t: &ComposerTemplate, values: &[(String, String)]) -> String {
    compose(t, values, true)
}
