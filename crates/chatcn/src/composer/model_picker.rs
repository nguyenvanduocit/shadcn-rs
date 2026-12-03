//! Model picker: the model menu of the composer's toolbar. A quiet trigger names the model; it opens a panel with a
//! search field over the models grouped by provider, each with its capability glyphs, a New tag, and, when it cannot
//! be picked, a lock and the reason. A legend under the list says what the glyphs mean.
//!
//! Typing filters by name, provider, description or capability (`vision`, `tools`, `reasoning`). Up and Down move
//! between the models that can be picked, looping and skipping the locked ones; Enter picks and closes; Escape
//! closes and gives focus back to the trigger. The search field is a combobox whose active descendant is the
//! highlighted option; options sit in groups named by their provider. The highlight follows the pointer and the
//! keys instantly.
//!
//! The list is fixed for the picker's life; the value, `loading` and `disabled` follow their sources.

use std::rc::Rc;

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Computed, Div, Element, Icon, Model, NamedKey, Role, Side, SideAlign, Signal, TextField, div, icon, text,
    text_bound, text_input,
};

use super::glyphs;
use super::picker_parts::quiet_trigger;
use crate::primitives::popover::popover;
use crate::theme::{ChatcnHandle, Radii, use_chatcn};

/// What a model can do, shown as a glyph on its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModelCapability {
    /// Reads images.
    Vision,
    /// Calls tools.
    Tools,
    /// Thinks before answering.
    Reasoning,
}

impl ModelCapability {
    /// Every capability, in the legend's order.
    pub const ALL: [Self; 3] = [Self::Vision, Self::Tools, Self::Reasoning];

    /// The word the search matches (`vision`, `tools`, `reasoning`).
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Vision => "vision",
            Self::Tools => "tools",
            Self::Reasoning => "reasoning",
        }
    }

    /// Its name in the legend and to a reader.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Vision => "Vision",
            Self::Tools => "Tool use",
            Self::Reasoning => "Reasoning",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::Vision => Icon::Eye,
            Self::Tools => glyphs::wrench(),
            Self::Reasoning => Icon::Brain,
        }
    }
}

/// A model to pick.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ModelOption {
    /// Its id, the value picked.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its provider's id.
    pub provider: String,
    /// A short line under the name.
    pub description: Option<String>,
    /// What it can do.
    pub capabilities: Vec<ModelCapability>,
    /// Shows a New tag.
    pub is_new: bool,
    /// Listed with a lock, never picked.
    pub disabled: bool,
    /// Why it is locked, shown in place of the description.
    pub disabled_reason: Option<String>,
}

impl ModelOption {
    setters!(
        description: Option<String>,
        capabilities: Vec<ModelCapability>,
        is_new: bool,
        disabled: bool,
        disabled_reason: Option<String>,
    );

    /// Model `id`, named `name`, from provider `provider`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, provider: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            provider: provider.into(),
            description: None,
            capabilities: Vec::new(),
            is_new: false,
            disabled: false,
            disabled_reason: None,
        }
    }
}

/// A provider: a group's name and place.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ModelProvider {
    /// Its id, as the models name it.
    pub id: String,
    /// Its name above its group.
    pub name: String,
}

impl ModelProvider {
    /// Provider `id` named `name`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// The trigger's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ModelPickerSize {
    /// 28 px.
    Sm,
    /// 32 px.
    #[default]
    Md,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ModelPickerLabels {
    /// Before the model in the trigger's name: "Model: Claude Sonnet 5.5".
    pub model: String,
    /// The trigger while the models load.
    pub loading: String,
    /// The search field's placeholder and name.
    pub search: String,
    /// When the search leaves nothing.
    pub empty: String,
    /// The tag of a new model.
    pub new_tag: String,
    /// The list's name.
    pub list: String,
    /// Said of a locked model before its reason.
    pub unavailable: String,
}

impl Default for ModelPickerLabels {
    fn default() -> Self {
        Self {
            model: "Model".to_owned(),
            loading: "Loading models".to_owned(),
            search: "Search models".to_owned(),
            empty: "No models found".to_owned(),
            new_tag: "New".to_owned(),
            list: "Models".to_owned(),
            unavailable: "Unavailable".to_owned(),
        }
    }
}

impl ModelPickerLabels {
    setters!(
        model: String,
        loading: String,
        search: String,
        empty: String,
        new_tag: String,
        list: String,
        unavailable: String,
    );
}

/// A provider's 16 px mark, the caller's (chatcn bundles no logos).
pub type ProviderMark = Rc<dyn Fn(&str) -> Element>;

/// What the model picker lists and how it looks.
#[derive(Clone)]
#[non_exhaustive]
pub struct ModelPickerProps {
    /// The models, fixed for the picker's life.
    pub models: Vec<ModelOption>,
    /// The groups' names and order; a provider not listed comes after, named by its id.
    pub providers: Vec<ModelProvider>,
    /// The models are loading: a spinner and "Loading models" (a value or a closure).
    pub loading: Value<bool>,
    /// Off (a value or a closure).
    pub disabled: Value<bool>,
    /// 28 or 32 px.
    pub size: ModelPickerSize,
    /// Where the panel opens; it flips when there is no room.
    pub side: Side,
    /// How the panel lines up with the trigger.
    pub align: SideAlign,
    /// The capability legend under the list.
    pub show_legend: bool,
    /// Each provider's mark, for the trigger and the group labels.
    pub provider_mark: Option<ProviderMark>,
    /// Every string.
    pub labels: ModelPickerLabels,
}

impl Default for ModelPickerProps {
    fn default() -> Self {
        Self {
            models: Vec::new(),
            providers: Vec::new(),
            loading: Value::Fixed(false),
            disabled: Value::Fixed(false),
            size: ModelPickerSize::default(),
            side: Side::Bottom,
            align: SideAlign::Start,
            show_legend: true,
            provider_mark: None,
            labels: ModelPickerLabels::default(),
        }
    }
}

impl ModelPickerProps {
    setters!(
        models: Vec<ModelOption>,
        providers: Vec<ModelProvider>,
        size: ModelPickerSize,
        side: Side,
        align: SideAlign,
        show_legend: bool,
        labels: ModelPickerLabels,
    );

    /// `models` grouped by `providers`.
    #[must_use]
    pub fn new(models: Vec<ModelOption>, providers: Vec<ModelProvider>) -> Self {
        Self {
            models,
            providers,
            ..Self::default()
        }
    }

    /// Set [`loading`](Self::loading): a value or a closure.
    #[must_use]
    pub fn loading<M>(mut self, loading: impl IntoValue<bool, M>) -> Self {
        self.loading = loading.into_value();
        self
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`provider_mark`](Self::provider_mark): `f(provider_id)` gives a 16 px mark.
    #[must_use]
    pub fn provider_mark<E: IntoElement>(mut self, f: impl Fn(&str) -> E + 'static) -> Self {
        self.provider_mark = Some(Rc::new(move |id| f(id).into_element()));
        self
    }
}

/// A model picker being built.
#[must_use]
pub struct ModelPicker {
    props: ModelPickerProps,
    value: Bind<String>,
}

/// A model picker. The first model that can be picked is chosen until a value is given.
pub fn model_picker(props: ModelPickerProps) -> ModelPicker {
    let first = props
        .models
        .iter()
        .find(|m| !m.disabled)
        .map(|m| m.id.clone())
        .unwrap_or_default();
    ModelPicker {
        props,
        value: Bind::default_value(first),
    }
}

impl ModelPicker {
    /// The model is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The model is the caller's value (a closure or a value); a pick only calls `on_change`.
    pub fn value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.value = self.value.with_value(value);
        self
    }

    /// The model starts as `id`, kept by the picker.
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(id.into());
        self
    }

    /// Hears every pick.
    pub fn on_change(mut self, f: impl Into<gui::Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

/// A model in its display place: its group and its option's node.
struct Row {
    model: ModelOption,
    provider_name: String,
    node: gui::access::NodeRef,
}

impl Row {
    fn matches(&self, q: &str) -> bool {
        let m = &self.model;
        q.is_empty()
            || m.name.to_lowercase().contains(q)
            || self.provider_name.to_lowercase().contains(q)
            || m.description.as_ref().is_some_and(|d| d.to_lowercase().contains(q))
            || m.capabilities.iter().any(|c| c.word().contains(q))
    }

    /// What a reader hears: name, capabilities, then why it is locked.
    fn spoken(&self, labels: &ModelPickerLabels) -> String {
        let m = &self.model;
        let mut s = m.name.clone();
        if m.is_new {
            s.push_str(&format!(", {}", labels.new_tag));
        }
        if let Some(d) = &m.description
            && !m.disabled
        {
            s.push_str(&format!(", {d}"));
        }
        for c in &m.capabilities {
            s.push_str(&format!(", {}", c.label()));
        }
        if m.disabled {
            s.push_str(&format!(", {}", labels.unavailable));
            if let Some(r) = &m.disabled_reason {
                s.push_str(&format!(": {r}"));
            }
        }
        s
    }
}

/// The groups in order, each with its rows.
fn grouped(props: &ModelPickerProps) -> Vec<(String, String, Vec<Rc<Row>>)> {
    let mut groups: Vec<(String, String, Vec<Rc<Row>>)> = props
        .providers
        .iter()
        .map(|p| (p.id.clone(), p.name.clone(), Vec::new()))
        .collect();
    for m in &props.models {
        let at = match groups.iter().position(|(id, _, _)| *id == m.provider) {
            Some(at) => at,
            None => {
                groups.push((m.provider.clone(), m.provider.clone(), Vec::new()));
                groups.len().saturating_sub(1)
            }
        };
        if let Some((_, name, rows)) = groups.get_mut(at) {
            rows.push(Rc::new(Row {
                model: m.clone(),
                provider_name: name.clone(),
                node: gui::access::NodeRef::new(),
            }));
        }
    }
    groups.retain(|(_, _, rows)| !rows.is_empty());
    groups
}

impl IntoElement for ModelPicker {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let value = once::use_model(value);
            let open = Signal::new(false);
            let search = TextField::new("");
            let highlight: Signal<Option<String>> = Signal::new(None);
            let groups = Rc::new(grouped(&props));
            let rows: Rc<Vec<Rc<Row>>> = Rc::new(groups.iter().flat_map(|(_, _, r)| r.iter().cloned()).collect());
            let query = Computed::new(move || search.text().trim().to_lowercase());
            // The ids the search leaves, in display order.
            let shown = {
                let rows = rows.clone();
                Computed::new(move || {
                    let q = query.get();
                    rows.iter()
                        .filter(|r| r.matches(&q))
                        .map(|r| r.model.id.clone())
                        .collect::<Vec<_>>()
                })
            };
            let enabled = {
                let rows = rows.clone();
                Rc::new(move |id: &str| rows.iter().any(|r| r.model.id == id && !r.model.disabled))
            };
            // Each new search, and each opening, highlights the chosen model if shown, else the first available.
            let first = {
                let enabled = enabled.clone();
                move || {
                    let cur = value.get_untracked().unwrap_or_default();
                    let ids = shown.get_untracked();
                    if ids.contains(&cur) && enabled(&cur) {
                        return Some(cur);
                    }
                    ids.into_iter().find(|id| enabled(id))
                }
            };
            {
                let first = first.clone();
                gui::watch(
                    move || (open.get(), shown.get()),
                    move |(o, _), _| {
                        if *o {
                            highlight.set(first());
                        }
                    },
                );
                gui::watch(
                    move || open.get(),
                    move |o, _| {
                        if !*o {
                            search.set_text("");
                        }
                    },
                );
            }
            let pick = {
                let enabled = enabled.clone();
                Rc::new(move |id: &str| {
                    if enabled(id) {
                        value.set(id.to_owned());
                        open.set(false);
                    }
                })
            };
            let step = {
                let enabled = enabled.clone();
                move |forward: bool| {
                    let ids: Vec<String> = shown.get_untracked().into_iter().filter(|id| enabled(id)).collect();
                    if ids.is_empty() {
                        return;
                    }
                    let cur = highlight.get_untracked();
                    let at = cur.and_then(|h| ids.iter().position(|i| *i == h));
                    let len = ids.len();
                    let next = match (at, forward) {
                        (None, true) => 0,
                        (None, false) => len.saturating_sub(1),
                        (Some(i), true) => i.saturating_add(1).checked_rem(len).unwrap_or(0),
                        (Some(i), false) => i.checked_sub(1).unwrap_or(len.saturating_sub(1)),
                    };
                    highlight.set(ids.get(next).cloned());
                }
            };
            let labels = props.labels.clone();
            let small = props.size == ModelPickerSize::Sm;
            let trigger = trigger(c, &props, value, open, rows.clone(), small);
            let field_rows = rows;
            let key_pick = pick.clone();
            let field = div()
                .named("model-picker-search-row")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(36.0)
                .padding_x(10.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .icon_size(14.0)
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::Search))
                .child(
                    text_input(&search)
                        .named("model-picker-search")
                        .role(Role::ComboBox)
                        .aria_label(labels.search.clone())
                        .aria_expanded(Some(true))
                        .active_descendant(move || {
                            let h = highlight.get()?;
                            field_rows.iter().find(|r| r.model.id == h).map(|r| r.node)
                        })
                        .placeholder(labels.search.clone())
                        .placeholder_color(move || Some(c.get().fg_subtle))
                        .text_color(move || c.get().fg)
                        .text_size(13.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .on_key_down(move |ev| {
                            if ev.is(NamedKey::ArrowDown) {
                                step(true);
                                true
                            } else if ev.is(NamedKey::ArrowUp) {
                                step(false);
                                true
                            } else if ev.is(NamedKey::Enter) {
                                if let Some(h) = highlight.get_untracked() {
                                    key_pick(&h);
                                }
                                true
                            } else {
                                false
                            }
                        }),
                );
            let list = groups.iter().fold(
                div()
                    .named("model-picker-list")
                    .role(Role::ListBox)
                    .aria_label(labels.list.clone())
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .max_height(320.0)
                    .overflow_y(Overflow::Scroll)
                    .padding(4.0),
                |list, (pid, pname, rows)| {
                    let ids: Vec<String> = rows.iter().map(|r| r.model.id.clone()).collect();
                    let any = move || shown.with(|s| ids.iter().any(|i| s.contains(i)));
                    let group = div()
                        .named("model-picker-group")
                        .role(Role::Group)
                        .aria_label(pname.clone())
                        .display(move || if any() { Display::Flex } else { Display::None })
                        .flex_direction(FlexDirection::Column)
                        .child(group_label(c, pid, pname, props.provider_mark.clone()));
                    let group = rows.iter().fold(group, |g, r| {
                        g.child(option(c, r.clone(), &labels, value, highlight, shown, pick.clone()))
                    });
                    list.child(group)
                },
            );
            let empty_label = labels.empty;
            let list = list.child(
                text(empty_label)
                    .named("model-picker-empty")
                    .display(move || {
                        if shown.with(Vec::is_empty) {
                            Display::Flex
                        } else {
                            Display::None
                        }
                    })
                    .padding_y(20.0)
                    .align_self(Align::Center)
                    .text_size(13.0)
                    .text_color(move || c.get().fg_subtle),
            );
            let legend = props.show_legend.then(|| legend(c));
            let (side, align) = (props.side, props.align);
            div().named("model-picker").child(
                popover(trigger, move |p| {
                    p.side(side).align(align).width(300.0).padding(0.0).child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(field)
                            .child(list)
                            .when_some(legend, gui::Div::child),
                    )
                })
                .open(open),
            )
        })
        .into_element()
    }
}

/// The trigger: the provider's mark, the model's name and a chevron; a spinner and "Loading models" while loading.
fn trigger(
    c: ChatcnHandle,
    props: &ModelPickerProps,
    value: once::UseModel<String>,
    open: Signal<bool>,
    rows: Rc<Vec<Rc<Row>>>,
    small: bool,
) -> Div {
    let (loading, off, faded) = (props.loading.clone(), props.disabled.clone(), props.disabled.clone());
    let (label_loading, glyph_loading) = (loading.clone(), loading.clone());
    let labels = props.labels.clone();
    let mark = props.provider_mark.clone();
    let name_rows = rows.clone();
    let name_of = move || {
        let id = value.get().unwrap_or_default();
        name_rows
            .iter()
            .find(|r| r.model.id == id)
            .map_or(id, |r| r.model.name.clone())
    };
    let name_said = name_of.clone();
    let loading_word = labels.loading.clone();
    quiet_trigger(c, small, move || open.get())
        .named("model-picker-trigger")
        .aria_label(move || {
            Some(if crate::read(&label_loading) {
                labels.loading.clone()
            } else {
                format!("{}: {}", labels.model, name_said())
            })
        })
        .disabled(move || crate::read(&off))
        .opacity(move || if crate::read(&faded) { 0.5 } else { 1.0 })
        .child(dynamic_view(
            move || {
                let loading = crate::read(&glyph_loading);
                let pid = rows
                    .iter()
                    .find(|r| Some(&r.model.id) == value.get().as_ref())
                    .map(|r| r.model.provider.clone());
                (loading, pid)
            },
            move |(loading, pid)| {
                if *loading {
                    return shadcn::spinner().size(14.0).into_element();
                }
                match (&mark, pid) {
                    (Some(f), Some(pid)) => div().size(16.0).flex_shrink(0.0).child(f(pid)).into_element(),
                    _ => Element::Empty,
                }
            },
        ))
        .child(
            text_bound(move || {
                if crate::read(&loading) {
                    loading_word.clone()
                } else {
                    name_of()
                }
            })
            .named("model-picker-name")
            .truncate(true),
        )
        .child(icon(Icon::ChevronDown).size(14.0).opacity(0.7))
}

/// A group's label: the provider's mark and name.
fn group_label(c: ChatcnHandle, pid: &str, name: &str, mark: Option<ProviderMark>) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_x(8.0)
        .padding_top(8.0)
        .padding_bottom(4.0)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_subtle)
        .aria_hidden(true)
        .when_some(mark, |d, f| d.child(div().size(16.0).child(f(pid))))
        .child(text(name.to_owned()))
}

/// One model's row.
fn option(
    c: ChatcnHandle,
    row: Rc<Row>,
    labels: &ModelPickerLabels,
    value: once::UseModel<String>,
    highlight: Signal<Option<String>>,
    shown: Computed<Vec<String>>,
    pick: Rc<dyn Fn(&str)>,
) -> Div {
    let m = row.model.clone();
    let (id_shown, id_lit, id_sel, id_hover, id_pick, id_check) = (
        m.id.clone(),
        m.id.clone(),
        m.id.clone(),
        m.id.clone(),
        m.id.clone(),
        m.id.clone(),
    );
    let off = m.disabled;
    let detail = if off {
        m.disabled_reason.clone()
    } else {
        m.description.clone()
    };
    let caps = m.capabilities.iter().fold(
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .icon_size(14.0)
            .aria_hidden(true),
        |d, cap| d.child(icon(cap.glyph()).named("model-picker-capability")),
    );
    div()
        .named("model-picker-option")
        .node_ref(Some(row.node))
        .role(Role::ListBoxOption)
        .aria_label(row.spoken(labels))
        .aria_selected(move || Some(value.get().as_deref() == Some(id_sel.as_str())))
        .unavailable(off)
        .display(move || {
            if shown.with(|s| s.contains(&id_shown)) {
                Display::Flex
            } else {
                Display::None
            }
        })
        .align_items(Align::Center)
        .gap(8.0)
        .padding_x(8.0)
        .padding_y(6.0)
        .radius(move || Radii::concentric(c.get().radius.lg, 4.0))
        .cursor(if off { Cursor::Default } else { Cursor::Pointer })
        .background(move || (highlight.get().as_deref() == Some(id_lit.as_str())).then(|| c.get().fill_hover))
        .text_color(move || if off { c.get().fg_subtle } else { c.get().fg })
        .on_hover(move |h| {
            if h && !off {
                highlight.set(Some(id_hover.clone()));
            }
        })
        .on_click(move |_| pick(&id_pick))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .child(text(m.name.clone()).text_size(13.0).font_weight(500).truncate(true))
                        .when(m.is_new, |d| {
                            d.child(
                                text(labels.new_tag.clone())
                                    .named("model-picker-new")
                                    .text_size(11.0)
                                    .font_weight(500)
                                    .padding_x(6.0)
                                    .radius(move || c.get().radius.xs)
                                    .text_color(move || c.get().status.blue.fg)
                                    .background(move || c.get().status.blue.bg),
                            )
                        }),
                )
                .when_some(detail, |d, t| {
                    d.child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .icon_size(12.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                            .when(off, |d| d.child(icon(glyphs::lock()).named("model-picker-lock")))
                            .child(text(t).truncate(true)),
                    )
                })
                .when(off && m.disabled_reason.is_none(), |d| {
                    d.child(icon(glyphs::lock()).named("model-picker-lock").size(12.0))
                }),
        )
        .child(caps.text_color(move || c.get().fg_subtle))
        .child(
            div()
                .size(14.0)
                .flex_shrink(0.0)
                .icon_size(14.0)
                .aria_hidden(true)
                .opacity(move || {
                    if value.get().as_deref() == Some(id_check.as_str()) {
                        1.0
                    } else {
                        0.0
                    }
                })
                .child(icon(Icon::Check)),
        )
}

/// The legend: each capability's glyph and name.
fn legend(c: ChatcnHandle) -> Div {
    ModelCapability::ALL.iter().fold(
        div()
            .named("model-picker-legend")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(12.0)
            .padding_x(12.0)
            .padding_y(8.0)
            .border_top(1.0)
            .border_color(move || c.get().border)
            .icon_size(12.0)
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle),
        |d, cap| {
            d.child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(icon(cap.glyph()))
                    .child(text(cap.label())),
            )
        },
    )
}
