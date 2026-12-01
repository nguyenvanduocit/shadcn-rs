//! Scoped content for typed compound parts.

use gui::{Element, IntoElement};

/// Ordinary content inside a compound part. Only complete elements (including
/// component roots) satisfy this bound. Scoped part descriptions do not.
pub trait PartContent: IntoElement {}
impl<E: IntoElement> PartContent for E {}

pub(crate) type Brand<'s> = std::marker::PhantomData<fn(&'s ()) -> &'s ()>;

/// A child ready for its originating parent's slot.
#[must_use]
pub struct ScopedPart<'s, Parent> {
    node: Element,
    brand: Brand<'s>,
    parent: std::marker::PhantomData<Parent>,
}

impl<Parent> ScopedPart<'_, Parent> {
    pub(crate) fn new(node: impl IntoElement) -> Self {
        Self {
            node: node.into_element(),
            brand: Default::default(),
            parent: Default::default(),
        }
    }

    pub(crate) fn take(self) -> Element {
        self.node
    }
}
