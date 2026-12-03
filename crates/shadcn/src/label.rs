//! Label (`ui/label`): the name of a form control.

use gui::prelude::*;
use gui::{Div, Styled, row, text_bound};

use crate::design::{Case, DesignHandle, TextRole};
use crate::focus::StateLook;

/// A label; `.disabled(true)` dims it beside a disabled control, as
/// `peer-disabled:opacity-50` and `group-data-[disabled=true]:opacity-50` do.
#[must_use]
pub fn label<M>(name: impl gui::value::IntoValue<String, M>) -> Div {
    styled_label(name.into_value(), |design| design.text().label)
}

/// The label beside a checkbox, radio button or switch.
#[must_use]
pub fn inline_label<M>(name: impl gui::value::IntoValue<String, M>) -> Div {
    styled_label(name.into_value(), |design| design.label().inline)
}

fn styled_label(name: gui::value::Value<String>, select: fn(DesignHandle) -> TextRole) -> Div {
    let (theme, design) = (crate::use_theme(), crate::use_design());
    let name = crate::form::Prop(name);
    let role = move || select(design);
    let name = text_bound(move || match role().case {
        Case::AsWritten => name.get(),
        Case::Upper => name.get().to_uppercase(),
    });
    row(|lay| {
        lay.hug(name);
    })
    .named("label")
    .role(gui::Role::Label)
    .with_interaction(|d, i| d.dim_disabled(i, 0.5).cursor_disabled(i))
    .align_items(Align::Center)
    .gap(8.0)
    .provide_content(theme.bind_text(role))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_and_inline_labels_follow_their_own_roles() -> Result<(), gui::ScenarioError> {
        let name = gui::Signal::new(String::from("Updates"));
        let mut scene = gui::Scenario::measuring(
            move || {
                gui::div()
                    .child(label("Account"))
                    .child(inline_label(name))
                    .into_element()
            },
            240,
            100,
            1.0,
        )?;
        scene.settle()?;
        let mounted = gui::component::stats();
        scene.act("uppercase standalone labels", || {
            crate::use_design().update(|design| design.text.label.case = Case::Upper);
            name.set(String::from("News"));
        });
        scene.settle()?;
        scene.locate("ACCOUNT")?;
        scene.locate("News")?;
        assert_eq!(mounted, gui::component::stats());
        Ok(())
    }
}
