//! A confirmation dialog that focuses Cancel and requires an explicit answer.
use crate::base_parts::Parts;
use crate::button::{Button, ButtonSize, ButtonVariant, button};
use crate::dialog::{
    Modal, ModalFooter, ModalLook, ModalPanel, ModalRoot, ModalTitle, PanelStyle, Veto, centred_scroller,
    centred_surface, dialog_footer, dialog_header, modal_root,
};
use gui::prelude::*;
use gui::{Bind, FocusHandle};
use primitives::alert_dialog::{AlertDialog, AlertDialogOptions};

/// Carries dismissal policy for a confirmation dialog.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct AlertDialogProps {
    /// Presented in a presentation context rather than over the window.
    pub in_place: bool,
    /// Callback consulted before dismissal.
    pub veto: Option<Veto>,
}

impl AlertDialogProps {
    setters!(
        in_place: bool,
        veto: Option<Veto>,
    );
}

/// Creates a confirmation dialog with a title and scoped panel actions.
pub fn alert_dialog(
    title: impl Into<ModalTitle>,
    make: impl for<'s> FnOnce(ModalPanel<'s, AlertDialogProps>) -> ModalPanel<'s, AlertDialogProps>,
) -> ModalRoot<AlertDialogProps> {
    let design = crate::use_design();
    modal_root(
        "alert-dialog",
        AlertDialogProps::default(),
        mount,
        PanelStyle {
            surface: centred_surface()
                .named("alert-dialog-content")
                .max_width(move || design.dialog().alert_max_width)
                .gap(move || design.dialog().alert_gap),
            header: |column| dialog_header(column).named("alert-dialog-header"),
            footer: dialog_footer().named("alert-dialog-footer"),
            scroller: centred_scroller(move || design.dialog().alert_gap),
            title: |t| {
                t.named("alert-dialog-title")
                    .text_size(18.0)
                    .line_height(28.0)
                    .font_weight(600)
            },
            look: ModalLook {
                centred: true,
                overlay_ms: None,
                close_button: false,
            },
        },
        title,
        make,
    )
}

fn mount(props: AlertDialogProps, open: Bind<bool>, described: bool) -> (Modal, gui::value::Value<bool>) {
    let alert = AlertDialog::new(gui::component::once::use_model(open), move || {
        AlertDialogOptions::default()
            .in_place(props.in_place)
            .veto(props.veto.clone())
            .described(described)
    });
    (Modal::Alert(alert), gui::value::Value::Fixed(true))
}
impl ModalRoot<AlertDialogProps> {
    /// Installs a callback that can veto dismissal.
    pub fn on_dismiss(mut self, f: impl Into<Veto>) -> Self {
        self.props.veto = Some(f.into());
        self
    }
    /// Presents it in place: in what a presentation context presents
    /// ([`gui::component::present`]), which it fills and which blocks the
    /// context's content, rather than over the window.
    pub fn in_place(mut self) -> Self {
        self.props.in_place = true;
        self
    }
}
impl Parts<'_, ModalFooter<AlertDialogProps>> {
    /// Adds the confirmation button and invokes the callback on activation.
    pub fn action(self, label: impl IntoElement, f: impl Into<gui::Callback<()>>) -> Self {
        let b = action_button(label).into_div();
        let f = f.into();
        self.child(gui::component::once::component(move || {
            match gui::use_context::<Modal>() {
                Some(Modal::Alert(d)) => d.action(b, f),
                _ => b,
            }
        }))
    }
    /// Adds a cancel button that dismisses the confirmation dialog.
    pub fn cancel(self, label: impl IntoElement) -> Self {
        let b = cancel_button(label).into_div();
        self.child(gui::component::once::component(move || {
            match gui::use_context::<Modal>() {
                Some(Modal::Alert(d)) => {
                    let focus = FocusHandle::new();
                    d.register_cancel(focus);
                    d.cancel(b, focus)
                }
                _ => b,
            }
        }))
    }
}
fn action_button(label: impl IntoElement) -> Button {
    button(ButtonVariant::Default, ButtonSize::Default)
        .named("alert-dialog-action")
        .child(label)
}
fn cancel_button(label: impl IntoElement) -> Button {
    button(ButtonVariant::Outline, ButtonSize::Default)
        .named("alert-dialog-cancel")
        .child(label)
}
#[cfg(test)]
mod tests {
    use gui::{Element, Icon, Scenario, icon};

    use super::*;

    /// The inset of the named node's content box from its left edge.
    fn inset(name: &'static str, el: impl Fn() -> Element + Clone + 'static) -> f32 {
        let mut s = Scenario::measuring(el, 400, 200, 1.0).expect("a scenario");
        s.settle().expect("settled");
        let n = s.last().walk().find(|n| n.name == Some(name)).expect("the button");
        n.content_box(gui::inspect::OUTSIDE).x - n.bounds(gui::inspect::OUTSIDE).x
    }

    #[test]
    fn an_icon_given_after_the_part_keeps_the_styles_padding() {
        // Every button keeps a 1px clear border; an icon child narrows nothing (upstream narrows on
        // `data-icon` alone, which these parts do not set).
        let pad = 1.0 + crate::design::VEGA.spacing.control_x.default_size;
        let action = |with_icon: bool| {
            inset("alert-dialog-action", move || {
                action_button("Delete")
                    .when(with_icon, |b| b.child(icon(Icon::Trash)))
                    .into_element()
            })
        };
        assert_eq!(action(false), pad);
        assert_eq!(action(true), pad);
        let cancel = inset("alert-dialog-cancel", || {
            cancel_button("Cancel").child(icon(Icon::X)).into_element()
        });
        assert_eq!(cancel, pad);
    }
}
