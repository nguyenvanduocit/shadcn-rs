//! Input OTP (`ui/input-otp`): a one-time code typed into a row of slots.
//!
//! As `vue-input-otp`, it is one control: the root takes focus and keys, and
//! each slot shows one character of the value. The slot the next character
//! goes to is active, and shows a blinking caret while empty. The root keeps
//! the code, its own (`default_value`) or the caller's (`model`, `v-model`).
//! The behaviour (fill order, a paste spread over the slots, the pattern)
//! is `primitives::input_otp`'s; this module draws it.

use crate::focus::StateLook;
use crate::form::{Prop, with_style_from};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Div, Icon, Model, div, icon};
use primitives::Availability;
pub use primitives::input_otp::OtpPattern;
use primitives::input_otp::{Otp, OtpConfig};
use std::marker::PhantomData;

/// Binds grouped code slots to a string with configurable length and character constraints.
#[derive(Clone)]
pub struct InputOtpRoot {
    value: Bind<String>,
    parts: Vec<crate::input_otp::CodePart<Otp>>,
    disabled: Prop<bool>,
    max_length: Prop<usize>,
    pattern: Prop<OtpPattern>,
    label: Prop<Option<primitives::label::Label>>,
}

/// Starts a one-time-code editor backed by a string.
#[must_use]
pub fn input_otp() -> InputOtpRoot {
    InputOtpRoot {
        value: Bind::default(),
        parts: Vec::new(),
        disabled: Prop::fixed(false),
        max_length: Prop::fixed(6),
        pattern: Prop::fixed(OtpPattern::Any),
        label: Prop::fixed(None),
    }
}

impl InputOtpRoot {
    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }
    /// Sets the initial value for locally managed state.
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value = self.value.with_default(value.into());
        self
    }
    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, f: impl Into<gui::Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
    /// Controls whether the user can interact with the control.
    pub fn disabled<K>(mut self, v: impl IntoValue<bool, K>) -> Self {
        self.disabled = Prop(v.into_value());
        self
    }
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, part: impl Into<crate::input_otp::CodePart<Otp>>) -> Self {
        self.parts.push(part.into());
        self
    }
    /// Limits the number of characters in the code.
    pub fn max_length<K>(mut self, v: impl IntoValue<usize, K>) -> Self {
        self.max_length = Prop(v.into_value());
        self
    }
    /// Restricts the characters accepted by the code input.
    pub fn pattern<K>(mut self, v: impl IntoValue<OtpPattern, K>) -> Self {
        self.pattern = Prop(v.into_value());
        self
    }
    /// Associates the input with its accessible label.
    pub fn label<M>(mut self, v: impl IntoValue<Option<primitives::label::Label>, M>) -> Self {
        self.label = Prop(v.into_value());
        self
    }
}

impl IntoElement for InputOtpRoot {
    fn into_element(self) -> gui::Element {
        gui::component::once::component(move || {
            let config = move || {
                OtpConfig::default()
                    .max_length(self.max_length.get())
                    .pattern(self.pattern.get())
                    .label(self.label.get())
                    .availability(Availability::from_disabled(self.disabled.get()))
            };
            let control = Otp::new(gui::component::once::use_model(self.value), gui::untracked(&config));
            gui::watch(config, move |v, _| control.set_config(*v));
            let root = gui::row(|lay| {
                for part in self.parts {
                    lay.hug(part.mount(|slot| otp_slot(control, slot)));
                }
            })
            .named("input-otp")
            .align_items(Align::Center)
            .gap(8.0)
            .with_interaction(|d, i| d.dim_disabled(i, 0.5).cursor_disabled(i));
            control.root(root.cursor(Cursor::Text))
        })
        .into_element()
    }
}

/// A description of one slot. Its control type keeps the two code-entry families distinct.
#[derive(Clone)]
pub struct CodeSlot<C> {
    pub(crate) root: Div,
    pub(crate) index: usize,
    invalid: Prop<bool>,
    control: PhantomData<C>,
}

impl<C> CodeSlot<C> {
    pub(crate) fn new(index: usize) -> Self {
        let theme = crate::use_theme();
        let design = crate::use_design();
        let look = crate::input::FieldLook::new();
        Self {
            index,
            invalid: Prop::fixed(false),
            control: PhantomData,
            root: div()
                .position(Position::Relative)
                .display(Display::Flex)
                .size(move || design.size().default_size)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .border_top(1.0)
                .border_bottom(1.0)
                .border_right(1.0)
                .text_size(move || theme.text(design.text().field).size)
                .line_height(move || theme.text(design.text().field).line_height)
                .shadow(move || theme.shadow(design.elevation().control))
                .background(move || look.fill(false, false)),
        }
    }

    /// Marks the input as invalid when the supplied value is true.
    pub fn invalid<M>(mut self, invalid: impl IntoValue<bool, M>) -> Self {
        self.invalid = Prop(invalid.into_value());
        self
    }

    pub(crate) fn display(
        self,
        active: impl Fn() -> bool + Copy + 'static,
        shown: impl Fn() -> Option<String> + 'static,
    ) -> Div {
        let shown = gui::Computed::new(shown);
        let t = crate::use_theme();
        let invalid = self.invalid;
        let border = invalid.clone();
        let edge = invalid.clone();
        let ring = invalid.clone();
        let look = crate::input::FieldLook::new();
        self.root
            .aria_invalid(invalid)
            .border_color(move || {
                let t = t.colors();
                if look.underline() {
                    gui::Color::TRANSPARENT
                } else if border.get() {
                    t.destructive
                } else if active() {
                    t.ring
                } else {
                    t.input
                }
            })
            .edge_bar(move || look.edge(active(), edge.get()))
            .ring(move || if active() { look.ring(true, ring.get()) } else { None })
            .child(gui::text_bound(move || shown.get().unwrap_or_default()))
            .child(fake_caret(move || shown.get().is_none() && active()))
    }
}

impl<C> Fluent for CodeSlot<C> {}
impl<C> Styled for CodeSlot<C> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

/// A strip of slots for one code-entry control.
#[derive(Clone)]
pub struct CodeGroup<C> {
    slots: Vec<CodeSlot<C>>,
    root: Div,
}

/// Collects indexed slots into an aligned visual group.
pub fn input_otp_group<C>(slots: impl IntoIterator<Item = CodeSlot<C>>) -> CodeGroup<C> {
    let design = crate::use_design();
    let look = crate::input::FieldLook::new();
    let slots: Vec<_> = slots.into_iter().collect();
    let flags: Vec<_> = slots.iter().map(|s| s.invalid.clone()).collect();
    CodeGroup {
        slots,
        root: div()
            .ring(move || look.ring(false, flags.iter().any(Prop::get)))
            .align_items(Align::Center)
            .gap(move || match design.otp().slots {
                crate::design::OtpSlots::Joined => 0.0,
                crate::design::OtpSlots::Separate { gap } => gap,
            }),
    }
}

impl<C> Fluent for CodeGroup<C> {}
impl<C> Styled for CodeGroup<C> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

/// A slot group or visual separator associated with one code-input type.
#[derive(Clone)]
pub enum CodePart<C> {
    /// A contiguous group of indexed code slots.
    Group(CodeGroup<C>),
    /// Places a visual divider between code slot groups.
    Separator(Div),
}
impl<C> From<CodeGroup<C>> for CodePart<C> {
    fn from(group: CodeGroup<C>) -> Self {
        Self::Group(group)
    }
}

impl<C> CodePart<C> {
    pub(crate) fn mount(self, slot: impl Fn(CodeSlot<C>) -> Div) -> Div {
        match self {
            Self::Separator(d) => d,
            Self::Group(group) => {
                let count = group.slots.len();
                let design = crate::use_design();
                let theme = crate::use_theme();
                let corner = move || theme.corner(design.corners().field);
                let row = gui::row(|lay| {
                    for (i, s) in group.slots.into_iter().enumerate() {
                        let s = s.border_left(move || {
                            if i == 0 || matches!(design.otp().slots, crate::design::OtpSlots::Separate { .. }) {
                                1.0
                            } else {
                                0.0
                            }
                        });
                        let s = if i == 0 { s.radius_left(corner) } else { s };
                        let s = if i.saturating_add(1) == count {
                            s.radius_right(corner)
                        } else {
                            s
                        };
                        lay.hug(slot(s));
                    }
                });
                with_style_from(row.named("input-otp-group"), group.root)
            }
        }
    }
}

/// Creates a visual cell for the character at the supplied code position.
pub fn input_otp_slot(index: usize) -> CodeSlot<Otp> {
    CodeSlot::new(index)
}

fn otp_slot(otp: Otp, slot: CodeSlot<Otp>) -> Div {
    let i = slot.index;
    slot.display(
        move || otp.focus().is_focused() && otp.is_next(i),
        move || {
            otp.char_at(i)
                .or_else(|| otp.is_next(i).then(|| otp.composing()).flatten())
        },
    )
    .named("input-otp-slot")
    .transition(Properties::ALL)
}
/// The blinking caret an empty slot shows while `active` holds
/// (`animate-caret-blink`) and the window has the keyboard focus, as a
/// text input's: none in an inactive window, so nothing is drawn for it,
/// and blinking afresh (until [`gui::Animation::caret_blink`] ends) when
/// the window has it again.
pub(crate) fn fake_caret(active: impl Fn() -> bool + 'static) -> Div {
    let t = crate::use_theme();
    div()
        .position(Position::Absolute)
        .inset(0.0)
        .display(move || {
            if active() && gui::interact::window_active() {
                Display::Flex
            } else {
                Display::None
            }
        })
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .pass_through()
        .child(
            div()
                .height(16.0)
                .width(1.0)
                .background(move || t.colors().foreground)
                .animation(gui::Animation::caret_blink()),
        )
}

/// The mark between two groups.
#[must_use]
pub fn input_otp_separator() -> CodePart<Otp> {
    let design = crate::use_design();
    CodePart::Separator(
        div()
            .named("input-otp-separator")
            .display(Display::Flex)
            .child(icon(Icon::Minus).size(move || design.otp().separator_glyph)),
    )
}
