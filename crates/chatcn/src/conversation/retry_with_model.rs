//! Retry with model (Pro): the retry action with a choice, a new seed from the same model or another model, and
//! every version kept and labelled with the model that wrote it.
//!
//! [`retry_with_model`] sits in the message actions at the toolbar's size and tone and opens a menu: "Same model,
//! new seed" first, naming the model so a retry never switches models by surprise, then every model with its note
//! and a check on the current one. [`response_versions`] is the branch navigator plus a quiet label for the version
//! on screen: its model, "new seed" when it was one, and a shimmering "Writing with" while it generates. The label
//! changes in place, so switching never moves the toolbar. [`use_response_versions`] keeps the list: `add` appends a
//! pending version and shows it, `settle` fills it in, `fail` drops it and goes back.
//!
//! The trigger is named "Retry response"; the current model is read as current in the menu. The switcher is a group
//! named "Version 2 of 3"; the model label is a polite live region. The version label swaps with the kit's 150 ms
//! swap (opacity only under reduced motion).

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, ComponentElement, Computed, Element, Icon, Live, Role, SideAlign, Signal, div, icon, text, text_bound,
};
use shadcn::{MenuItem, ShimmerExt};

use crate::conversation::branch_navigator::branch_navigator;
use crate::conversation::parts::{call, glyph, icon_button};
use crate::motion;
use crate::primitives::menu::{menu, menu_content, menu_item, menu_label, menu_separator, menu_trigger};
use crate::theme::use_chatcn;

/// A model a reply can be retried with.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RetryModel {
    /// Its id.
    pub id: String,
    /// Its name, as listed.
    pub name: String,
    /// A short note ("Fastest", "Best for code").
    pub note: Option<String>,
    /// It cannot be picked now.
    pub disabled: bool,
}

impl RetryModel {
    setters!(note: Option<String>, disabled: bool);

    /// A model named `name`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            note: None,
            disabled: false,
        }
    }
}

/// How a retry differs from the version on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RetryMode {
    /// The same model with a new seed.
    Seed,
    /// Another model.
    Model,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RetryWithModelLabels {
    /// The trigger's name.
    pub trigger: String,
    /// The first entry.
    pub same_model: String,
    /// Above the models.
    pub switch_model: String,
    /// Said after the current model's name.
    pub current: String,
    /// After a seed version's model.
    pub new_seed: String,
    /// Before the model while a version generates.
    pub writing_with: String,
}

impl Default for RetryWithModelLabels {
    fn default() -> Self {
        Self {
            trigger: "Retry response".to_owned(),
            same_model: "Same model, new seed".to_owned(),
            switch_model: "Switch model".to_owned(),
            current: "current".to_owned(),
            new_seed: "new seed".to_owned(),
            writing_with: "Writing with".to_owned(),
        }
    }
}

impl RetryWithModelLabels {
    setters!(
        trigger: String,
        same_model: String,
        switch_model: String,
        current: String,
        new_seed: String,
        writing_with: String,
    );
}

/// What the retry menu offers.
#[derive(Clone)]
#[non_exhaustive]
pub struct RetryWithModelProps {
    /// The models listed.
    pub models: Vec<RetryModel>,
    /// The id of the model behind the version on screen (a value or a closure).
    pub current: Value<String>,
    /// Off, as while the message streams (a value or a closure).
    pub disabled: Value<bool>,
    /// The menu's alignment. Start by default.
    pub align: SideAlign,
    /// Every string.
    pub labels: RetryWithModelLabels,
    /// Called with the model's id and how the retry differs.
    pub on_retry: Option<Callback<(String, RetryMode)>>,
}

impl Default for RetryWithModelProps {
    fn default() -> Self {
        Self {
            models: Vec::new(),
            current: Value::Fixed(String::new()),
            disabled: Value::Fixed(false),
            align: SideAlign::Start,
            labels: RetryWithModelLabels::default(),
            on_retry: None,
        }
    }
}

impl RetryWithModelProps {
    setters!(models: Vec<RetryModel>, align: SideAlign, labels: RetryWithModelLabels);

    /// Offer `models`, the one on screen being `current` (a value or a closure).
    #[must_use]
    pub fn new<M>(models: Vec<RetryModel>, current: impl IntoValue<String, M>) -> Self {
        Self {
            models,
            current: current.into_value(),
            ..Self::default()
        }
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`on_retry`](Self::on_retry): `f(model_id, mode)`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String, RetryMode) + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |(id, mode)| f(id, mode)));
        self
    }
}

/// The retry action and its menu.
#[must_use]
pub fn retry_with_model(props: RetryWithModelProps) -> ComponentElement {
    once::component(move || {
        let c = use_chatcn();
        let RetryWithModelProps {
            models,
            current,
            disabled,
            align,
            labels,
            on_retry,
        } = props;
        let current = Computed::new(move || crate::read(&current));
        let disabled = Computed::new(move || crate::read(&disabled));
        let names: Vec<(String, String)> = models.iter().map(|m| (m.id.clone(), m.name.clone())).collect();
        let current_name = move || {
            let id = current.get();
            names
                .iter()
                .find(|(m, _)| *m == id)
                .map_or(id.clone(), |(_, n)| n.clone())
        };
        let trigger_label = labels.trigger.clone();
        let trigger = icon_button(
            c,
            "retry-with-model",
            28.0,
            move || trigger_label.clone(),
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(2.0)
                .child(glyph(Icon::RotateCcw))
                .child(icon(Icon::ChevronDown).size(10.0)),
        )
        .width(40.0)
        .hit_slop(8.0)
        .unavailable(move || disabled.get())
        .opacity(move || if disabled.get() { 0.5 } else { 1.0 });
        let seed_retry = on_retry.clone();
        let same = labels.same_model.clone();
        let content = menu_content()
            .align(align)
            .width(260.0)
            .child(
                menu_item("retry-same-model", MenuItem::default())
                    .on_select(move |_| call(seed_retry.as_ref(), (gui::untrack(|| current.get()), RetryMode::Seed)))
                    .child(icon(Icon::RotateCcw))
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .min_width(0.0)
                            .child(text(same))
                            .child(
                                text_bound(current_name)
                                    .named("retry-same-model-name")
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle),
                            ),
                    ),
            )
            .child(menu_separator())
            .child(menu_label(&labels.switch_model));
        let current_word = labels.current;
        let content = models.into_iter().fold(content, |m, model| {
            let RetryModel {
                id,
                name,
                note,
                disabled: off,
            } = model;
            let (pick, mine) = (id.clone(), id.clone());
            let on_retry = on_retry.clone();
            let word = current_word.clone();
            let is_current = move || current.get() == mine;
            m.child(
                menu_item(&format!("retry-model-{id}"), MenuItem::default().disabled(off))
                    .on_select(move |_| call(on_retry.as_ref(), (pick.clone(), RetryMode::Model)))
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .min_width(0.0)
                            .flex_grow(1.0)
                            .child(text(name))
                            .when(note.is_some(), |d| {
                                d.child(
                                    text(note.unwrap_or_default())
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_subtle),
                                )
                            }),
                    )
                    .child(show(is_current, move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .child(
                                // Read as "current"; the eye sees the check.
                                text(format!(", {word}"))
                                    .named("retry-model-current")
                                    .position(Position::Absolute)
                                    .size(1.0)
                                    .overflow(Overflow::Hidden)
                                    .opacity(0.0),
                            )
                            .child(icon(Icon::Check).aria_hidden(true))
                    })),
            )
        });
        div()
            .named("retry-with-model-root")
            .child(menu().child(menu_trigger(trigger)).child(content))
    })
}

/// One version of a reply.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ResponseVersion {
    /// Its id, the caller's.
    pub id: String,
    /// The model that wrote it, by name.
    pub model: String,
    /// It was a new seed from the same model.
    pub seed: bool,
    /// It is still being written.
    pub pending: bool,
    /// Its text, once written.
    pub value: String,
}

impl ResponseVersion {
    setters!(seed: bool, pending: bool, value: String);

    /// A version `id` written by `model`.
    #[must_use]
    pub fn new(id: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            model: model.into(),
            seed: false,
            pending: false,
            value: String::new(),
        }
    }
}

/// The versions of a reply and the one on screen, kept by [`use_response_versions`].
#[derive(Clone, Copy)]
pub struct ResponseVersionsState {
    versions: Signal<Vec<ResponseVersion>>,
    index: Signal<usize>,
    /// Where each pending version came from, by the id of the version shown when it was added (an index would go
    /// stale as earlier versions are dropped), to go back on a failure.
    back: Signal<Vec<(String, Option<String>)>>,
}

/// Keep the versions of a reply, showing the newest.
#[must_use]
pub fn use_response_versions(initial: Vec<ResponseVersion>) -> ResponseVersionsState {
    let last = initial.len().saturating_sub(1);
    ResponseVersionsState {
        versions: Signal::new(initial),
        index: Signal::new(last),
        back: Signal::new(Vec::new()),
    }
}

impl ResponseVersionsState {
    /// Every version (tracked).
    #[must_use]
    pub fn versions(self) -> Vec<ResponseVersion> {
        self.versions.get()
    }

    /// The index on screen (tracked).
    #[must_use]
    pub fn index(self) -> usize {
        self.index.get()
    }

    /// The version on screen (tracked).
    #[must_use]
    pub fn current(self) -> Option<ResponseVersion> {
        let i = self.index.get();
        self.versions.with(|v| v.get(i).cloned())
    }

    /// Show version `i` (clamped).
    pub fn set_index(self, i: usize) {
        let last = self.versions.with_untracked(Vec::len).saturating_sub(1);
        self.index.set(i.min(last));
    }

    /// Append `version` as pending and show it. An id already kept is not added twice: it is shown.
    pub fn add(self, version: ResponseVersion) {
        let at = self
            .versions
            .with_untracked(|v| v.iter().position(|x| x.id == version.id));
        if let Some(at) = at {
            self.index.set(at);
            return;
        }
        let shown = self.index.get_untracked();
        let from = self.versions.with_untracked(|v| v.get(shown).map(|x| x.id.clone()));
        let id = version.id.clone();
        self.versions.update(|v| {
            v.push(ResponseVersion {
                pending: true,
                ..version
            });
        });
        self.back.update(|b| b.push((id, from)));
        self.index.set(self.versions.with_untracked(Vec::len).saturating_sub(1));
    }

    /// Fill in version `id` with its text; it is no longer pending.
    pub fn settle(self, id: &str, value: impl Into<String>) {
        let value = value.into();
        self.versions.update(|v| {
            if let Some(x) = v.iter_mut().find(|x| x.id == id) {
                x.pending = false;
                x.value = value;
            }
        });
        self.back.update(|b| b.retain(|(x, _)| x != id));
    }

    /// Drop pending version `id` and go back to where it was added from. A settled version is kept.
    pub fn fail(self, id: &str) {
        let Some(at) = self
            .versions
            .with_untracked(|v| v.iter().position(|x| x.id == id && x.pending))
        else {
            return;
        };
        let from = self
            .back
            .with_untracked(|b| b.iter().find(|(x, _)| x == id).and_then(|(_, f)| f.clone()));
        // What is on screen, by id, before the list shifts.
        let shown = self.index.get_untracked();
        let shown_id = self.versions.with_untracked(|v| v.get(shown).map(|x| x.id.clone()));
        self.versions.update(|v| {
            let _gone = v.remove(at);
        });
        self.back.update(|b| b.retain(|(x, _)| x != id));
        let position = |want: &str| self.versions.with_untracked(|v| v.iter().position(|x| x.id == want));
        let to = if shown == at {
            // The failed one was on screen: back to its origin, else the one before it.
            from.as_deref().and_then(position).unwrap_or(at.saturating_sub(1))
        } else {
            shown_id.as_deref().and_then(position).unwrap_or(shown)
        };
        let len = self.versions.with_untracked(Vec::len);
        self.index.set(to.min(len.saturating_sub(1)));
    }
}

/// The version switcher with its model label, being built.
#[must_use]
pub struct ResponseVersions {
    versions: Value<Vec<ResponseVersion>>,
    index: Option<Value<usize>>,
    on_index_change: Option<Callback<usize>>,
    labels: RetryWithModelLabels,
}

/// The version switcher and the label of the version on screen.
pub fn response_versions<M>(versions: impl IntoValue<Vec<ResponseVersion>, M>) -> ResponseVersions {
    ResponseVersions {
        versions: versions.into_value(),
        index: None,
        on_index_change: None,
        labels: RetryWithModelLabels::default(),
    }
}

impl ResponseVersions {
    /// The index on screen, 0-based (a value or a closure); the newest when not given.
    pub fn index<M>(mut self, index: impl IntoValue<usize, M>) -> Self {
        self.index = Some(index.into_value());
        self
    }

    /// Hears every move.
    pub fn on_index_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_index_change = Some(Callback::new(f));
        self
    }

    /// Every string.
    pub fn labels(mut self, labels: RetryWithModelLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Follow a [`use_response_versions`] list both ways.
    pub fn state(self, state: ResponseVersionsState) -> Self {
        self.index(move || state.index.get())
            .on_index_change(move |i| state.set_index(i))
    }
}

impl IntoElement for ResponseVersions {
    fn into_element(self) -> Element {
        let Self {
            versions,
            index,
            on_index_change,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let versions = Computed::new(move || crate::read(&versions));
            let count = move || versions.with(Vec::len);
            // Controlled only when the caller gives an index; otherwise the element keeps its own (the newest
            // until the reader moves).
            let controlled = index.is_some();
            let moved: Signal<Option<usize>> = Signal::new(None);
            let shown = Computed::new(move || {
                let last = count().saturating_sub(1);
                match &index {
                    Some(i) => crate::read(i).min(last),
                    None => moved.get().map_or(last, |m| m.min(last)),
                }
            });
            let version = Computed::new(move || versions.with(|v| v.get(shown.get()).cloned()));
            let pending = move || version.with(|v| v.as_ref().is_some_and(|v| v.pending));
            let nav = branch_navigator(count)
                .index_value(move || shown.get())
                .on_index_change(move |i: usize| {
                    if !controlled {
                        moved.set(Some(i));
                    }
                    call(on_index_change.as_ref(), i);
                })
                .pending(pending)
                .noun("version");
            let RetryWithModelLabels {
                new_seed, writing_with, ..
            } = labels;
            let key = move || version.with(|v| v.as_ref().map(|v| (v.id.clone(), v.pending)));
            div()
                .named("response-versions")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .min_width(0.0)
                .child(nav)
                .child(
                    div()
                        .named("response-versions-label")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .min_width(0.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(dynamic_view(key, move |k| {
                            let Some((_, pending)) = k.clone() else {
                                return div().into_element();
                            };
                            let v = gui::untrack(|| version.get()).unwrap_or_else(|| ResponseVersion::new("", ""));
                            let row = div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .min_width(0.0)
                                .animation(motion::swap_in(0.96));
                            if pending {
                                let t = text(format!("{writing_with} {}", v.model))
                                    .named("response-versions-writing")
                                    .font_weight(500);
                                let t = if motion::reduced() {
                                    t
                                } else {
                                    t.shimmer(motion::shimmer())
                                };
                                return row.child(t).into_element();
                            }
                            row.child(text(v.model).named("response-versions-model"))
                                .when(v.seed, |r| {
                                    r.child(text("·").aria_hidden(true).text_color(move || c.get().fg_faint))
                                        .child(text(new_seed.clone()).named("response-versions-seed"))
                                })
                                .into_element()
                        })),
                )
        })
        .into_element()
    }
}
