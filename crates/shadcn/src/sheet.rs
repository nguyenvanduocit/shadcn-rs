//! A titled dialog sliding in from one edge of the window.
use crate::dialog::{
    DialogProps, ModalLook, ModalPanel, ModalRoot, ModalTitle, PanelStyle, modal_root, mount_dialog, reaches_down,
};
use crate::theme::{ColorRole, use_theme};
use gui::prelude::*;
use gui::style::Calc;
use gui::{Animation, Div, div};
/// The window edge a sheet sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SheetSide {
    /// Places the surface at the top edge.
    Top,
    /// Places the surface along the right edge.
    #[default]
    Right,
    /// Places the surface at the bottom edge.
    Bottom,
    /// Places the surface along the left edge.
    Left,
}

/// Creates a titled panel that opens from the configured edge.
pub fn sheet(
    side: SheetSide,
    title: impl Into<ModalTitle>,
    make: impl for<'s> FnOnce(ModalPanel<'s, SheetSide>) -> ModalPanel<'s, SheetSide>,
) -> ModalRoot<DialogProps> {
    modal_root(
        "sheet",
        DialogProps::default(),
        mount_dialog,
        PanelStyle {
            surface: surface(side),
            header: sheet_header,
            footer: sheet_footer(),
            scroller: reaches_down(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0),
                || 16.0,
            ),
            title: |t| t.named("sheet-title").font_weight(600),
            look: ModalLook {
                centred: false,
                overlay_ms: None,
                close_button: true,
            },
        },
        title,
        make,
    )
}
fn surface(side: SheetSide) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    // `slide-in-from-right` and `slide-out-to-right` (and the other sides):
    // a whole width or height off the window, in over 500ms, out over 300ms,
    // `ease-in-out`.
    let off = match side {
        SheetSide::Right => (Calc::fraction(1.0), Calc::default()),
        SheetSide::Left => (Calc::fraction(-1.0), Calc::default()),
        SheetSide::Top => (Calc::default(), Calc::fraction(-1.0)),
        SheetSide::Bottom => (Calc::default(), Calc::fraction(1.0)),
    };
    let base = div()
        .named("sheet-content")
        .animation(slide(Animation::enter(), off).duration(0.5))
        .exit_animation(slide(Animation::exit(), off).duration(0.3))
        .transition(Properties::DEFAULT)
        .ease(Easing::STANDARD)
        .background(t.bind_ink(crate::theme::Tone::role(ColorRole::Background)))
        .position(Position::Absolute)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .shadow(move || t.shadow(design.sheet().shadow))
        .border_color(t.bind_ink(crate::theme::Tone::role(ColorRole::Border)));
    match side {
        SheetSide::Right => base
            .top(0.0)
            .bottom(0.0)
            .right(0.0)
            .height(pct(100.0))
            .width(pct(75.0))
            .border_left(1.0)
            .max_width(384.0),
        SheetSide::Left => base
            .top(0.0)
            .bottom(0.0)
            .left(0.0)
            .height(pct(100.0))
            .width(pct(75.0))
            .border_right(1.0)
            .max_width(384.0),
        SheetSide::Top => base
            .left(0.0)
            .right(0.0)
            .top(0.0)
            .height(Length::Auto)
            .border_bottom(1.0),
        SheetSide::Bottom => base
            .left(0.0)
            .right(0.0)
            .bottom(0.0)
            .height(Length::Auto)
            .border_top(1.0),
    }
}
/// `a` from or to `off`, a fraction of the sheet's own size.
pub(crate) fn slide(a: Animation, (x, y): (Calc, Calc)) -> Animation {
    a.slide(Slide::X(x)).slide(Slide::Y(y))
}

#[must_use]
fn sheet_header(column: Div) -> Div {
    column.named("sheet-header").gap(6.0).padding(16.0)
}

#[must_use]
fn sheet_footer() -> Div {
    div()
        .named("sheet-footer")
        .margin_top(Length::Auto)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(16.0)
}
