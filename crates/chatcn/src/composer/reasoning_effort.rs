//! Reasoning effort: how hard the model thinks. [`reasoning_effort`] is a segmented Low, Medium, High radio group on
//! the inset fill, a raised indicator under the chosen option; [`think_toggle`] is the compact single toggle.
//!
//! The group is one Tab stop, on the chosen option. Arrows move and choose (flipped right to left), Home and End go
//! to the ends. Each option's description is read after its label. The indicator slides on a snappy, critically
//! damped curve over 300 ms when the pointer chooses; moved by a key it snaps, as it does under reduced motion.

use std::rc::Rc;

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, Toggled, Tracks, div, icon, text};

use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One option of the group.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EffortOption {
    /// The value chosen.
    pub value: String,
    /// Its label.
    pub label: String,
    /// Read after the label.
    pub description: Option<String>,
}

impl EffortOption {
    setters!(description: Option<String>);

    /// Option `value` labelled `label`.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
        }
    }

    /// Low, Medium and High, with what each means.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new("low", "Low").description(Some("Fastest answers".to_owned())),
            Self::new("medium", "Medium").description(Some("Balanced".to_owned())),
            Self::new("high", "High").description(Some("Thinks longest, for hard problems".to_owned())),
        ]
    }
}

/// The control's height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReasoningEffortSize {
    /// 28 px.
    Sm,
    /// 32 px.
    #[default]
    Md,
}

/// What the effort group shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct ReasoningEffortProps {
    /// The options, in order; Low, Medium, High by default.
    pub options: Vec<EffortOption>,
    /// 28 or 32 px.
    pub size: ReasoningEffortSize,
    /// The reasoning glyph before the segments.
    pub icon: bool,
    /// The group's name.
    pub label: String,
    /// Off, for models without reasoning (a value or a closure).
    pub disabled: Value<bool>,
}

impl Default for ReasoningEffortProps {
    fn default() -> Self {
        Self {
            options: EffortOption::defaults(),
            size: ReasoningEffortSize::default(),
            icon: false,
            label: "Reasoning effort".to_owned(),
            disabled: Value::Fixed(false),
        }
    }
}

impl ReasoningEffortProps {
    setters!(
        options: Vec<EffortOption>,
        size: ReasoningEffortSize,
        icon: bool,
        label: String,
    );

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }
}

/// A reasoning effort group being built.
#[must_use]
pub struct ReasoningEffort {
    props: ReasoningEffortProps,
    value: Bind<String>,
}

/// A segmented effort control; Medium until a value is given.
pub fn reasoning_effort(props: ReasoningEffortProps) -> ReasoningEffort {
    ReasoningEffort {
        props,
        value: Bind::default_value("medium".to_owned()),
    }
}

impl ReasoningEffort {
    /// The effort is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The effort is the caller's value (a closure or a value); a choice only calls `on_change`.
    pub fn value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.value = self.value.with_value(value);
        self
    }

    /// The effort starts as `value`, kept by the control.
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value = self.value.with_default(value.into());
        self
    }

    /// Hears every choice.
    pub fn on_change(mut self, f: impl Into<gui::Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

/// The reasoning glyph.
fn reasoning_glyph() -> Icon {
    Icon::Route
}

impl IntoElement for ReasoningEffort {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let value = once::use_model(value);
            // Moved by a key: the indicator snaps.
            let snap = Signal::new(false);
            let small = props.size == ReasoningEffortSize::Sm;
            let options = Rc::new(props.options.clone());
            let count = options.len().max(1);
            let handles: Rc<Vec<FocusHandle>> = Rc::new(options.iter().map(|_| FocusHandle::new()).collect());
            let index_of = {
                let options = options.clone();
                move || {
                    let v = value.get().unwrap_or_default();
                    options.iter().position(|o| o.value == v)
                }
            };
            let choose = {
                let (options, handles) = (options.clone(), handles.clone());
                Rc::new(move |i: usize, by_key: bool| {
                    if let Some(o) = options.get(i) {
                        snap.set(by_key);
                        value.set(o.value.clone());
                        if by_key && let Some(h) = handles.get(i) {
                            h.focus();
                        }
                    }
                })
            };
            let key_index = index_of.clone();
            let key_choose = choose.clone();
            let direction = ::primitives::direction::use_direction(None);
            let n = f32::from(u16::try_from(count).unwrap_or(u16::MAX));
            let off = props.disabled.clone();
            let faded = props.disabled.clone();
            let (h, radius_outer, radius_inner, text_size, pad) = if small {
                (28.0, 0, 1, 12.0, 10.0)
            } else {
                (32.0, 1, 2, 13.0, 12.0)
            };
            let radius = move |step: u8| {
                let r = c.get().radius;
                match step {
                    0 => r.xs,
                    1 => r.sm,
                    _ => r.md,
                }
            };
            let at = index_of.clone();
            let indicator = div()
                .named("reasoning-effort-indicator")
                .aria_hidden(true)
                .position(Position::Absolute)
                .top(2.0)
                .bottom(2.0)
                .left(2.0)
                .width(Length::Calc {
                    fraction: 1.0 / n,
                    px: -4.0 / n,
                })
                .radius(move || radius(radius_outer))
                .background(move || c.get().surface)
                .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Xs))
                .translate_x(move || {
                    let i = f32::from(u16::try_from(at().unwrap_or(0)).unwrap_or(0));
                    gui::Calc::fraction(if direction.get() == gui::Direction::Rtl { -i } else { i })
                })
                .transition(Properties::TRANSFORM)
                .duration_ms(move || if snap.get() || motion::reduced() { 0.0 } else { 300.0 })
                .ease(motion::EASE_OUT);
            let group = options.iter().enumerate().fold(
                div()
                    .named("reasoning-effort-group")
                    .role(Role::RadioGroup)
                    .aria_label(props.label.clone())
                    .position(Position::Relative)
                    .display(Display::Grid)
                    .grid_columns(Tracks::repeat(count, gui::Track::Fr(1.0)))
                    .height(h)
                    .padding(2.0)
                    .radius(move || radius(radius_inner))
                    .background(move || c.get().inset)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .opacity(move || if crate::read(&faded) { 0.5 } else { 1.0 })
                    // The pointer is back: the next choice slides again.
                    .on_hover(move |h| {
                        if h {
                            snap.set(false);
                        }
                    })
                    .on_key_down(move |ev| {
                        let Some(i) = gui::untrack(&key_index) else {
                            return false;
                        };
                        let last = count.saturating_sub(1);
                        let rtl = direction.get() == gui::Direction::Rtl;
                        let (back, forth) = if rtl {
                            (NamedKey::ArrowRight, NamedKey::ArrowLeft)
                        } else {
                            (NamedKey::ArrowLeft, NamedKey::ArrowRight)
                        };
                        let to = if ev.is(forth) || ev.is(NamedKey::ArrowDown) {
                            if i >= last { 0 } else { i.saturating_add(1) }
                        } else if ev.is(back) || ev.is(NamedKey::ArrowUp) {
                            i.checked_sub(1).unwrap_or(last)
                        } else if ev.is(NamedKey::Home) {
                            0
                        } else if ev.is(NamedKey::End) {
                            last
                        } else {
                            return false;
                        };
                        key_choose(to, true);
                        true
                    })
                    .child(indicator),
                |g, (i, o)| {
                    let chosen = {
                        let index_of = index_of.clone();
                        move || index_of() == Some(i)
                    };
                    let (lit, stop) = (chosen.clone(), chosen.clone());
                    let pick = choose.clone();
                    let off = off.clone();
                    let handle = handles.get(i).copied().unwrap_or_default();
                    g.child(
                        option(c, o, chosen, text_size, pad)
                            .track_focus(handle)
                            .tab_stop(stop)
                            .disabled(move || crate::read(&off))
                            .radius(move || radius(radius_outer))
                            .text_color(move || if lit() { c.get().fg } else { c.get().fg_subtle })
                            .on_click(move |_| pick(i, false)),
                    )
                },
            );
            div()
                .named("reasoning-effort")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .icon_size(16.0)
                .text_color(move || c.get().fg_subtle)
                .when(props.icon, |d| d.child(icon(reasoning_glyph()).aria_hidden(true)))
                .child(group)
        })
        .into_element()
    }
}

/// One option: a radio over the indicator.
fn option(c: ChatcnHandle, o: &EffortOption, chosen: impl Fn() -> bool + 'static, size: f32, pad: f32) -> gui::Div {
    let i = Interaction::new();
    div()
        .named("reasoning-effort-option")
        .interaction(i)
        .role(Role::RadioButton)
        .aria_label(o.label.clone())
        .when_some(o.description.clone(), |d, desc| d.aria_description(desc))
        .aria_checked(move || Some(if chosen() { Toggled::True } else { Toggled::False }))
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .padding_x(pad)
        .text_size(size)
        .font_weight(500)
        .cursor(Cursor::Pointer)
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .child(text(o.label.clone()))
}

/// What the Think toggle shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct ThinkToggleProps {
    /// Its label: Think, Think longer.
    pub label: String,
    /// Off (a value or a closure).
    pub disabled: Value<bool>,
}

impl Default for ThinkToggleProps {
    fn default() -> Self {
        Self {
            label: "Think".to_owned(),
            disabled: Value::Fixed(false),
        }
    }
}

impl ThinkToggleProps {
    setters!(label: String);

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }
}

/// A Think toggle being built.
#[must_use]
pub struct ThinkToggle {
    props: ThinkToggleProps,
    pressed: Bind<bool>,
}

/// The compact Think toggle; off until a value is given.
pub fn think_toggle(props: ThinkToggleProps) -> ThinkToggle {
    ThinkToggle {
        props,
        pressed: Bind::default_value(false),
    }
}

impl ThinkToggle {
    /// Pressed is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<bool>>) -> Self {
        self.pressed = self.pressed.with_model(model);
        self
    }

    /// Pressed is the caller's value (a closure or a value); a press only calls `on_change`.
    pub fn value<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.pressed = self.pressed.with_value(value);
        self
    }

    /// Pressed at first, kept by the toggle.
    pub fn default_value(mut self, pressed: bool) -> Self {
        self.pressed = self.pressed.with_default(pressed);
        self
    }

    /// Hears every press (`onPressedChange`).
    pub fn on_change(mut self, f: impl Into<gui::Callback<bool>>) -> Self {
        self.pressed = self.pressed.on_change(f);
        self
    }
}

impl IntoElement for ThinkToggle {
    fn into_element(self) -> Element {
        let Self { props, pressed } = self;
        once::component(move || {
            let c = use_chatcn();
            let pressed = once::use_model(pressed);
            let on = move || pressed.get().unwrap_or(false);
            let i = Interaction::new();
            let (off, faded) = (props.disabled.clone(), props.disabled.clone());
            let el = div()
                .named("think-toggle")
                .interaction(i)
                .focusable()
                .role(Role::Button)
                .aria_label(props.label.clone())
                .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
                .disabled(move || crate::read(&off))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .flex_shrink(0.0)
                .height(32.0)
                .padding_left(10.0)
                .padding_right(12.0)
                .radius(999.0)
                .border(1.0)
                .border_color(move || {
                    if on() {
                        c.get().border_strong
                    } else {
                        gui::Color::TRANSPARENT
                    }
                })
                .background(move || {
                    let t = c.get();
                    if on() {
                        Some(t.inset)
                    } else {
                        i.hovered().then_some(t.fill_hover)
                    }
                })
                .text_color(move || {
                    if on() || i.hovered() {
                        c.get().fg
                    } else {
                        c.get().fg_muted
                    }
                })
                .opacity(move || if crate::read(&faded) { 0.5 } else { 1.0 })
                .text_size(13.0)
                .font_weight(500)
                .icon_size(14.0)
                .cursor(Cursor::Pointer)
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| pressed.set(!gui::untrack(on)))
                .child(icon(reasoning_glyph()).aria_hidden(true))
                .child(text(props.label));
            motion::pressable(el, i, motion::PRESS_SCALE)
        })
        .into_element()
    }
}
