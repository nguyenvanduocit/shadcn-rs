//! Environment picker: where the agent runs. This machine, a new worktree, a cloud sandbox or an SSH host, each
//! with its machine and what an hour costs. The chosen cloud option grows a size control in place; its specs and
//! cost follow the size, and the session estimate in the footer rolls to the new figure.
//!
//! The options are a radio group with one tab stop (the chosen option): arrows choose the previous or next one,
//! skipping offline hosts, Home and End the first and last. An offline host cannot be chosen; it says why in words
//! and offers Reconnect beside the radio, never inside it. Costs are in cents.

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, div, icon, text,
    text_bound,
};

use crate::code::glyphs;
use crate::code::parts::{bar, card, format_cents, once_per, outline, pressed, rolling, solid};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What kind of place an environment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EnvironmentKind {
    /// This machine.
    #[default]
    Local,
    /// A new worktree on this machine.
    Worktree,
    /// A cloud sandbox.
    Cloud,
    /// A host over SSH.
    Ssh,
}

impl EnvironmentKind {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Worktree => "Worktree",
            Self::Cloud => "Cloud",
            Self::Ssh => "SSH",
        }
    }

    pub(crate) fn glyph(self) -> Icon {
        match self {
            Self::Local => glyphs::laptop(),
            Self::Worktree => glyphs::git_fork(),
            Self::Cloud => Icon::Cloud,
            Self::Ssh => glyphs::server(),
        }
    }
}

/// Whether an environment can take the task.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EnvironmentStatus {
    /// Ready.
    #[default]
    Online,
    /// Unreachable: it cannot be chosen.
    Offline,
    /// Coming up.
    Starting,
}

/// A size a cloud option offers.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EnvironmentSize {
    /// Its id.
    pub id: String,
    /// Its label (`4 vCPU`).
    pub label: String,
    /// Its machine, replacing the option's (`4 vCPU, 16 GB, 80 GB disk`).
    pub specs: String,
    /// What an hour costs, in cents.
    pub cents_per_hour: u64,
}

impl EnvironmentSize {
    /// Size `id` labelled `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, specs: impl Into<String>, cents_per_hour: u64) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            specs: specs.into(),
            cents_per_hour,
        }
    }
}

/// One place the agent can run.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EnvironmentOption {
    /// Its id.
    pub id: String,
    /// What kind of place.
    pub kind: EnvironmentKind,
    /// Its name.
    pub name: String,
    /// The host, path or region.
    pub detail: Option<String>,
    /// Its machine (`14 cores, 36 GB`).
    pub specs: Option<String>,
    /// What an hour costs, in cents; zero is free.
    pub cents_per_hour: u64,
    /// Sizes to choose from (cloud).
    pub sizes: Vec<EnvironmentSize>,
    /// Online, offline or starting.
    pub status: EnvironmentStatus,
    /// Words for the status (`Unreachable since 09:12`, `Provisioning`).
    pub status_text: Option<String>,
}

impl EnvironmentOption {
    setters!(
        id: String,
        kind: EnvironmentKind,
        name: String,
        detail: Option<String>,
        specs: Option<String>,
        cents_per_hour: u64,
        sizes: Vec<EnvironmentSize>,
        status: EnvironmentStatus,
        status_text: Option<String>,
    );

    /// Option `id`, a `kind` named `name`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: EnvironmentKind, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            ..Self::default()
        }
    }

    /// The size `size` names, else the first.
    #[must_use]
    pub fn size_of(&self, size: Option<&str>) -> Option<&EnvironmentSize> {
        self.sizes
            .iter()
            .find(|s| Some(s.id.as_str()) == size)
            .or_else(|| self.sizes.first())
    }

    /// Its cost per hour at `size`.
    #[must_use]
    pub fn rate(&self, size: Option<&str>) -> u64 {
        self.size_of(size).map_or(self.cents_per_hour, |s| s.cents_per_hour)
    }

    /// Its machine at `size`.
    #[must_use]
    pub fn machine(&self, size: Option<&str>) -> Option<String> {
        self.size_of(size)
            .map(|s| s.specs.clone())
            .or_else(|| self.specs.clone())
    }

    fn online(&self) -> bool {
        self.status != EnvironmentStatus::Offline
    }
}

/// `Free` or `$0.24/h`.
fn rate_words(cents: u64) -> String {
    if cents == 0 {
        "Free".to_owned()
    } else {
        format!("{}/h", format_cents(cents))
    }
}

/// What the picker shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EnvironmentPickerProps {
    /// The places.
    pub options: Vec<EnvironmentOption>,
    /// Hours the estimate assumes.
    pub estimate_hours: u64,
    /// Start was pressed and the environment is coming up.
    pub starting: bool,
    /// Read only.
    pub disabled: bool,
    /// Not loaded: a skeleton.
    pub loading: bool,
    /// The group's name.
    pub label: String,
}

impl Default for EnvironmentPickerProps {
    fn default() -> Self {
        Self {
            options: Vec::new(),
            estimate_hours: 2,
            starting: false,
            disabled: false,
            loading: false,
            label: "Environment".to_owned(),
        }
    }
}

impl EnvironmentPickerProps {
    setters!(
        options: Vec<EnvironmentOption>,
        estimate_hours: u64,
        starting: bool,
        disabled: bool,
        loading: bool,
        label: String,
    );

    /// A picker over `options`.
    #[must_use]
    pub fn new(options: Vec<EnvironmentOption>) -> Self {
        Self {
            options,
            ..Self::default()
        }
    }

    /// The option `value` names when it can be chosen, else the first that can.
    #[must_use]
    pub fn chosen(&self, value: Option<&str>) -> Option<&EnvironmentOption> {
        self.options
            .iter()
            .find(|o| Some(o.id.as_str()) == value && o.online())
            .or_else(|| self.options.iter().find(|o| o.online()))
    }
}

/// An environment picker being built.
#[must_use]
pub struct EnvironmentPicker {
    props: Value<EnvironmentPickerProps>,
    value: Bind<String>,
    size: Bind<String>,
    on_start: Option<Callback<(String, Option<String>)>>,
    on_reconnect: Option<Callback<String>>,
}

/// An environment picker over `props` (a value, or a closure that reads the options as they change).
pub fn environment_picker<M>(props: impl IntoValue<EnvironmentPickerProps, M>) -> EnvironmentPicker {
    EnvironmentPicker {
        props: props.into_value(),
        value: Bind::default(),
        size: Bind::default(),
        on_start: None,
        on_reconnect: None,
    }
}

impl EnvironmentPicker {
    /// The chosen option is the caller's, both ways.
    pub fn value(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The option chosen at first.
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(id.into());
        self
    }

    /// Hears the chosen option change.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// The chosen option's size is the caller's, both ways.
    pub fn size(mut self, model: impl Into<Model<String>>) -> Self {
        self.size = self.size.with_model(model);
        self
    }

    /// The size chosen at first.
    pub fn default_size(mut self, id: impl Into<String>) -> Self {
        self.size = self.size.with_default(id.into());
        self
    }

    /// Hears the size change.
    pub fn on_size_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.size = self.size.on_change(f);
        self
    }

    /// Shows the footer with the estimate and Start; hears the option and its size.
    pub fn on_start(mut self, f: impl Fn(String, Option<String>) + 'static) -> Self {
        self.on_start = Some(Callback::new(move |(id, size)| f(id, size)));
        self
    }

    /// Shows Reconnect on offline hosts.
    pub fn on_reconnect(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_reconnect = Some(Callback::new(f));
        self
    }
}

/// The picker's state behind its rows. `Copy`.
#[derive(Clone, Copy)]
struct Picker {
    c: ChatcnHandle,
    data: Computed<EnvironmentPickerProps>,
    value: once::UseModel<String>,
    size: once::UseModel<String>,
    /// The chosen option's id.
    chosen: Computed<Option<String>>,
    /// A row to focus: it focuses itself.
    want: Signal<Option<String>>,
}

impl Picker {
    fn choose(self, id: &str) {
        if self.data.with_untracked(|p| p.disabled) {
            return;
        }
        let ok = self
            .data
            .with_untracked(|p| p.options.iter().any(|o| o.id == id && o.online()));
        if ok {
            self.value.set(id.to_owned());
        }
    }

    fn step(self, from: &str, key: NamedKey) {
        let ids: Vec<String> = self
            .data
            .with_untracked(|p| p.options.iter().filter(|o| o.online()).map(|o| o.id.clone()).collect());
        let Some(at) = ids.iter().position(|i| i == from) else {
            return;
        };
        let last = ids.len().saturating_sub(1);
        let to = match key {
            NamedKey::ArrowDown | NamedKey::ArrowRight => {
                if at >= last {
                    0
                } else {
                    at.saturating_add(1)
                }
            }
            NamedKey::ArrowUp | NamedKey::ArrowLeft => {
                if at == 0 {
                    last
                } else {
                    at.saturating_sub(1)
                }
            }
            NamedKey::Home => 0,
            _ => last,
        };
        if let Some(next) = ids.get(to) {
            self.choose(next);
            self.want.set(Some(next.clone()));
        }
    }

    fn size_id(self) -> Option<String> {
        let size = self.size.get();
        let chosen = self.chosen.get();
        self.data.with(|p| {
            p.chosen(chosen.as_deref())
                .and_then(|o| o.size_of(size.as_deref()))
                .map(|s| s.id.clone())
        })
    }
}

impl IntoElement for EnvironmentPicker {
    fn into_element(self) -> Element {
        let Self {
            props,
            value,
            size,
            on_start,
            on_reconnect,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let value = once::use_model(value);
            let size = once::use_model(size);
            let chosen = Computed::new(move || {
                let v = value.get();
                data.with(|p| p.chosen(v.as_deref()).map(|o| o.id.clone()))
            });
            let k = Picker {
                c,
                data,
                value,
                size,
                chosen,
                want: Signal::new(None),
            };
            let estimate = move || {
                let s = k.size_id();
                let id = chosen.get();
                data.with(|p| {
                    p.chosen(id.as_deref())
                        .map_or(0, |o| o.rate(s.as_deref()).saturating_mul(p.estimate_hours))
                })
            };
            let chosen_name = move || {
                let id = chosen.get();
                data.with(|p| p.chosen(id.as_deref()).map(|o| o.name.clone()).unwrap_or_default())
            };
            let has_start = on_start.is_some();
            let reconnect = on_reconnect.clone();
            card(c, "environment-picker")
                .child(
                    show(
                        move || data.with(|p| p.loading),
                        move || {
                            div()
                                .named("environment-picker-skeleton")
                                .aria_label("Loading environments")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(16.0)
                                .padding(16.0)
                                .children((0..3).map(move |_| {
                                    div()
                                        .display(Display::Flex)
                                        .gap(12.0)
                                        .child(
                                            shadcn::skeleton()
                                                .size(32.0)
                                                .radius(move || c.get().radius.md)
                                                .background(move || c.get().fill),
                                        )
                                        .child(
                                            div()
                                                .display(Display::Flex)
                                                .flex_direction(FlexDirection::Column)
                                                .gap(8.0)
                                                .child(bar(c, 120.0))
                                                .child(bar(c, 220.0)),
                                        )
                                }))
                        },
                    )
                    .or_else(move || {
                        let reconnect = reconnect.clone();
                        div()
                            .named("environment-picker-options")
                            .role(Role::RadioGroup)
                            .aria_label(move || Some(data.with(|p| p.label.clone())))
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .padding(6.0)
                            .child(each(
                                move || data.with(|p| p.options.clone()),
                                |o: &EnvironmentOption| o.id.clone(),
                                move |row| {
                                    let reconnect = reconnect.clone();
                                    once::component(move || option_row(k, row, reconnect)).into_element()
                                },
                            ))
                    }),
                )
                .child(show(
                    move || has_start && data.with(|p| !p.loading && p.options.iter().any(EnvironmentOption::online)),
                    move || {
                        let start = on_start.clone();
                        div()
                            .named("environment-picker-footer")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .padding_x(16.0)
                            .padding_y(10.0)
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .text_size(13.0)
                            .child(
                                div()
                                    .named("environment-picker-estimate")
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(4.0)
                                    .flex_grow(1.0)
                                    .text_color(move || c.get().fg_muted)
                                    .child(text("About"))
                                    .child(
                                        rolling(13.0, move || format_cents(estimate()))
                                            .font_weight(600)
                                            .text_color(move || c.get().fg),
                                    )
                                    .child(text_bound(move || {
                                        format!("for a {} h session", data.with(|p| p.estimate_hours))
                                    })),
                            )
                            .child({
                                // One start per choice: the host answers by setting `starting`, a press before
                                // that is the same request.
                                let sent = once_per(move || {
                                    (chosen.get(), k.size_id(), data.with(|p| (p.starting, p.disabled)))
                                });
                                solid("environment-picker-start")
                                    .unavailable(move || data.with(|p| p.disabled || p.starting) || sent.sent())
                                    .aria_label(move || Some(format!("Start on {}", chosen_name())))
                                    .on_click(move |_| {
                                        if data.with_untracked(|p| p.disabled || p.starting) || !sent.take() {
                                            return;
                                        }
                                        let id = gui::untrack(|| chosen.get());
                                        let size = gui::untrack(|| k.size_id());
                                        if let (Some(f), Some(id)) = (&start, id) {
                                            let _ = f.call((id, size));
                                        }
                                    })
                                    .child(show(move || data.with(|p| p.starting), || shadcn::spinner().size(12.0)))
                                    .child(text_bound(move || {
                                        if data.with(|p| p.starting) {
                                            format!("Starting {}", chosen_name())
                                        } else {
                                            format!("Start on {}", chosen_name())
                                        }
                                    }))
                            })
                    },
                ))
        })
        .into_element()
    }
}

/// One option: the radio with its glyph, name, kind, machine and cost; the sizes when chosen; Reconnect beside
/// it when offline.
fn option_row(k: Picker, row: Row<EnvironmentOption, String>, on_reconnect: Option<Callback<String>>) -> Div {
    let c = k.c;
    let key = Signal::new(row.key());
    let is_chosen = move || key.with_untracked(|id| k.chosen.with(|ch| ch.as_deref() == Some(id.as_str())));
    let offline = move || row.with_item(|o| !o.online());
    let disabled = move || k.data.with(|p| p.disabled);
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|id| k.want.with(|w| w.as_deref() == Some(id.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            k.want.set(None);
        }
    });
    let size = move || if is_chosen() { k.size_id() } else { None };
    let i = Interaction::new();
    let has_reconnect = on_reconnect.is_some();
    div()
        .named("environment-option")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding_x(10.0)
        .padding_y(10.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || {
            if is_chosen() {
                c.get().border_strong
            } else {
                gui::Color::TRANSPARENT
            }
        })
        .background(move || {
            if is_chosen() {
                Some(c.get().fill)
            } else {
                (i.hovered() && !offline()).then(|| c.get().fill)
            }
        })
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .opacity(move || if offline() { 0.6 } else { 1.0 })
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .child(
                    div()
                        .named("environment-radio")
                        .role(Role::RadioButton)
                        .interaction(i)
                        .track_focus(focus)
                        .focusable()
                        .tab_stop(move || is_chosen() && !disabled())
                        .unavailable(move || offline() || disabled())
                        .aria_checked(move || pressed(is_chosen()))
                        .aria_label(move || {
                            let s = size();
                            Some(row.with_item(|o| {
                                let mut words = format!("{}, {}", o.name, o.kind.word());
                                if let Some(m) = o.machine(s.as_deref()) {
                                    words.push_str(&format!(", {m}"));
                                }
                                words.push_str(&format!(", {}", rate_words(o.rate(s.as_deref()))));
                                match o.status {
                                    EnvironmentStatus::Offline => words.push_str(&format!(
                                        ", offline{}",
                                        o.status_text.as_ref().map(|t| format!(": {t}")).unwrap_or_default()
                                    )),
                                    EnvironmentStatus::Starting => words.push_str(&format!(
                                        ", {}",
                                        o.status_text.clone().unwrap_or_else(|| "starting".to_owned())
                                    )),
                                    EnvironmentStatus::Online => {}
                                }
                                words
                            }))
                        })
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(12.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .cursor(move || if offline() { Cursor::Default } else { Cursor::Pointer })
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| key.with_untracked(|id| k.choose(id)))
                        .on_key_down(move |ev| {
                            let id = key.get_untracked();
                            if ev.is(NamedKey::Space) {
                                k.choose(&id);
                                return true;
                            }
                            for n in [
                                NamedKey::ArrowDown,
                                NamedKey::ArrowUp,
                                NamedKey::ArrowLeft,
                                NamedKey::ArrowRight,
                                NamedKey::Home,
                                NamedKey::End,
                            ] {
                                if ev.is(n) {
                                    k.step(&id, n);
                                    return true;
                                }
                            }
                            false
                        })
                        .child(
                            div()
                                .aria_hidden(true)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .size(32.0)
                                .flex_shrink(0.0)
                                .radius(move || c.get().radius.md)
                                .border(1.0)
                                .border_color(move || c.get().border)
                                .background(move || c.get().inset)
                                .text_color(move || c.get().fg_muted)
                                .child(dynamic_view(
                                    move || row.with_item(|o| o.kind),
                                    |kind: &EnvironmentKind| icon(kind.glyph()).size(15.0),
                                )),
                        )
                        .child(
                            div()
                                .aria_hidden(true)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(2.0)
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .align_items(Align::Baseline)
                                        .gap(6.0)
                                        .child(
                                            text_bound(move || row.with_item(|o| o.name.clone()))
                                                .named("environment-name")
                                                .text_size(13.0)
                                                .font_weight(600),
                                        )
                                        .child(show(
                                            move || row.with_item(|o| o.kind != EnvironmentKind::Local),
                                            move || {
                                                text_bound(move || row.with_item(|o| o.kind.word().to_owned()))
                                                    .text_size(11.0)
                                                    .text_color(move || c.get().fg_subtle)
                                            },
                                        ))
                                        .child(show(
                                            move || row.with_item(|o| o.status != EnvironmentStatus::Online),
                                            move || {
                                                text_bound(move || {
                                                    row.with_item(|o| match o.status {
                                                        EnvironmentStatus::Offline => "Offline".to_owned(),
                                                        _ => o
                                                            .status_text
                                                            .clone()
                                                            .unwrap_or_else(|| "Starting".to_owned()),
                                                    })
                                                })
                                                .named("environment-status")
                                                .text_size(11.0)
                                                .text_color(
                                                    move || {
                                                        if offline() {
                                                            c.get().status.red.fg
                                                        } else {
                                                            c.get().status.blue.fg
                                                        }
                                                    },
                                                )
                                            },
                                        )),
                                )
                                .child(
                                    text_bound(move || {
                                        let s = size();
                                        row.with_item(|o| {
                                            let mut parts: Vec<String> = Vec::new();
                                            parts.extend(o.detail.clone());
                                            parts.extend(o.machine(s.as_deref()));
                                            if o.status == EnvironmentStatus::Offline {
                                                parts.extend(o.status_text.clone());
                                            }
                                            parts.join(" \u{b7} ")
                                        })
                                    })
                                    .named("environment-detail")
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted)
                                    .truncate(true)
                                    .nowrap(true),
                                ),
                        )
                        .child(
                            text_bound(move || {
                                let s = size();
                                row.with_item(|o| rate_words(o.rate(s.as_deref())))
                            })
                            .named("environment-rate")
                            .aria_hidden(true)
                            .text_size(13.0)
                            .tabular_nums(true)
                            .flex_shrink(0.0),
                        ),
                )
                .child(show(
                    move || offline() && has_reconnect,
                    move || {
                        let f = on_reconnect.clone();
                        outline("environment-reconnect")
                            .aria_label(move || Some(row.with_item(|o| format!("Reconnect {}", o.name))))
                            .child(icon(Icon::RefreshCw).size(12.0))
                            .child(text("Reconnect"))
                            .on_click(move |_| {
                                if let Some(f) = &f {
                                    let _ = f.call(key.get_untracked());
                                }
                            })
                    },
                )),
        )
        .child(show(
            move || is_chosen() && row.with_item(|o| !o.sizes.is_empty()),
            move || {
                div()
                    .named("environment-sizes")
                    .role(Role::Group)
                    .aria_label("Size")
                    .display(Display::Flex)
                    .align_self(Align::Start)
                    .gap(2.0)
                    .margin_left(44.0)
                    .padding(3.0)
                    .radius(move || c.get().radius.md)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .animation(motion::enter(motion::FAST))
                    .child(each(
                        move || row.with_item(|o| o.sizes.clone()),
                        |s: &EnvironmentSize| s.id.clone(),
                        move |srow: Row<EnvironmentSize, String>| {
                            let on = move || srow.with_item(|s| Some(s.id.clone())) == k.size_id();
                            let si = Interaction::new();
                            div()
                                .named("environment-size")
                                .role(Role::Button)
                                .interaction(si)
                                .focusable()
                                .unavailable(move || k.data.with(|p| p.disabled))
                                .aria_pressed(move || pressed(on()))
                                .aria_label(move || Some(srow.with_item(|s| format!("{}, {}", s.label, s.specs))))
                                .padding_x(10.0)
                                .height(26.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .radius(move || c.get().radius.sm)
                                .text_size(12.0)
                                .cursor(Cursor::Pointer)
                                .font_weight(move || if on() { 600 } else { 400 })
                                .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
                                .background(move || {
                                    if on() {
                                        Some(c.get().fill_active)
                                    } else {
                                        si.hovered().then(|| c.get().fill)
                                    }
                                })
                                .ring(move || si.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                .on_click(move |_| {
                                    if !k.data.with_untracked(|p| p.disabled) {
                                        k.size.set(gui::untrack(|| srow.with_item(|s| s.id.clone())));
                                    }
                                })
                                .on_key_down(move |ev| {
                                    if (ev.is(NamedKey::Enter) || ev.is(NamedKey::Space))
                                        && !k.data.with_untracked(|p| p.disabled)
                                    {
                                        k.size.set(gui::untrack(|| srow.with_item(|s| s.id.clone())));
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .child(text_bound(move || srow.with_item(|s| s.label.clone())))
                        },
                    ))
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_option_skips_offline_hosts_and_its_cost_follows_the_size() {
        let cloud = EnvironmentOption::new("cloud", EnvironmentKind::Cloud, "Cloud sandbox").sizes(vec![
            EnvironmentSize::new("2", "2 vCPU", "2 vCPU, 8 GB", 12),
            EnvironmentSize::new("4", "4 vCPU", "4 vCPU, 16 GB", 24),
        ]);
        let p = EnvironmentPickerProps::new(vec![
            EnvironmentOption::new("ssh", EnvironmentKind::Ssh, "build-02").status(EnvironmentStatus::Offline),
            cloud.clone(),
        ]);
        assert_eq!(p.chosen(Some("ssh")).map(|o| o.id.as_str()), Some("cloud"));
        assert_eq!(cloud.rate(Some("4")), 24);
        assert_eq!(cloud.rate(None), 12);
        assert_eq!(rate_words(0), "Free");
        assert_eq!(rate_words(24), "$0.24/h");
    }
}
