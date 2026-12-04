//! Label (`ui/label`): the name of a form control.

use gui::prelude::*;
use gui::{Div, Styled, row, text_bound};

use crate::design::{DesignHandle, TextRole};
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
    let name = text_bound(move || name.get());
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
    use crate::design::Case;
    use crate::{BadgeVariant, ButtonSize, ButtonVariant, badge, button, card};
    use gui::style::TextCase;

    fn check_role_cases(scene: &gui::Scenario, ancestor: TextCase, roles: [TextCase; 3]) {
        let actual = ["Sibling", "Button", "Badge", "Label", "Reset", "Title"].map(|source| {
            scene.last().nodes.iter().find_map(|node| match &node.content {
                gui::layout::Content::Text { content, text, .. } if content.as_ref() == source => Some(text.case),
                _ => None,
            })
        });
        let [button, badge, label] = roles;
        assert_eq!(
            actual,
            [ancestor, button, badge, label, TextCase::None, TextCase::None].map(Some)
        );
    }

    #[test]
    fn ordinary_roles_inherit_and_explicit_case_resets_survive() -> Result<(), gui::ScenarioError> {
        let parent = gui::Signal::new(TextCase::Upper);
        let mut scene = gui::Scenario::measuring(
            move || {
                gui::div()
                    .text_case(move || parent.get())
                    .child(gui::text("Sibling"))
                    .child(button(ButtonVariant::Default, ButtonSize::Default).child(gui::text("Button")))
                    .child(
                        badge(BadgeVariant::Default)
                            .child(gui::text("Badge"))
                            .child(gui::text("Reset").text_case(TextCase::None)),
                    )
                    .child(label("Label"))
                    .child(card(|c| {
                        c.header(|h| h.title_text(gui::text("Title").text_case(TextCase::None)))
                    }))
                    .into_element()
            },
            320,
            200,
            1.0,
        )?;
        scene.settle()?;
        check_role_cases(&scene, TextCase::Upper, [TextCase::Upper; 3]);
        let mounted = gui::component::stats();
        let switches = [(TextCase::Lower, [true; 3]), (TextCase::Lower, [false; 3])];
        let generated = gui::testing::seeds(16, &[]).into_iter().map(|seed| {
            let mut rng = gui::testing::Rng::new(seed);
            let ancestor = match rng.index(4) {
                0 => TextCase::Upper,
                1 => TextCase::Lower,
                2 => TextCase::Capitalize,
                _ => TextCase::None,
            };
            (ancestor, std::array::from_fn(|_| rng.chance(0.5)))
        });
        for (ancestor, upper) in switches.into_iter().chain(generated) {
            let [button, badge, label] = upper.map(|on| if on { Case::Upper } else { Case::AsWritten });
            scene.act("change role case", || {
                parent.set(ancestor);
                crate::use_design().update(|d| {
                    d.text.control.default_size.case = button;
                    d.parts.badge.text.case = badge;
                    d.text.label.case = label;
                    d.parts.card.title.case = label;
                });
            });
            scene.settle()?;
            check_role_cases(
                &scene,
                ancestor,
                upper.map(|on| if on { TextCase::Upper } else { ancestor }),
            );
        }
        assert_eq!(gui::component::stats(), mounted);
        Ok(())
    }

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
            crate::use_design().update(|design| design.text.label.case = crate::design::Case::Upper);
            name.set(String::from("News"));
        });
        scene.settle()?;
        scene.locate("Account")?;
        scene.locate("News")?;
        assert_eq!(mounted, gui::component::stats());
        Ok(())
    }
}
