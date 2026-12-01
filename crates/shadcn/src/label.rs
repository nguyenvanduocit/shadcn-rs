//! Label (`ui/label`): the name of a form control.

use gui::prelude::*;
use gui::{Div, Styled, row, text};

use crate::focus::StateLook;

/// A label; `.disabled(true)` dims it beside a disabled control, as
/// `peer-disabled:opacity-50` and `group-data-[disabled=true]:opacity-50` do.
#[must_use]
pub fn label<M>(name: impl gui::value::IntoValue<String, M>) -> Div {
    let name = match name.into_value() {
        gui::value::Value::Fixed(s) => text(s),
        gui::value::Value::Bound(read) => gui::text_bound(move || read()),
    };
    row(|lay| {
        lay.hug(name);
    })
    .named("label")
    .role(gui::Role::Label)
    .with_interaction(|d, i| d.dim_disabled(i, 0.5).cursor_disabled(i))
    .align_items(Align::Center)
    .gap(8.0)
    .text_size(14.0)
    .line_height(20.0)
    .line_height(LineHeight::Relative(1.0))
    .font_weight(500)
}

/// The two ends of an accessible label association. Allocate once with the field.
#[derive(Clone, Copy, Debug)]
pub struct ControlLabel {
    label: gui::NodeRef,
    control: gui::NodeRef,
}

impl Default for ControlLabel {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlLabel {
    /// Creates paired node references for a label and its control.
    #[must_use]
    pub fn new() -> Self {
        Self {
            label: gui::NodeRef::new(),
            control: gui::NodeRef::new(),
        }
    }

    /// Associates the input with its accessible label.
    #[must_use]
    pub fn label(self, node: Div) -> Div {
        node.role(gui::Role::Label).node_ref(self.label).label_for(self.control)
    }

    /// Associates this node with the paired label for accessible naming.
    #[must_use]
    pub fn control<K>(self, node: gui::element::Node<K>) -> gui::element::Node<K> {
        node.node_ref(self.control).labelled_by(self.label)
    }
}
