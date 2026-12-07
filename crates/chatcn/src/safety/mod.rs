//! Safety: the elements of chatcn's Safety category, laid out as [`crate::composer`] is. Callers write
//! `chatcn::safety::risk_badge(...)`.
//!
//! A batch adds, per element, one private `mod <element>;` and one `pub use` naming its public items (no globs).

// The four setters of a value an element keeps or its caller keeps (`gui::Bind`), on an element builder whose
// field `$field` holds the `Bind`.
macro_rules! bind_setters {
    ($field:ident: $ty:ty, $model:ident, $value:ident, $default:ident, $change:ident) => {
        #[doc = concat!("The ", stringify!($field), " is the caller's, both ways.")]
        pub fn $model(mut self, model: impl Into<gui::Model<$ty>>) -> Self {
            self.$field = self.$field.with_model(model);
            self
        }

        #[doc = concat!("The ", stringify!($field), " is the caller's, shown as given; a change is only told.")]
        pub fn $value<M>(mut self, value: impl gui::value::IntoValue<$ty, M>) -> Self {
            self.$field = self.$field.with_value(value);
            self
        }

        #[doc = concat!("The ", stringify!($field), " starts at `value`, kept by the element.")]
        pub fn $default(mut self, value: $ty) -> Self {
            self.$field = self.$field.with_default(value);
            self
        }

        #[doc = concat!("Hears every change of the ", stringify!($field), ".")]
        pub fn $change(mut self, f: impl Fn($ty) + 'static) -> Self {
            self.$field = self.$field.on_change(gui::Callback::new(f));
            self
        }
    };
}

// In progress (CHATCN-B23, paused for BUILD-RAM): `cfg(any())` keeps these files out of every build, the unit-test
// build included, until each compiles; then its gate goes.
#[cfg(any())]
mod glyphs;
#[cfg(any())]
mod parts;
#[cfg(any())]
pub use parts::Reply;
#[cfg(any())]
mod risk_badge;
#[cfg(any())]
pub use risk_badge::{
    DRAIN_MS, RiskBadge, RiskBadgeProps, RiskBadgeVariant, RiskFactor, RiskGateLabels, RiskGateProps, RiskGateStatus,
    RiskLevel, RiskMeterProps, RiskSize, marker_at, risk_badge, risk_gate, risk_meter,
};
