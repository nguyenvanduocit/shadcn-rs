//! Parent-owned builders for styled compound components.

use crate::part::Brand;

use gui::Div;
use gui::prelude::*;

/// A container handed to a builder by its parent. Returning the container
/// installs it in that parent, with its layout, children and bindings intact.
#[must_use]
pub struct Parts<'scope, Kind> {
    node: Div,
    pub(crate) kind: Kind,
    brand: Brand<'scope>,
}

/// A part that accepts ordinary content.
#[non_exhaustive]
pub struct Content;

pub(crate) fn build<K>(node: Div, kind: K, f: impl for<'s> FnOnce(Parts<'s, K>) -> Parts<'s, K>) -> Div {
    f(Parts {
        node,
        kind,
        brand: Default::default(),
    })
    .node
}

impl<K> Parts<'_, K> {
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.node = self.node.child(child);
        self
    }

    /// Appends the supplied children in iterator order.
    pub fn children<E: IntoElement>(mut self, children: impl IntoIterator<Item = E>) -> Self {
        self.node = self.node.children(children);
        self
    }

    /// Sets the node name used by inspection and test queries.
    pub fn named(mut self, name: &'static str) -> Self {
        self.node = self.node.named(name);
        self
    }

    /// Attaches a click handler to the underlying node.
    pub fn on_click(mut self, handler: impl Fn(&gui::ClickEvent) + 'static) -> Self {
        self.node = self.node.on_click(handler);
        self
    }
}

impl<K> Fluent for Parts<'_, K> {}

impl<K> Styled for Parts<'_, K> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.node.style_and_bindings()
    }

    fn node_interaction(&self) -> Option<gui::Interaction> {
        self.node.node_interaction()
    }
}
