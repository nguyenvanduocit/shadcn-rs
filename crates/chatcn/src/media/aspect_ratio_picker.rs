//! Choose a preset ratio or edit snapped custom pixel dimensions.
use super::{
    image_generation::focus_item,
    image_loader::{MediaRatio, column, row},
};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, each, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, FocusHandle, Model, NamedKey, Registry, Role, Side, SideAlign, Signal, TextField};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::collections::BTreeSet;

/// An available aspect ratio.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AspectRatioOption {
    /// Ratio string, for example 16:9.
    pub value: String,
    /// Optional short tile label.
    pub label: Option<String>,
    /// Descriptive name announced with the ratio.
    pub name: Option<String>,
    /// Whether this ratio is unavailable.
    pub disabled: bool,
}
impl From<&str> for AspectRatioOption {
    fn from(value: &str) -> Self {
        Self {
            value: value.to_owned(),
            ..Default::default()
        }
    }
}

fn defaults() -> Vec<AspectRatioOption> {
    [
        ("1:1", "square"),
        ("4:5", "portrait"),
        ("3:2", "photo"),
        ("4:3", "standard"),
        ("16:9", "widescreen"),
        ("9:16", "vertical"),
        ("21:9", "ultrawide"),
    ]
    .into_iter()
    .map(|(value, name)| AspectRatioOption {
        value: value.to_owned(),
        name: Some(name.to_owned()),
        ..Default::default()
    })
    .collect()
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AspectRatioLayout {
    /// Inline.
    #[default]
    Inline,
    /// Popover.
    Popover,
}
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct AspectRatioPickerProps {
    /// Value.
    pub value: Bind<String>,
    /// Options.
    pub options: Value<Vec<AspectRatioOption>>,
    /// Allow custom.
    pub allow_custom: Value<bool>,
    /// Min.
    pub min: Value<u32>,
    /// Max.
    pub max: Value<u32>,
    /// Step.
    pub step: Value<u32>,
    /// Default custom.
    pub default_custom: String,
    /// Layout.
    pub layout: Value<AspectRatioLayout>,
    /// Disabled.
    pub disabled: Value<bool>,
    /// Label.
    pub label: Value<String>,
    /// Open.
    pub open: Bind<bool>,
    /// Side.
    pub side: Side,
    /// Align.
    pub align: SideAlign,
}
impl Default for AspectRatioPickerProps {
    fn default() -> Self {
        Self {
            value: Bind::default_value("1:1".into()),
            options: Value::Fixed(defaults()),
            allow_custom: Value::Fixed(true),
            min: Value::Fixed(256),
            max: Value::Fixed(4096),
            step: Value::Fixed(8),
            default_custom: "1536:1024".into(),
            layout: Value::Fixed(AspectRatioLayout::Inline),
            disabled: Value::Fixed(false),
            label: Value::Fixed("Aspect ratio".to_owned()),
            open: Bind::default(),
            side: Side::Bottom,
            align: SideAlign::Start,
        }
    }
}
impl AspectRatioPickerProps {
    setters!(value: Bind<String>, default_custom: String, open: Bind<bool>, side: Side, align: SideAlign);
    /// Bind options to a value or getter.
    #[must_use]
    pub fn options<M>(mut self, value: impl IntoValue<Vec<AspectRatioOption>, M>) -> Self {
        self.options = value.into_value();
        self
    }

    /// Bind allow custom to a value or getter.
    #[must_use]
    pub fn allow_custom<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.allow_custom = value.into_value();
        self
    }

    /// Bind min to a value or getter.
    #[must_use]
    pub fn min<M>(mut self, value: impl IntoValue<u32, M>) -> Self {
        self.min = value.into_value();
        self
    }

    /// Bind max to a value or getter.
    #[must_use]
    pub fn max<M>(mut self, value: impl IntoValue<u32, M>) -> Self {
        self.max = value.into_value();
        self
    }

    /// Bind step to a value or getter.
    #[must_use]
    pub fn step<M>(mut self, value: impl IntoValue<u32, M>) -> Self {
        self.step = value.into_value();
        self
    }

    /// Bind layout to a value or getter.
    #[must_use]
    pub fn layout<M>(mut self, value: impl IntoValue<AspectRatioLayout, M>) -> Self {
        self.layout = value.into_value();
        self
    }

    /// Bind disabled to a value or getter.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }

    /// Bind label to a value or getter.
    #[must_use]
    pub fn label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.label = value.into_value();
        self
    }
}
impl AspectRatioPickerProps {
    /// Initial value when locally owned.
    pub fn default_value(mut self, value: String) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Observe value changes.
    pub fn on_value_change(mut self, action: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(action);
        self
    }
}
impl AspectRatioPickerProps {
    /// Initial open when locally owned.
    pub fn default_open(mut self, value: bool) -> Self {
        self.open = self.open.with_default(value);
        self
    }
    /// Observe open changes.
    pub fn on_open_change(mut self, action: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(action);
        self
    }
}

fn bounds(p: &AspectRatioPickerProps) -> (u32, u32, u32) {
    let min = read(&p.min).max(1);
    let max = read(&p.max).max(min);
    (min, max, read(&p.step).max(1))
}
fn snap(n: u32, p: &AspectRatioPickerProps) -> u32 {
    let (min, max, step) = bounds(p);
    let n = n.clamp(min, max);
    let lower = n / step * step;
    let upper = lower.saturating_add(step);
    match (lower >= min, upper <= max) {
        (true, true) => {
            if n - lower < upper - n {
                lower
            } else {
                upper
            }
        }
        (true, false) => lower,
        (false, true) => upper,
        (false, false) => n,
    }
}
fn pair(value: &str) -> Option<(u32, u32)> {
    if let MediaRatio::Size(w, h) = MediaRatio::parse(value)? {
        Some((w, h))
    } else {
        None
    }
}
fn option_key(option: &AspectRatioOption) -> String {
    format!("preset:{}", option.value)
}
fn options(p: &AspectRatioPickerProps) -> Vec<AspectRatioOption> {
    let mut ids = BTreeSet::new();
    read(&p.options)
        .into_iter()
        .filter(|option| pair(&option.value).is_some() && ids.insert(option.value.clone()))
        .collect()
}

#[derive(Clone, Copy)]
enum AxisIndex {
    Width,
    Height,
}
impl AxisIndex {
    fn name(self) -> &'static str {
        match self {
            Self::Width => "Width",
            Self::Height => "Height",
        }
    }
    fn read(self, pair: (u32, u32)) -> u32 {
        match self {
            Self::Width => pair.0,
            Self::Height => pair.1,
        }
    }
}
fn size_field(
    axis: AxisIndex,
    p: AspectRatioPickerProps,
    size: Computed<(u32, u32)>,
    change: impl Fn(AxisIndex, u32) + Clone + 'static,
) -> impl IntoElement {
    component(move || {
        let c = use_chatcn();
        let field = TextField::new("");
        let interaction = Interaction::new();
        let latest = move || axis.read(size.get());
        let write = change.clone();
        let bounds_policy = p.clone();
        let commit = move || {
            if read(&bounds_policy.disabled) {
                return false;
            }
            let Ok(n) = field.text().trim().parse::<u32>() else {
                return false;
            };
            let n = snap(n, &bounds_policy);
            field.set_text(n.to_string());
            write(axis, n);
            true
        };
        gui::on_mounted(move || field.set_text(latest().to_string()));
        let _size = gui::watch(latest, move |value, _| {
            if !interaction.focused() {
                field.set_text(value.to_string());
            }
        });
        let blur = commit.clone();
        let _blur = gui::watch(
            move || interaction.focused(),
            move |focused, _| {
                if !focused {
                    blur();
                }
            },
        );
        let key_policy = p.clone();
        let invalid_policy = p.clone();
        let validity = move || {
            let (min, max, _) = bounds(&invalid_policy);
            !field
                .text()
                .trim()
                .parse::<u32>()
                .is_ok_and(|n| (min..=max).contains(&n))
        };
        let invalid_border = validity.clone();
        let name = axis.name();
        column(3.0).child(text(name).text_size(12.0)).child(
            gui::text_input(&field)
                .named(match axis {
                    AxisIndex::Width => "aspect-ratio-width",
                    AxisIndex::Height => "aspect-ratio-height",
                })
                .interaction(interaction)
                .width(84.0)
                .padding(6.0)
                .border(1.0)
                .border_color(move || {
                    if invalid_border() {
                        c.get().status.red.fg
                    } else {
                        c.get().border
                    }
                })
                .radius(move || c.get().radius.md)
                .aria_label(Some(format!("{name} in pixels")))
                .aria_invalid(validity)
                .disabled(move || read(&p.disabled))
                .on_key_down(move |ev| {
                    if read(&key_policy.disabled) || field.edit.with_untracked(|e| e.preedit().is_some()) {
                        return false;
                    }
                    if ev.is(NamedKey::Enter) {
                        commit();
                        return true;
                    }
                    let (_, _, step) = bounds(&key_policy);
                    let old = field.text().trim().parse().unwrap_or_else(|_| latest());
                    let next = if ev.is(NamedKey::ArrowUp) {
                        old.saturating_add(step)
                    } else if ev.is(NamedKey::ArrowDown) {
                        old.saturating_sub(step)
                    } else {
                        return false;
                    };
                    let next = snap(next, &key_policy);
                    field.set_text(next.to_string());
                    change(axis, next);
                    true
                }),
        )
    })
}

/// Build an inline or anchored aspect-ratio chooser.
pub fn aspect_ratio_picker(p: AspectRatioPickerProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let model = use_model(p.value.clone());
        let open = use_model(p.open.clone());
        let popup = Signal::new(false);
        gui::on_mounted(move || popup.set(open.get_untracked().unwrap_or_default()));
        let _open = gui::watch(move || open.get(), move |v, _| popup.set(v.unwrap_or_default()));
        let remembered = Signal::new(pair(&p.default_custom).unwrap_or((1536, 1024)));
        let lock = Signal::new(None::<(u32, u32)>);
        let raw = p.clone();
        let opts = Computed::new(move || options(&raw));
        let value = move || model.get().unwrap_or_else(|| "1:1".into());
        let active = Computed::new(move || {
            let current = value();
            opts.with(|v| v.iter().find(|o| o.value == current).map(option_key))
        });
        let policy = p.clone();
        let allows_custom = Computed::new(move || read(&policy.allow_custom) && active.get().is_none());
        let custom = move || allows_custom.get();
        let custom_size = Computed::new(move || {
            if custom() {
                pair(&value()).unwrap_or_else(|| remembered.get())
            } else {
                remembered.get()
            }
        });
        let honor = p.clone();
        let set_size = move |axis: AxisIndex, n: u32| {
            if read(&honor.disabled) {
                return;
            }
            let old = custom_size.get_untracked();
            let locked = lock.get_untracked();
            let result = match axis {
                AxisIndex::Width => (n, locked.map_or(old.1, |(w, h)| scale_dimension(n, h, w, &honor))),
                AxisIndex::Height => (locked.map_or(old.0, |(w, h)| scale_dimension(n, w, h, &honor)), n),
            };
            remembered.set(result);
            model.set(format!("{}:{}", result.0, result.1));
        };
        let pick_props = p.clone();
        let pick = move |id: &str, close: bool| {
            if read(&pick_props.disabled) {
                return;
            }
            if id == "custom" {
                if read(&pick_props.allow_custom) {
                    let (w, h) = remembered.get_untracked();
                    model.set(format!("{}:{}", snap(w, &pick_props), snap(h, &pick_props)));
                }
            } else if let Some(option) =
                opts.with_untracked(|v| v.iter().find(|o| option_key(o) == id && !o.disabled).cloned())
            {
                model.set(option.value);
                if close {
                    open.set(false);
                    popup.set(open.get_untracked().unwrap_or_default());
                }
            }
        };
        let direction = primitives::use_direction(None);
        let layout = p.layout.clone();
        let container = p.clone();
        let foci = Registry::<(String, FocusHandle)>::new();
        let focus = Signal::new(None::<String>);
        div().named("aspect-ratio-picker").child(dynamic_view(
            move || read(&layout),
            move |&layout| {
                let p = container.clone();
                let (captions, blocked, key_props, custom_props, draw, select_custom) = (
                    p.label.clone(),
                    p.disabled.clone(),
                    p.clone(),
                    p.clone(),
                    p.clone(),
                    p.clone(),
                );
                let row_size = if layout == AspectRatioLayout::Popover { 3 } else { 1 };
                let choices = move || {
                    let mut enabled =
                        opts.with(|v| v.iter().filter(|o| !o.disabled).map(option_key).collect::<Vec<_>>());
                    if read(&key_props.allow_custom) {
                        enabled.push("custom".into());
                    }
                    enabled
                };
                let roving = choices.clone();
                let current = move || {
                    let keys = roving();
                    focus
                        .get()
                        .filter(|id| keys.contains(id))
                        .or_else(|| active.get().filter(|id| keys.contains(id)))
                        .or_else(|| custom().then_some("custom".into()).filter(|id| keys.contains(id)))
                        .or_else(|| keys.first().cloned())
                };
                let current_custom = current.clone();
                let current_keys = current.clone();
                let locked = p.disabled.clone();
                let custom_disabled = p.disabled.clone();
                let tile_pick = pick.clone();
                let key_pick = pick.clone();
                let choose_custom = pick.clone();
                let set_size = set_size.clone();
                let marker = c;
                let panel = column(8.0)
                    .width(if layout == AspectRatioLayout::Popover {
                        px(296.0)
                    } else {
                        pct(100.0)
                    })
                    .child(
                        row(4.0)
                            .named("aspect-ratio-options")
                            .flex_wrap(layout == AspectRatioLayout::Popover)
                            .overflow_x(Overflow::Scroll)
                            .padding(2.0)
                            .radius(move || c.get().radius.md)
                            .background(move || Some(c.get().inset))
                            .role(Role::RadioGroup)
                            .aria_label(move || Some(read(&captions)))
                            .on_key_down(move |e| {
                                if read(&locked) {
                                    return false;
                                }
                                let items = choices();
                                let n = items.len();
                                if n == 0 {
                                    return false;
                                }
                                let at = current_keys()
                                    .and_then(|id| items.iter().position(|k| *k == id))
                                    .unwrap_or_default();
                                let backwards = e.is(NamedKey::ArrowLeft) == (direction.get() == Direction::Ltr);
                                let next = if e.is(NamedKey::ArrowLeft) || e.is(NamedKey::ArrowRight) {
                                    if backwards { (at + n - 1) % n } else { (at + 1) % n }
                                } else if e.is(NamedKey::ArrowUp) {
                                    at.saturating_sub(row_size)
                                } else if e.is(NamedKey::ArrowDown) {
                                    (at + row_size).min(n - 1)
                                } else if e.is(NamedKey::Home) {
                                    0
                                } else if e.is(NamedKey::End) {
                                    n - 1
                                } else if e.is(NamedKey::Enter) {
                                    if let Some(id) = items.get(at) {
                                        key_pick(id, layout == AspectRatioLayout::Popover);
                                    }
                                    return true;
                                } else {
                                    return false;
                                };
                                if let Some(id) = items.get(next) {
                                    focus.set(Some(id.clone()));
                                    key_pick(id, false);
                                    focus_item(foci, id);
                                }
                                true
                            })
                            .child(each(
                                move || opts.get(),
                                option_key,
                                move |option| {
                                    let handle = FocusHandle::new();
                                    foci.register((option.key(), handle));
                                    let (di, roving, pick) =
                                        (draw.disabled.clone(), current.clone(), tile_pick.clone());
                                    let selected = move || active.get().as_ref() == Some(&option.key());
                                    button(
                                        move || {
                                            if selected() {
                                                ButtonVariant::Secondary
                                            } else {
                                                ButtonVariant::Ghost
                                            }
                                        },
                                        ButtonSize::Sm,
                                    )
                                    .into_div()
                                    .named("aspect-ratio-option")
                                    .width(if layout == AspectRatioLayout::Popover {
                                        px(88.0)
                                    } else {
                                        Length::Auto
                                    })
                                    .hit_slop(6.0)
                                    .role(Role::RadioButton)
                                    .track_focus(handle)
                                    .disabled(move || read(&di) || option.with_item(|p| p.disabled))
                                    .tab_stop(move || roving().as_ref() == Some(&option.key()))
                                    .aria_checked(move || Some(gui::Toggled::from(selected())))
                                    .aria_label(move || {
                                        Some(option.with_item(|p| {
                                            p.name
                                                .as_ref()
                                                .map_or_else(|| p.value.clone(), |name| format!("{}, {name}", p.value))
                                        }))
                                    })
                                    .child(
                                        div()
                                            .height(12.0)
                                            .width(move || {
                                                option
                                                    .with_item(|o| {
                                                        MediaRatio::parse(&o.value).unwrap_or_default().value() * 12.0
                                                    })
                                                    .clamp(5.0, 24.0)
                                            })
                                            .border(1.0)
                                            .border_color(move || marker.get().fg_muted)
                                            .radius(2.0)
                                            .aria_hidden(true)
                                            .pass_through(),
                                    )
                                    .child(text_bound(move || {
                                        option.with_item(|o| o.label.clone().unwrap_or_else(|| o.value.clone()))
                                    }))
                                    .on_click(move |_| {
                                        let id = option.key();
                                        focus.set(Some(id.clone()));
                                        pick(&id, layout == AspectRatioLayout::Popover);
                                    })
                                },
                            ))
                            .child(show(
                                move || read(&custom_props.allow_custom),
                                move || {
                                    let handle = FocusHandle::new();
                                    foci.register(("custom".to_owned(), handle));
                                    let (p, pick, roving) =
                                        (select_custom.clone(), choose_custom.clone(), current_custom.clone());
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .into_div()
                                        .named("aspect-ratio-custom")
                                        .role(Role::RadioButton)
                                        .track_focus(handle)
                                        .hit_slop(6.0)
                                        .tab_stop(move || roving().as_deref() == Some("custom"))
                                        .aria_checked(move || Some(gui::Toggled::from(custom())))
                                        .disabled(move || read(&p.disabled))
                                        .child(text("Custom"))
                                        .on_click(move |_| {
                                            focus.set(Some("custom".into()));
                                            pick("custom", false);
                                        })
                                },
                            )),
                    )
                    .child(show(custom, move || {
                        let (a, b, change_a, change_b) = (p.clone(), p.clone(), set_size.clone(), set_size.clone());
                        let limits = p.clone();
                        let disabled = custom_disabled.clone();
                        row(8.0)
                            .named("aspect-ratio-custom-fields")
                            .child(size_field(AxisIndex::Width, a, custom_size, change_a))
                            .child(size_field(AxisIndex::Height, b, custom_size, change_b))
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("aspect-ratio-lock")
                                    .disabled(move || read(&disabled))
                                    .into_div()
                                    .aria_pressed(move || Some(gui::Toggled::from(lock.get().is_some())))
                                    .child(text_bound(move || {
                                        if lock.get().is_some() {
                                            "Unlock proportions"
                                        } else {
                                            "Lock proportions"
                                        }
                                        .to_owned()
                                    }))
                                    .on_click(move |_| {
                                        lock.set(if lock.get_untracked().is_some() {
                                            None
                                        } else {
                                            Some(custom_size.get_untracked())
                                        })
                                    }),
                            )
                            .child(
                                text_bound(move || {
                                    let (min, max, step) = bounds(&limits);
                                    format!("{min}–{max} px · step {step}")
                                })
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                            )
                    }));
                if layout == AspectRatioLayout::Popover {
                    let trigger = button(ButtonVariant::Outline, ButtonSize::Sm)
                        .into_div()
                        .named("aspect-ratio-trigger")
                        .disabled(move || read(&blocked))
                        .hit_slop(6.0)
                        .child(text_bound(value));
                    crate::primitives::popover::popover(trigger, move |slot| {
                        slot.side(container.side).align(container.align).child(panel)
                    })
                    .open(Model::bind(popup).on_change(move |next| {
                        open.set(next);
                        popup.set(open.get_untracked().unwrap_or_default());
                    }))
                    .into_element()
                } else {
                    panel.into_element()
                }
            },
        ))
    })
    .into_element()
}
fn scale_dimension(current: u32, numerator: u32, denominator: u32, p: &AspectRatioPickerProps) -> u32 {
    let divisor = u64::from(denominator.max(1));
    let value = (u64::from(current) * u64::from(numerator)).saturating_add(divisor / 2) / divisor;
    snap(u32::try_from(value).unwrap_or(u32::MAX), p)
}
