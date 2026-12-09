//! Typed container slots and layout statistics. The testing feature also exposes the retained layout engine.

use super::STACK;

#[path = "mod.rs"]
mod retained;

#[cfg(any(test, feature = "testing"))]
pub use retained::*;

/// The layout ops a pass recorded, for the field profile (FIELD-ATTR).
pub(crate) use retained::attr;

#[cfg(not(any(test, feature = "testing")))]
pub(crate) use retained::*;

#[cfg(not(any(test, feature = "testing")))]
pub use retained::{Asks, Stats};

#[cfg(not(any(test, feature = "testing")))]
pub use typed::{Align, Anchor, Child, Edge, Lay, LineKind, MAX_WEIGHT, Offset, Place, Slot, SlotMut, weight};

/// Slot parameters and container kinds used by typed layout builders.
#[cfg(not(any(test, feature = "testing")))]
pub mod typed {
    pub use super::retained::typed::{
        Align, Anchor, Child, Column, Edge, Lay, LineKind, MAX_WEIGHT, Offset, Place, Row, Slot, SlotMut, Stack, weight,
    };
}
