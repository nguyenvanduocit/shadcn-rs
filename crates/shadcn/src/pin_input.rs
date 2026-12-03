//! Pin input (`ui/pin-input`): a code typed one character per box.
//!
//! As reka-ui's, each slot is its own control: typing fills the focused slot
//! and moves on, Backspace clears it or, when it is empty, steps back and
//! clears the one before; a paste spreads over the slots. As shadcn-vue's,
//! the slots fill in order (`otp`, on by default). Slots look like the OTP
//! input's and join the same way, so groups are [`crate::input_otp_group`].
//! The root keeps the characters, its own (`default_value`) or the caller's
//! (`model`, `v-model`). The behaviour is `primitives::pin_input`'s; this
//! module draws it.

use crate::focus::StateLook;
use crate::form::Prop;
use crate::input_otp::{CodePart, CodeSlot};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Div, FocusHandle, Icon, Model, div, icon};
pub use primitives::pin_input::PinKind;
use primitives::pin_input::{PinConfig, PinInput};
use primitives::{Availability, use_direction};

/// Binds the PIN slots to a sequence of optional characters and configures masking.
#[derive(Clone)]
pub struct PinInputRoot {
    value: Bind<Vec<Option<String>>>,
    parts: Vec<crate::input_otp::CodePart<PinInput>>,
    disabled: Prop<bool>,
    kind: Prop<PinKind>,
    otp: Prop<bool>,
    mask: Prop<bool>,
}

/// Starts a PIN editor whose value records each slot separately.
#[must_use]
pub fn pin_input() -> PinInputRoot {
    PinInputRoot {
        value: Bind::default(),
        parts: Vec::new(),
        disabled: Prop::fixed(false),
        kind: Prop::fixed(PinConfig::default().kind),
        otp: Prop::fixed(true),
        mask: Prop::fixed(false),
    }
}

impl PinInputRoot {
    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, model: impl Into<Model<Vec<Option<String>>>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }
    /// Sets the initial value for locally managed state.
    pub fn default_value(mut self, value: Vec<Option<String>>) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, f: impl Into<gui::Callback<Vec<Option<String>>>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
    /// Controls whether the user can interact with the control.
    pub fn disabled<K>(mut self, v: impl IntoValue<bool, K>) -> Self {
        self.disabled = Prop(v.into_value());
        self
    }
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, part: impl Into<crate::input_otp::CodePart<PinInput>>) -> Self {
        self.parts.push(part.into());
        self
    }
    /// Selects which input characters the slots accept.
    pub fn kind<K>(mut self, v: impl IntoValue<PinKind, K>) -> Self {
        self.kind = Prop(v.into_value());
        self
    }
    /// Enables one-time-code input semantics.
    pub fn otp<K>(mut self, v: impl IntoValue<bool, K>) -> Self {
        self.otp = Prop(v.into_value());
        self
    }
    /// Controls whether entered characters are obscured.
    pub fn mask<K>(mut self, v: impl IntoValue<bool, K>) -> Self {
        self.mask = Prop(v.into_value());
        self
    }
}

impl IntoElement for PinInputRoot {
    fn into_element(self) -> gui::Element {
        gui::component::once::component(move || {
            let config = move || {
                PinConfig::default()
                    .kind(self.kind.get())
                    .otp(self.otp.get())
                    .mask(self.mask.get())
                    .availability(Availability::from_disabled(self.disabled.get()))
            };
            let control = PinInput::new(
                gui::component::once::use_model(self.value),
                gui::untracked(&config),
                use_direction(None),
            );
            gui::watch(config, move |v, _| control.set_config(*v));
            let root = gui::row(|lay| {
                for part in self.parts {
                    lay.hug(part.mount(|slot| pin_slot(control, slot)));
                }
            })
            .named("pin-input")
            .align_items(Align::Center)
            .gap(8.0)
            .with_interaction(|d, i| d.dim_disabled(i, 0.5).cursor_disabled(i));
            root.disabled(move || control.config().availability == Availability::Disabled)
        })
        .into_element()
    }
}

/// Creates a PIN cell bound to one position in the input model.
pub fn pin_input_slot(index: usize) -> CodeSlot<PinInput> {
    // The base PIN slot declares h-9 w-9, text-sm and shadow-xs directly.
    let theme = crate::use_theme();
    CodeSlot::new(index)
        .size(36.0)
        .text_size(14.0)
        .line_height(20.0)
        .shadow(move || theme.shadow(crate::theme::ShadowStep::Xs))
}

fn pin_slot(pin: PinInput, slot: CodeSlot<PinInput>) -> Div {
    let focus = FocusHandle::new();
    let i = slot.index;
    let root = slot
        .display(
            move || focus.is_focused(),
            move || {
                pin.composing_at(i).or_else(|| {
                    pin.char_at(i)
                        .map(|c| if pin.config().mask { "•".to_owned() } else { c })
                })
            },
        )
        .named("pin-input-slot")
        .transition(Properties::ALL)
        .text_align(TextAlign::Center)
        .cursor(Cursor::Text);
    pin.slot_bound(root, i, focus, move || pin.config().availability)
}

/// Places a minus glyph between adjacent PIN slot groups.
pub fn pin_input_separator() -> CodePart<PinInput> {
    CodePart::Separator(div().named("pin-input-separator").child(icon(Icon::Minus).size(24.0)))
}
