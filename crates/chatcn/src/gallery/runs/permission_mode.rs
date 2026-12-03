//! Permission mode: in a composer beside the attach button, Shift+Tab in the field cycling the modes; then the
//! risky mode (inverted), icon only, and disabled while a run streams.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, NamedKey, Scenario, ScenarioError, Signal, TextField, div, icon, text, text_input};

use crate::gallery::{click_named, example, page_frame};
use crate::runs::{PermissionModeProps, full_access_mode, next_permission_mode, permission_mode, permission_modes};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let mode = Signal::new("ask".to_owned());
        let field = TextField::new("Add pagination to the runs table and keep the filters in the URL");
        let modes = permission_modes();
        let composer = div()
            .width(576.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .padding(8.0)
                    .padding_top(12.0)
                    .radius(move || c.get().radius.xl)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || c.get().card)
                    .child(
                        text_input(&field)
                            .named("permission-mode-field")
                            .multiline()
                            .aria_label("Message")
                            .padding_x(8.0)
                            .min_height(40.0)
                            .text_size(14.0)
                            .text_color(move || c.get().fg)
                            .on_key_down(move |ev| {
                                if ev.is(NamedKey::Tab) && ev.modifiers.shift {
                                    let next = next_permission_mode(&modes, &mode.get_untracked());
                                    mode.set(next);
                                    true
                                } else {
                                    false
                                }
                            }),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .child(
                                div()
                                    .size(28.0)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .justify_content(Justify::Center)
                                    .icon_size(14.0)
                                    .text_color(move || c.get().fg_muted)
                                    .child(icon(Icon::Paperclip)),
                            )
                            .child(permission_mode(PermissionModeProps::default()).model(mode)),
                    ),
            )
            .child(
                text("Shift+Tab in the message field switches modes")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let mut with_full = permission_modes();
        with_full.push(full_access_mode());
        let variant = |caption: &'static str, el: Element| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::Center)
                .gap(8.0)
                .child(el)
                .child(text(caption).text_size(12.0).text_color(move || c.get().fg_subtle))
        };
        let variants = div()
            .display(Display::Flex)
            .gap(24.0)
            .align_items(Align::Start)
            .child(variant(
                "Risky mode inverts the trigger",
                permission_mode(PermissionModeProps::default().modes(with_full.clone()))
                    .default_value("full")
                    .into_element(),
            ))
            .child(variant(
                "Icon only",
                permission_mode(PermissionModeProps::default().modes(with_full).icon_only(true))
                    .default_value("plan")
                    .into_element(),
            ))
            .child(variant(
                "Disabled while a run streams",
                permission_mode(PermissionModeProps::default().disabled(true))
                    .default_value("auto")
                    .into_element(),
            ));
        page_frame(
            "Permission mode",
            "A compact selector for the composer: ask before edits, edit automatically or plan only.",
            [
                example("In the composer", composer),
                example("Risky mode and variants", variants),
            ],
        )
    })
    .into_element()
}

/// Shift+Tab cycles; the menu opens.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ask before edits")?;
    click_named(s, "permission-mode-field")?;
    s.press(NamedKey::Tab, gui::Modifiers::default().shift(true));
    s.settle()?;
    s.frame("edit automatically")?;
    click_named(s, "permission-mode-trigger")?;
    s.frame("menu")?;
    s.press(NamedKey::Escape, gui::Modifiers::default());
    s.settle()?;
    Ok(())
}
