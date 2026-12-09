//! Prompt template: fill a template's variables. `{{name}}` and `{{name:default}}` become text, multiline and select
//! fields in order of first appearance, beside (or under) a live preview, with required validation, copy and Run.
//!
//! The template is parsed by the composer's [`ComposerTemplate`] parser, and a field's label comes from its name
//! (`customer_name` is Customer name) unless `variables` gives one. A variable is required unless the template gives
//! it a default or its spec says `required(Some(false))`. [`fill_template`] leaves a missing variable as `{{name}}`, so
//! it is visible, never silently empty.
//!
//! Run (the button, Cmd/Ctrl+Enter anywhere inside, Enter in a single-line field; never while an input method
//! composes) checks the required variables first: an empty one is marked in the form and the preview and the first
//! takes focus; otherwise `on_run` gets the filled prompt and the values. In the preview a value has a blue tint, a
//! default is underlined, an empty optional or not yet checked variable is an amber `{{name}}` and an empty required
//! one after Run a red one; pressing a marked placeholder moves to its field. The split layout puts the preview
//! beside the form once the element is wider than 672 px; `stacked` always puts it under. The status line (2 of 5
//! filled, or what to fill in) is a polite live region.

use std::rc::Rc;

use gui::component::once::{self, UseModel};
use gui::component::{Row, dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Div, Element, FocusHandle, Icon, KeyEvent, Model, NamedKey, Role, Signal, Span, TextField, div, icon, span,
    text_bound, text_spans,
};
use shadcn::{
    ButtonSize, ButtonVariant, FormControl, button, input, kbd, native_select, native_select_option, textarea,
};

use crate::composer::glyphs;
use crate::composer::{ComposerTemplate, TemplatePart};
use crate::conversation::parts::announcer;
use crate::hooks::copy::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// How a variable is filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PromptVariableKind {
    /// One line.
    #[default]
    Text,
    /// Several lines.
    Multiline,
    /// One of `options`.
    Select,
}

/// What a template says about one of its variables.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PromptVariable {
    /// Its label; the name, spaced and capitalized, by default.
    pub label: Option<String>,
    /// What it is for, under the label.
    pub description: Option<String>,
    /// Shown while empty.
    pub placeholder: Option<String>,
    /// Its field.
    pub kind: PromptVariableKind,
    /// The choices of a select.
    pub options: Vec<String>,
    /// Whether Run needs it; by default, when the template gives no default.
    pub required: Option<bool>,
}

impl PromptVariable {
    setters!(
        label: Option<String>,
        description: Option<String>,
        placeholder: Option<String>,
        kind: PromptVariableKind,
        options: Vec<String>,
        required: Option<bool>,
    );
}

/// A variable of a template.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TemplateVariable {
    /// Its name.
    pub name: String,
    /// The template's default for it (its first).
    pub default: Option<String>,
    /// How many times the template uses it.
    pub count: usize,
}

/// The variables of `template` in order of first appearance.
#[must_use]
pub fn template_variables(template: &str) -> Vec<TemplateVariable> {
    let mut out: Vec<TemplateVariable> = Vec::new();
    for part in ComposerTemplate::new("", "", template).parts() {
        if let TemplatePart::Slot { name, default } = part {
            match out.iter_mut().find(|v| v.name == name) {
                Some(v) => {
                    v.count = v.count.saturating_add(1);
                    if v.default.is_none() {
                        v.default = default;
                    }
                }
                None => out.push(TemplateVariable {
                    name,
                    default,
                    count: 1,
                }),
            }
        }
    }
    out
}

fn value_of(values: &[(String, String)], name: &str) -> String {
    values
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

/// `template` filled from `values`: an empty variable takes its default, and one with none stays `{{name}}`.
#[must_use]
pub fn fill_template(template: &str, values: &[(String, String)]) -> String {
    let vars = template_variables(template);
    ComposerTemplate::new("", "", template)
        .parts()
        .into_iter()
        .map(|p| match p {
            TemplatePart::Text(t) => t,
            TemplatePart::Slot { name, default } => {
                let v = value_of(values, &name);
                if !v.trim().is_empty() {
                    v
                } else {
                    default
                        .or_else(|| vars.iter().find(|x| x.name == name).and_then(|x| x.default.clone()))
                        .unwrap_or_else(|| format!("{{{{{name}}}}}"))
                }
            }
        })
        .collect()
}

/// Where the preview goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PromptTemplateLayout {
    /// Beside the form once wider than 672 px, under it below that.
    #[default]
    Split,
    /// Always under the form.
    Stacked,
}

/// What Run calls: the filled prompt and the values.
type Runner = Rc<dyn Fn(String, Vec<(String, String)>)>;

/// A prompt template being built.
#[must_use = "the template does nothing until placed"]
pub struct PromptTemplate {
    template: Value<String>,
    variables: Value<Vec<(String, PromptVariable)>>,
    values: Bind<Vec<(String, String)>>,
    on_run: Option<Runner>,
    running: Value<bool>,
    title: Value<String>,
    description: Value<Option<String>>,
    layout: Value<PromptTemplateLayout>,
    run_label: Value<String>,
    show_errors: Value<bool>,
    disabled: Value<bool>,
}

/// The template `template`.
pub fn prompt_template<M>(template: impl IntoValue<String, M>) -> PromptTemplate {
    PromptTemplate {
        template: template.into_value(),
        variables: Value::Fixed(Vec::new()),
        values: Bind::default_value(Vec::new()),
        on_run: None,
        running: Value::Fixed(false),
        title: Value::Fixed("Prompt template".to_owned()),
        description: Value::Fixed(None),
        layout: Value::Fixed(PromptTemplateLayout::Split),
        run_label: Value::Fixed("Run".to_owned()),
        show_errors: Value::Fixed(false),
        disabled: Value::Fixed(false),
    }
}

macro_rules! value_setter {
    ($($(#[$doc:meta])* $field:ident: $ty:ty),+ $(,)?) => {
        $(
            $(#[$doc])*
            pub fn $field<M>(mut self, v: impl IntoValue<$ty, M>) -> Self {
                self.$field = v.into_value();
                self
            }
        )+
    };
}

impl PromptTemplate {
    value_setter!(
        /// Per variable details, by name.
        variables: Vec<(String, PromptVariable)>,
        /// Spinner on Run, the form locked.
        running: bool,
        /// The header ("Prompt template").
        title: String,
        /// Under the title.
        description: Option<String>,
        /// Split (default) or stacked.
        layout: PromptTemplateLayout,
        /// The Run button's label.
        run_label: String,
        /// Mark empty required variables now.
        show_errors: bool,
        /// Nothing works.
        disabled: bool,
    );

    /// The values are the caller's, by name.
    pub fn values(mut self, m: impl Into<Model<Vec<(String, String)>>>) -> Self {
        self.values = self.values.with_model(m);
        self
    }

    /// The values at the start.
    pub fn default_values(mut self, v: Vec<(String, String)>) -> Self {
        self.values = self.values.with_default(v);
        self
    }

    /// Hears every change of the values.
    pub fn on_values_change(mut self, f: impl Fn(Vec<(String, String)>) + 'static) -> Self {
        self.values = self.values.on_change(f);
        self
    }

    /// Called with the filled prompt and the values, only when every required variable is filled.
    pub fn on_run(mut self, f: impl Fn(String, Vec<(String, String)>) + 'static) -> Self {
        self.on_run = Some(Rc::new(f));
        self
    }
}

/// A field of the form.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Field {
    name: String,
    label: String,
    default: Option<String>,
    required: bool,
    spec: PromptVariable,
}

/// A field's handles, for focus and composition.
#[derive(Clone, Copy)]
struct Handle {
    focus: FocusHandle,
    text: Option<TextField>,
}

#[derive(Clone)]
struct Cx {
    c: ChatcnHandle,
    me: Rc<PromptTemplate>,
    values: UseModel<Vec<(String, String)>>,
    tried: Signal<bool>,
    width: Signal<f32>,
    handles: Signal<Vec<(String, Handle)>>,
}

impl Cx {
    fn template(&self) -> String {
        crate::read(&self.me.template)
    }

    fn fields(&self) -> Vec<Field> {
        let specs = crate::read(&self.me.variables);
        let t = ComposerTemplate::new("", "", self.template());
        let defaults = template_variables(&t.template);
        t.slot_list()
            .into_iter()
            .map(|s| {
                let spec = specs
                    .iter()
                    .find(|(n, _)| *n == s.name)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default();
                let default = defaults
                    .iter()
                    .find(|d| d.name == s.name)
                    .and_then(|d| d.default.clone());
                Field {
                    label: spec.label.clone().unwrap_or(s.label),
                    required: spec.required.unwrap_or(default.is_none()),
                    default,
                    name: s.name,
                    spec,
                }
            })
            .collect()
    }

    fn value(&self, name: &str) -> String {
        self.values.get().map(|v| value_of(&v, name)).unwrap_or_default()
    }

    fn set(&self, name: &str, value: String) {
        let mut v = self.values.get_untracked().unwrap_or_default();
        match v.iter_mut().find(|(n, _)| n == name) {
            Some(slot) if slot.1 == value => return,
            Some(slot) => slot.1 = value,
            None => v.push((name.to_owned(), value)),
        }
        self.values.set(v);
    }

    /// The required variables still empty.
    fn missing(&self) -> Vec<Field> {
        let values = self.values.get().unwrap_or_default();
        self.fields()
            .into_iter()
            .filter(|f| f.required && value_of(&values, &f.name).trim().is_empty())
            .collect()
    }

    fn marked(&self) -> bool {
        self.tried.get() || crate::read(&self.me.show_errors)
    }

    fn locked(&self) -> bool {
        crate::read(&self.me.disabled) || crate::read(&self.me.running)
    }

    fn split(&self) -> bool {
        crate::read(&self.me.layout) == PromptTemplateLayout::Split && self.width.get() > 672.0
    }

    fn focus(&self, name: &str) {
        if let Some((_, h)) = self
            .handles
            .with_untracked(|v| v.iter().find(|(n, _)| n == name).cloned())
        {
            h.focus.focus();
        }
    }

    fn composing(&self) -> bool {
        self.handles.with_untracked(|v| {
            v.iter()
                .filter_map(|(_, h)| h.text)
                .any(|t| t.is_alive() && t.edit.with_untracked(|e| e.preedit().is_some()))
        })
    }

    /// Run: the required variables first, the first empty one focused; then `on_run`.
    fn run(&self) {
        if gui::untrack(|| self.locked()) || self.composing() {
            return;
        }
        let missing = gui::untrack(|| self.missing());
        if let Some(first) = missing.first() {
            self.tried.set(true);
            self.focus(&first.name);
            return;
        }
        if let Some(f) = &self.me.on_run {
            let values = self.values.get_untracked().unwrap_or_default();
            f(fill_template(&gui::untrack(|| self.template()), &values), values);
        }
    }
}

impl IntoElement for PromptTemplate {
    fn into_element(self) -> Element {
        let me = Rc::new(self);
        once::component(move || {
            let cx = Cx {
                c: use_chatcn(),
                values: once::use_model(me.values.clone()),
                me: me.clone(),
                tried: Signal::new(false),
                width: Signal::new(0.0),
                handles: Signal::new(Vec::new()),
            };
            let c = cx.c;
            let w = cx.width;
            let keys = cx.clone();
            let (s1, s2, s3) = (cx.clone(), cx.clone(), cx.clone());
            // The body keeps CSS flex: it turns from a column into a row as the element widens, and a typed
            // container's kind is fixed.
            let body = div()
                .named("prompt-template-body")
                .display(Display::Flex)
                .flex_direction(move || {
                    if s1.split() {
                        FlexDirection::Row
                    } else {
                        FlexDirection::Column
                    }
                })
                .min_width(0.0)
                .child(form(cx.clone()).flex_basis(0.0).flex_grow(1.0).min_width(0.0))
                .child(
                    preview(cx.clone())
                        .flex_basis(0.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .border_left(move || if s2.split() { 1.0 } else { 0.0 })
                        .border_top(move || if s3.split() { 0.0 } else { 1.0 })
                        .border_color(move || c.get().border),
                );
            let head = header(cx.clone());
            gui::column(|lay| {
                lay.hug(head);
                lay.hug(body);
                lay.hug(footer(cx));
            })
            .named("prompt-template")
            .role(Role::Group)
            .aria_label(move || Some(crate::read(&me.title)))
            .width(pct(100.0))
            .min_width(0.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .overflow(Overflow::Hidden)
            .on_measured(move |gui::Placed { bounds: b, .. }| {
                if (w.get_untracked() - b.width).abs() > 0.5 {
                    w.set(b.width);
                }
            })
            .on_key_down(move |ev: &KeyEvent| {
                if ev.is(NamedKey::Enter) && ev.modifiers.primary() {
                    keys.run();
                    return true;
                }
                false
            })
        })
        .into_element()
    }
}

/// The title and description.
fn header(cx: Cx) -> Div {
    let c = cx.c;
    let (t, d1, d2) = (cx.me.clone(), cx.me.clone(), cx.me);
    div()
        .named("prompt-template-header")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .padding_x(16.0)
        .padding_y(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            text_bound(move || crate::read(&t.title))
                .text_size(13.0)
                .font_weight(600),
        )
        .child(show(
            move || crate::read(&d1.description).is_some(),
            move || {
                let d = d2.clone();
                text_bound(move || crate::read(&d.description).unwrap_or_default())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
}

/// The fields, in order of first appearance.
fn form(cx: Cx) -> Div {
    let c = cx.c;
    let (list, row_cx, none) = (cx.clone(), cx.clone(), cx);
    // A field's control is its name, kind and choices: a change of any is a new control.
    let key = |f: &Field| format!("{}\u{1f}{:?}\u{1f}{:?}", f.name, f.spec.kind, f.spec.options);
    div()
        .named("prompt-template-form")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .padding(16.0)
        .child(show(
            move || none.fields().is_empty(),
            move || {
                gui::text("This template has no variables.")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(each(move || list.fields(), key, move |row| field(row_cx.clone(), row)))
}

/// One field: its label, its `{{name}}`, Has default or Optional, the description, the control and the error.
fn field(cx: Cx, row: Row<Field, String>) -> Div {
    let c = cx.c;
    let f = row.item_untracked();
    let name = f.name.clone();
    let text = (f.spec.kind != PromptVariableKind::Select).then(|| TextField::new(gui::untrack(|| cx.value(&name))));
    let focus = text.map_or_else(FocusHandle::new, |t| t.focus);
    {
        let (reg, drop, name, gone) = (cx.handles, cx.handles, name.clone(), name.clone());
        gui::component::on_mounted(move || {
            reg.update(|v| v.push((name.clone(), Handle { focus, text })));
        });
        gui::on_cleanup(move || {
            if drop.is_alive() {
                drop.update(|v| v.retain(|(n, _)| *n != gone));
            }
        });
    }
    // The field and the value, kept equal both ways.
    if let Some(t) = text {
        let (to, n1) = (cx.clone(), name.clone());
        let _ = gui::watch(move || t.text(), move |v: &String, _| to.set(&n1, v.clone()));
        let (from, n2) = (cx.clone(), name.clone());
        let _ = gui::watch(
            move || from.value(&n2),
            move |v: &String, _| {
                if t.is_alive() && t.edit.with_untracked(|e| e.text() != v) {
                    t.set_text(v.clone());
                }
            },
        );
    }
    let (e1, lk) = (cx.clone(), cx.clone());
    let (n1, n2, n3, n4) = (name.clone(), name.clone(), name.clone(), name.clone());
    let wrong = Rc::new(move || row.with_item(|f| f.required) && e1.marked() && e1.value(&n1).trim().is_empty());
    let (w1, w2, w3) = (wrong.clone(), wrong.clone(), wrong);
    let described = move || {
        let mut out: Vec<String> = Vec::new();
        if let Some(d) = row.with_item(|f| f.spec.description.clone()) {
            out.push(d);
        }
        if w1() {
            out.push(format!("Fill in {n2} to run."));
        }
        out.join(" ")
    };
    let placeholder = move || {
        row.with_item(|f| {
            f.spec
                .placeholder
                .clone()
                .or_else(|| f.default.clone())
                .unwrap_or_default()
        })
    };
    let label = move || row.with_item(|f| f.label.clone());
    let locked = move || lk.locked();
    let control: Element = match (f.spec.kind, text) {
        (PromptVariableKind::Select, _) | (_, None) => {
            let options = f.spec.options.clone();
            // Empty, the select shows what the template will use: the default, or a prompt to choose.
            let empty = f
                .default
                .clone()
                .or_else(|| f.spec.placeholder.clone())
                .unwrap_or_else(|| "Choose one\u{2026}".to_owned());
            let entries: Vec<_> = std::iter::once(native_select_option("", &empty))
                .chain(options.iter().map(|o| native_select_option(o, o)))
                .collect();
            let (get, set, n) = (cx.clone(), cx, name.clone());
            let w = w2;
            native_select(entries)
                .value(move || get.value(&n))
                .on_change(move |v: String| set.set(&n3, v))
                .disabled(locked)
                .invalid(move || w())
                .focus(focus)
                .class(move |d0, chevron| {
                    (
                        d0.named("prompt-template-select")
                            .aria_label(move || Some(label()))
                            .aria_description(described.clone())
                            .aria_required(move || row.with_item(|f| f.required))
                            .width(pct(100.0)),
                        chevron,
                    )
                })
                .into_element()
        }
        (PromptVariableKind::Multiline, Some(t)) => {
            let w = w2;
            textarea()
                .field(t)
                .named("prompt-template-textarea")
                .placeholder(placeholder)
                .disabled(locked)
                .invalid(move || w())
                .map(move |i| {
                    i.aria_label(move || Some(label()))
                        .aria_description(described.clone())
                        .aria_required(move || row.with_item(|f| f.required))
                        .min_height(80.0)
                })
                .into_element()
        }
        (PromptVariableKind::Text, Some(t)) => {
            let (w, run) = (w2, cx);
            input()
                .field(t)
                .named("prompt-template-input")
                .placeholder(placeholder)
                .disabled(locked)
                .invalid(move || w())
                .map(move |i| {
                    let run = run.clone();
                    i.aria_label(move || Some(label()))
                        .aria_description(described.clone())
                        .aria_required(move || row.with_item(|f| f.required))
                        .on_key_down(move |ev: &KeyEvent| {
                            if ev.is(NamedKey::Enter) && !ev.modifiers.primary() && !ev.modifiers.shift {
                                run.run();
                                return true;
                            }
                            false
                        })
                })
                .into_element()
        }
    };
    div()
        .named("prompt-template-field")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .min_width(0.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .min_width(0.0)
                .child(text_bound(label).text_size(13.0).font_weight(600))
                .child(
                    gui::text(name)
                        .aria_hidden(true)
                        .text_size(12.0)
                        .font_family(move || c.mono())
                        .truncate(true)
                        .min_width(0.0)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(div().flex_grow(1.0))
                .child(
                    text_bound(move || {
                        row.with_item(|f| {
                            if f.default.is_some() {
                                "Has default"
                            } else if !f.required {
                                "Optional"
                            } else {
                                ""
                            }
                        })
                        .to_owned()
                    })
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(show(
            move || row.with_item(|f| f.spec.description.is_some()),
            move || {
                text_bound(move || row.with_item(|f| f.spec.description.clone().unwrap_or_default()))
                    .aria_hidden(true)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(control)
        .child(show(
            move || w3(),
            move || {
                gui::text(format!("Fill in {n4} to run."))
                    .named("prompt-template-error")
                    .aria_hidden(true)
                    .text_size(12.0)
                    .text_color(move || c.get().status.red.fg)
            },
        ))
}

/// The preview's spans: values tinted, defaults underlined, missing variables as amber or red `{{name}}` that
/// move to their field.
fn preview_spans(cx: &Cx, t: &ChatcnTokens) -> Vec<Span> {
    let fields = cx.fields();
    let values = cx.values.get().unwrap_or_default();
    let marked = cx.marked();
    let mono = cx.c.mono();
    ComposerTemplate::new("", "", cx.template())
        .parts()
        .into_iter()
        .map(|p| match p {
            TemplatePart::Text(s) => span(s).text_color(t.fg_muted),
            TemplatePart::Slot { name, default } => {
                let v = value_of(&values, &name);
                let f = fields.iter().find(|f| f.name == name);
                let default = default.or_else(|| f.and_then(|f| f.default.clone()));
                if !v.trim().is_empty() {
                    span(v)
                        .text_color(t.fg)
                        .background(t.status.blue.bg)
                        .radius(t.radius.xs)
                } else if let Some(d) = default {
                    span(d).text_color(t.fg).underline(true).underline_offset(3.0)
                } else {
                    let red = marked && f.is_some_and(|f| f.required);
                    let tone = if red { t.status.red } else { t.status.amber };
                    let jump = cx.clone();
                    span(format!("{{{{{name}}}}}"))
                        .font_family(mono)
                        .text_color(tone.fg)
                        .background(tone.bg)
                        .radius(t.radius.xs)
                        .on_click(move |_| jump.focus(&name))
                }
            }
        })
        .collect()
}

/// The live preview and its length.
fn preview(cx: Cx) -> Div {
    let c = cx.c;
    let (p, n) = (cx.clone(), cx);
    div()
        .named("prompt-template-preview")
        .role(Role::Region)
        .aria_label("Preview")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(16.0)
        .background(move || c.get().bg_subtle)
        .child(
            div()
                .display(Display::Flex)
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle)
                .child(gui::text("Preview").font_weight(500))
                .child(div().flex_grow(1.0))
                .child(
                    text_bound(move || {
                        let values = n.values.get().unwrap_or_default();
                        let k = fill_template(&n.template(), &values).chars().count();
                        if k == 1 {
                            "1 character".to_owned()
                        } else {
                            format!("{k} characters")
                        }
                    })
                    .named("prompt-template-length")
                    .tabular_nums(true),
                ),
        )
        .child(
            text_spans(move || preview_spans(&p, &p.c.get()))
                .named("prompt-template-preview-text")
                .text_size(13.0)
                .line_height(LineHeight::Px(24.0)),
        )
}

/// The status line, Copy and Run.
fn footer(cx: Cx) -> Div {
    let c = cx.c;
    let (s1, s2, s3, cp, r1, r2) = (cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone(), cx.clone());
    let r3 = cx;
    let status = move || {
        let fields = s1.fields();
        if fields.is_empty() {
            return "No variables".to_owned();
        }
        let missing = s1.missing();
        if s1.marked() && !missing.is_empty() {
            return match missing.as_slice() {
                [one] => format!("Fill in {} to run.", one.name),
                many => format!("Fill in {} required variables to run.", many.len()),
            };
        }
        let values = s1.values.get().unwrap_or_default();
        let filled = fields
            .iter()
            .filter(|f| !value_of(&values, &f.name).trim().is_empty())
            .count();
        format!("{filled} of {} filled", fields.len())
    };
    let status2 = status.clone();
    let red = move || s2.marked() && !s2.missing().is_empty();
    let copier = use_copy();
    let primary = if cfg!(target_os = "macos") {
        "\u{2318}\u{21b5}"
    } else {
        "Ctrl \u{21b5}"
    };
    div()
        .named("prompt-template-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_left(16.0)
        .padding_right(8.0)
        .padding_y(8.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            announcer("prompt-template-status", status)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(text_bound(status2).text_size(12.0).truncate(true).text_color(move || {
                    if red() {
                        c.get().status.red.fg
                    } else {
                        c.get().fg_subtle
                    }
                })),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named("prompt-template-copy")
                .child(dynamic_view(
                    move || copier.copied(),
                    |copied| {
                        icon(if *copied { Icon::Check } else { Icon::Copy })
                            .size(14.0)
                            .animation(motion::swap_in(0.9))
                    },
                ))
                .child(text_bound(move || {
                    if copier.copied() { "Copied" } else { "Copy" }.to_owned()
                }))
                .on_click(move |_| {
                    let values = cp.values.get_untracked().unwrap_or_default();
                    copier.copy(fill_template(&gui::untrack(|| cp.template()), &values));
                }),
        )
        .child(
            button(ButtonVariant::Default, ButtonSize::Sm)
                .named("prompt-template-run")
                .disabled(move || crate::read(&r1.me.disabled) || crate::read(&r2.me.running))
                .aria_busy({
                    let r = r3.clone();
                    move || crate::read(&r.me.running)
                })
                .child(
                    show(
                        {
                            let r = r3.clone();
                            move || crate::read(&r.me.running)
                        },
                        shadcn::spinner,
                    )
                    .or_else(|| icon(glyphs::play()).size(14.0)),
                )
                .child(text_bound(move || crate::read(&r3.me.run_label)))
                .child(kbd().aria_hidden(true).child(primary))
                .on_click(move |_| s3.run()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_come_in_order_with_their_first_default_and_count() {
        assert_eq!(
            template_variables("Hi {{name}}, tone {{tone:friendly}}, {{name}}"),
            [
                TemplateVariable {
                    name: "name".to_owned(),
                    default: None,
                    count: 2
                },
                TemplateVariable {
                    name: "tone".to_owned(),
                    default: Some("friendly".to_owned()),
                    count: 1
                },
            ]
        );
    }

    #[test]
    fn a_missing_variable_stays_visible() {
        assert_eq!(
            fill_template("Hi {{name}}, tone {{tone:friendly}}", &[]),
            "Hi {{name}}, tone friendly"
        );
        let values = vec![
            ("name".to_owned(), "Ana".to_owned()),
            ("tone".to_owned(), " ".to_owned()),
        ];
        assert_eq!(
            fill_template("Hi {{name}}, tone {{tone:friendly}}", &values),
            "Hi Ana, tone friendly"
        );
    }
}
