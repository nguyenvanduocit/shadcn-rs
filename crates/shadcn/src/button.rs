//! Button (`ui/button`): a pressable control in six variants and eight sizes.

use gui::prelude::*;
use gui::style::BackgroundClip;
use gui::{Div, Element, div};

use crate::design::{DesignHandle, HoverOn, Size, use_design};
use crate::focus::{StateLook, destructive_ring, focus_ring};
use crate::theme::{Colors, ThemeHandle, theme, use_theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Default,
    Destructive,
    Outline,
    Secondary,
    Ghost,
    Link,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonSize {
    #[default]
    Default,
    Xs,
    Sm,
    Lg,
    Icon,
    IconXs,
    IconSm,
    IconLg,
}

/// A button box; add its label and icons with `.child`, its action with `.on_click`. Its metrics, corner,
/// label text and the tones styles disagree on come from the style in scope ([`use_design`]).
pub fn button(variant: ButtonVariant, size: ButtonSize) -> Button {
    let t = theme();
    let (th, d) = (use_theme(), use_design());
    let (step, square) = metric(size);
    let i = Interaction::new();
    // `border border-transparent bg-clip-padding`: every variant keeps a 1 px border, only outline paints it,
    // and the fill stays inside it. The same in every style.
    let base = div()
        .named("button")
        .interaction(i)
        .transition(Properties::ALL)
        .display(Display::Flex)
        .inline(true)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .nowrap(true)
        .flex_shrink(0.0)
        .border(1.0)
        .background_clip(BackgroundClip::PaddingBox)
        .focusable()
        .dim_disabled(i, 0.5);
    Button {
        el: sized(styled(base, i, variant, &t, th, d), size, th, d),
        interaction: i,
        // Upstream narrows on a marked icon in the text sizes only; a square size keeps its icon centred.
        beside_icon: (!square).then(|| d.spacing().beside_icon.get(step)),
        icon_start: false,
        icon_end: false,
    }
}

/// A [`button`] being built: a box that knows whether an icon leads or ends its label, for the text sizes whose
/// padding on that side then narrows (`has-data-[icon=inline-start]:pl-*`). As upstream, an icon given with
/// [`Button::child`] narrows nothing; [`Button::icon_start`] and [`Button::icon_end`] mark it.
#[must_use]
pub struct Button {
    el: Div,
    /// What the pointer and keyboard do to it, which its bindings read.
    interaction: Interaction,
    /// The padding on the side of a marked icon; none in a square (icon-only) size.
    beside_icon: Option<f32>,
    icon_start: bool,
    icon_end: bool,
}

impl Button {
    /// What the pointer and the keyboard do to the button: a caller's
    /// bindings read it (`.text_color(move || …)` over its hover).
    #[must_use]
    pub fn interaction(&self) -> Interaction {
        self.interaction
    }

    /// Add a child.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.el = self.el.child(child.into_element());
        self
    }

    /// Add children, as [`Button::child`] each.
    pub fn children<E: IntoElement>(self, children: impl IntoIterator<Item = E>) -> Self {
        children.into_iter().fold(self, Self::child)
    }

    /// Add an icon before the label (`data-icon="inline-start"`): a text size's start padding narrows.
    pub fn icon_start(mut self, icon: impl IntoElement) -> Self {
        self.icon_start = true;
        self.child(icon)
    }

    /// Add an icon after the label (`data-icon="inline-end"`): a text size's end padding narrows.
    pub fn icon_end(mut self, icon: impl IntoElement) -> Self {
        self.icon_end = true;
        self.child(icon)
    }

    /// The button's box, its padding decided by its marked icons.
    #[must_use]
    pub fn into_div(self) -> Div {
        let Some(beside) = self.beside_icon else {
            return self.el;
        };
        let el = if self.icon_start {
            self.el.padding_left(beside)
        } else {
            self.el
        };
        if self.icon_end { el.padding_right(beside) } else { el }
    }
}

macro_rules! forward {
    ($($(#[$m:meta])* fn $name:ident$(<$($g:tt),*>)?($($arg:ident: $ty:ty),*);)*) => {
        impl Button {
            $(
                $(#[$m])*
                pub fn $name$(<$($g),*>)?(mut self, $($arg: $ty),*) -> Self {
                    self.el = self.el.$name($($arg),*);
                    self
                }
            )*
        }
    };
}

forward! {
    /// As on [`Div`].
    fn key(key: gui::ElementKey);
    /// As on [`Div`].
    fn named(name: &'static str);
    /// As on [`Div`].
    fn focusable();
    /// As on [`Div`].
    fn track_focus(handle: gui::FocusHandle);
    /// As on [`Div`].
    fn track_scroll(handle: &gui::scroll::ScrollHandle);
    /// As on [`Div`].
    fn disabled<M>(disabled: impl gui::value::IntoValue<bool, M>);
    /// As on [`Div`].
    fn role<M>(role: impl gui::value::IntoValue<gui::Role, M>);
    /// As on [`Div`].
    fn aria_label<M>(label: impl gui::value::IntoValue<String, M>);
    /// As on [`Div`].
    fn aria_checked<M>(checked: impl gui::value::IntoValue<gui::Toggled, M>);
    /// As on [`Div`].
    fn aria_selected<M>(selected: impl gui::value::IntoValue<bool, M>);
    /// As on [`Div`].
    fn aria_expanded<M>(expanded: impl gui::value::IntoValue<bool, M>);
    /// As on [`Div`].
    fn aria_pos_in_set<M, N>(
        position: impl gui::value::IntoValue<usize, M>,
        size: impl gui::value::IntoValue<usize, N>
    );
    /// As on [`Div`].
    fn aria_hidden<M>(hidden: impl gui::value::IntoValue<bool, M>);
    /// As on [`Div`].
    fn pass_through();
    /// As on [`Div`].
    fn on_click(f: impl Fn(&gui::ClickEvent) + 'static);
    /// As on [`Div`].
    fn on_mouse_down(f: impl Fn(&gui::ClickEvent) + 'static);
    /// As on [`Div`].
    fn on_measured(f: impl Fn(&gui::Bounds) + 'static);
    /// As on [`Div`].
    fn on_drag(f: impl Fn(&gui::DragEvent) + 'static);
    /// As on [`Div`].
    fn on_key_down(f: impl Fn(&gui::KeyEvent) -> bool + 'static);
    /// As on [`Div`].
    fn on_secondary_click(f: impl Fn(&gui::ClickEvent) + 'static);
    /// As on [`Div`].
    fn on_hover(f: impl Fn(bool) + 'static);
    /// As on [`Div`].
    fn on_pointer_move(f: impl Fn(&gui::PointerEvent) + 'static);
    /// As on [`Div`].
    fn on_wheel(f: impl Fn(&gui::WheelEvent) -> bool + 'static);
}

impl Button {
    /// As on [`Div`].
    pub fn member<T: Clone + 'static>(mut self, list: &gui::Members<T>, value: T) -> Self {
        self.el = self.el.member(list, value);
        self
    }
}

impl Fluent for Button {}

impl Styled for Button {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.el.style_and_bindings()
    }

    fn node_interaction(&self) -> Option<gui::Interaction> {
        Some(self.interaction)
    }
}

impl IntoElement for Button {
    fn into_element(self) -> Element {
        self.into_div().into_element()
    }
}

impl From<Button> for Div {
    fn from(b: Button) -> Self {
        b.into_div()
    }
}

/// The control size of `size`, and whether it is an icon-only square.
const fn metric(size: ButtonSize) -> (Size, bool) {
    match size {
        ButtonSize::Default => (Size::Default, false),
        ButtonSize::Xs => (Size::Xs, false),
        ButtonSize::Sm => (Size::Sm, false),
        ButtonSize::Lg => (Size::Lg, false),
        ButtonSize::Icon => (Size::Default, true),
        ButtonSize::IconXs => (Size::Xs, true),
        ButtonSize::IconSm => (Size::Sm, true),
        ButtonSize::IconLg => (Size::Lg, true),
    }
}

fn styled(d: Div, i: Interaction, variant: ButtonVariant, t: &Colors, th: ThemeHandle, design: DesignHandle) -> Div {
    let t = *t;
    let colors = design.colors();
    // Hover reads the node's flag through a source: no tracker per binding.
    let d = match variant {
        // `bg-primary hover:bg-primary/80`; styles whose default changes only on links leave it.
        ButtonVariant::Default => d
            .background(match colors.default_hover {
                HoverOn::All => i.hover(t.primary, t.primary.opacity(0.8)),
                HoverOn::LinksOnly => i.hover(t.primary, t.primary),
            })
            .text_color(t.primary_foreground),
        // `bg-destructive/10 hover:bg-destructive/20 dark:bg-destructive/20 dark:hover:bg-destructive/30
        // text-destructive`, the same in every style.
        ButtonVariant::Destructive => d
            .background(if t.dark {
                i.hover(t.destructive.opacity(0.2), t.destructive.opacity(0.3))
            } else {
                i.hover(t.destructive.opacity(0.1), t.destructive.opacity(0.2))
            })
            .text_color(t.destructive),
        ButtonVariant::Outline => {
            let fill = colors.outline;
            d.border_color(if t.dark { t.input } else { t.border })
                .background(i.hover(th.ink(fill.rest), th.ink(fill.hovered)))
                .shadow(th.shadow(design.elevation().control))
                .text_color(i.hover(None, Some(t.foreground)))
        }
        ButtonVariant::Secondary => d
            .background(i.hover(t.secondary, th.ink(colors.secondary_hover)))
            .text_color(t.secondary_foreground),
        // No base colour: a ghost button takes its parent's, as shadcn's does. `hover:bg-muted
        // dark:hover:bg-muted/50 hover:text-foreground`, the same in every style.
        ButtonVariant::Ghost => d
            .background(i.hover(None, Some(if t.dark { t.muted.opacity(0.5) } else { t.muted })))
            .text_color(i.hover(None, Some(t.foreground))),
        ButtonVariant::Link => d
            .text_color(t.primary)
            .underline_offset(4.0)
            .underline(i.hover(false, true)),
    };
    let ring = if variant == ButtonVariant::Destructive {
        destructive_ring(gui::Style::default(), &t)
    } else {
        focus_ring(gui::Style::default(), &t)
    };
    d.ring_while(move || i.focus_visible(), &ring)
}

/// The style's height, padding, gap, corner, label text and icon size for `size`.
fn sized(d: Div, size: ButtonSize, th: ThemeHandle, design: DesignHandle) -> Div {
    let (step, square) = metric(size);
    let spacing = design.spacing();
    let text = th.text(design.text().control.get(step));
    let d = d
        .radius(th.corner(design.corners().control.get(step)))
        .gap(spacing.gap.get(step))
        .text_size(text.size)
        .line_height(text.line_height)
        .font_weight(text.weight)
        .icon_size(spacing.glyph.get(step));
    let height = design.size().get(step);
    if square {
        d.size(height)
    } else {
        d.height(height).padding_x(spacing.control_x.get(step))
    }
}

#[cfg(test)]
mod tests {
    use gui::{Icon, icon};

    use super::*;
    use crate::design::VEGA;

    fn padding_x(b: Button) -> (f32, f32) {
        let mut d = b.into_div();
        let p = d.style_mut().padding;
        (p.left, p.right)
    }

    #[test]
    fn a_marked_icon_narrows_the_padding_on_its_side() {
        let label = |size| button(ButtonVariant::Default, size).child("Save");
        for (size, step) in [
            (ButtonSize::Default, Size::Default),
            (ButtonSize::Xs, Size::Xs),
            (ButtonSize::Sm, Size::Sm),
            (ButtonSize::Lg, Size::Lg),
        ] {
            let (base, narrow) = (VEGA.spacing.control_x.get(step), VEGA.spacing.beside_icon.get(step));
            assert_eq!(padding_x(label(size)), (base, base), "{size:?}");
            // An icon given as a child narrows nothing, as upstream's `data-icon` alone does.
            assert_eq!(
                padding_x(label(size).child(icon(Icon::Check))),
                (base, base),
                "{size:?}"
            );
            assert_eq!(
                padding_x(label(size).icon_start(icon(Icon::Check))),
                (narrow, base),
                "{size:?}"
            );
            assert_eq!(
                padding_x(label(size).icon_end(icon(Icon::Check))),
                (base, narrow),
                "{size:?}"
            );
        }
        // Over a padding written after the icon, as `:has()` was.
        let late = label(ButtonSize::Default).icon_start(icon(Icon::Check)).padding_x(0.0);
        assert_eq!(padding_x(late), (8.0, 0.0));
        // An icon size keeps its square.
        assert_eq!(
            padding_x(button(ButtonVariant::Ghost, ButtonSize::Icon).child(icon(Icon::Check))),
            (0.0, 0.0)
        );
    }

    #[test]
    fn a_marked_icon_stays_centred_in_a_square_size() {
        // Upstream's `has-data-[icon=inline-*]:p*-*` is written on the text sizes only; `size-icon-*` keeps
        // its square with the icon in the middle, marked or not.
        for size in [
            ButtonSize::Icon,
            ButtonSize::IconXs,
            ButtonSize::IconSm,
            ButtonSize::IconLg,
        ] {
            for side in ["start", "end"] {
                let mut s = gui::app::Scenario::measuring(
                    move || {
                        let b = button(ButtonVariant::Outline, size);
                        let b = if side == "start" {
                            b.icon_start(icon(Icon::Check))
                        } else {
                            b.icon_end(icon(Icon::Check))
                        };
                        div().padding(10.0).child(b).into_element()
                    },
                    200,
                    200,
                    1.0,
                )
                .expect("a scenario");
                s.settle().expect("settled");
                let boxes: Vec<_> = s
                    .last()
                    .nodes
                    .iter()
                    .map(|n| (n.name, n.bounds(gui::inspect::OUTSIDE)))
                    .collect();
                let square = boxes
                    .iter()
                    .find(|(name, _)| *name == Some("button"))
                    .map(|&(_, b)| b)
                    .expect("the button");
                // The icon: the one box strictly inside the button.
                let glyph = boxes
                    .iter()
                    .map(|&(_, b)| b)
                    .find(|g| g.width < square.width && g.x > square.x && g.y > square.y)
                    .expect("the icon");
                assert_eq!(square.width, square.height, "{size:?} {side}: a square");
                let (left, right) = (glyph.x - square.x, square.right() - glyph.right());
                assert!(
                    (left - right).abs() < 0.01,
                    "{size:?} {side}: the icon is centred ({left} left, {right} right)"
                );
            }
        }
    }
}
