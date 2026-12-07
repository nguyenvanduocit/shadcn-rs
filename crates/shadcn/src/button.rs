//! Button (`ui/button`): a pressable control in six variants and eight sizes.

use gui::prelude::*;
use gui::style::BackgroundClip;
use gui::{Div, Element, div};

use crate::design::{DesignHandle, HoverOn, Size, use_design};
use crate::focus::StateLook;
use crate::theme::{ColorRole, Scheme, ThemeHandle, use_theme};

/// Selects the visual treatment applied to the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ButtonVariant {
    /// Paints primary-foreground text over the primary fill.
    #[default]
    Default,
    /// Pairs destructive text with a translucent destructive fill that strengthens on hover.
    Destructive,
    /// Draws an outlined surface.
    Outline,
    /// Pairs a secondary fill with secondary-foreground text and uses the preset’s hover tone.
    Secondary,
    /// Uses a low-emphasis button surface that highlights on hover.
    Ghost,
    /// Shows primary-coloured link text without a button fill.
    Link,
}

/// Selects the dimensions used to lay out the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ButtonSize {
    /// Uses the standard control dimensions.
    #[default]
    Default,
    /// Uses the extra-small size from the component’s scale.
    Xs,
    /// Uses the small size from the component’s scale.
    Sm,
    /// Uses the large size from the component’s scale.
    Lg,
    /// Square control sized for one glyph.
    Icon,
    /// Uses the extra-small square icon control from the component’s scale.
    IconXs,
    /// Uses the small square icon control from the component’s scale.
    IconSm,
    /// Uses the large square icon control from the component’s scale.
    IconLg,
}

/// A button box; add its label and icons with `.child`, its action with `.on_click`. Its metrics, corner,
/// label text and the tones styles disagree on come from the style in scope ([`use_design`]).
pub fn button<M>(variant: impl gui::value::IntoValue<ButtonVariant, M>, size: ButtonSize) -> Button {
    let (th, d) = (use_theme(), use_design());
    let (step, square) = metric(size);
    let i = Interaction::new();
    // `border border-transparent bg-clip-padding`: every variant keeps a 1 px border, only outline paints it,
    // and the fill stays inside it. The same in every style.
    let base = div()
        .provide_content(th.bind_text(move || d.text().control.get(step)))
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
    let paint = ButtonPaint {
        interaction: i,
        theme: th,
        design: d,
    };
    let base = match variant.into_value() {
        gui::value::Value::Fixed(v) => paint.apply(base, Some(v), move || v),
        gui::value::Value::Bound(read) => paint.apply(base, None, move || read()),
    };
    Button {
        el: sized(base, size, th, d),
        interaction: i,
        // Upstream narrows on a marked icon in the text sizes only; a square size keeps its icon centred.
        beside_icon: (!square).then_some((d, step)),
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
    beside_icon: Option<(DesignHandle, Size)>,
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
        let Some((design, step)) = self.beside_icon else {
            return self.el;
        };
        let beside = move || design.spacing().beside_icon.get(step);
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
    fn aria_label<M>(label: impl gui::value::IntoValue<Option<String>, M>);
    /// As on [`Div`].
    fn aria_checked<M>(checked: impl gui::value::IntoValue<Option<gui::Toggled>, M>);
    /// As on [`Div`].
    fn aria_selected<M>(selected: impl gui::value::IntoValue<Option<bool>, M>);
    /// As on [`Div`].
    fn aria_expanded<M>(expanded: impl gui::value::IntoValue<Option<bool>, M>);
    /// As on [`Div`].
    fn aria_pos_in_set<M, N>(
        position: impl gui::value::IntoValue<usize, M>,
        size: impl gui::value::IntoValue<usize, N>
    );
    /// As on [`Div`].
    fn aria_hidden<M>(hidden: impl gui::value::IntoValue<bool, M>);
    /// As on [`Div`].
    fn aria_busy<M>(busy: impl gui::value::IntoValue<bool, M>);
    /// As on [`Div`].
    fn aria_sort<M>(sort: impl gui::value::IntoValue<Option<gui::element::SortDirection>, M>);
    /// As on [`Div`].
    fn aria_keyshortcuts<M>(keys: impl gui::value::IntoValue<Option<String>, M>);
    /// As on [`Div`].
    fn lang<M>(lang: impl gui::value::IntoValue<Option<String>, M>);
    /// As on [`Div`].
    fn controls<M>(to: impl gui::value::IntoValue<gui::element::Targets, M>);
    /// As on [`Div`].
    fn described_by<M>(to: impl gui::value::IntoValue<gui::element::Targets, M>);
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

#[derive(Clone, Copy)]
struct ButtonPaint {
    interaction: Interaction,
    theme: ThemeHandle,
    design: DesignHandle,
}

impl ButtonPaint {
    fn background(self, variant: ButtonVariant) -> Option<gui::Color> {
        let (th, i, design) = (self.theme, self.interaction, self.design);
        match variant {
            ButtonVariant::Default => {
                let color = th.color(ColorRole::Primary);
                Some(
                    if i.hovered() && matches!(design.colors().default_hover, HoverOn::All) {
                        color.opacity(0.8)
                    } else {
                        color
                    },
                )
            }
            ButtonVariant::Destructive => {
                let base = if th.scheme() == Scheme::Dark { 0.2 } else { 0.1 };
                Some(
                    th.color(ColorRole::Destructive)
                        .opacity(if i.hovered() { base + 0.1 } else { base }),
                )
            }
            ButtonVariant::Outline => {
                let fill = design.colors().outline;
                Some(th.ink(if i.hovered() { fill.hovered } else { fill.rest }))
            }
            ButtonVariant::Secondary => Some(if i.hovered() {
                th.ink(design.colors().secondary_hover)
            } else {
                th.color(ColorRole::Secondary)
            }),
            ButtonVariant::Ghost => i.hovered().then(|| {
                let color = th.color(ColorRole::Muted);
                if th.scheme() == Scheme::Dark {
                    color.opacity(0.5)
                } else {
                    color
                }
            }),
            ButtonVariant::Link => None,
        }
    }

    fn foreground(self, variant: ButtonVariant) -> Option<gui::Color> {
        let role = match variant {
            ButtonVariant::Default => ColorRole::PrimaryForeground,
            ButtonVariant::Destructive => ColorRole::Destructive,
            ButtonVariant::Secondary => ColorRole::SecondaryForeground,
            ButtonVariant::Link => ColorRole::Primary,
            ButtonVariant::Outline | ButtonVariant::Ghost if self.interaction.hovered() => ColorRole::Foreground,
            ButtonVariant::Outline | ButtonVariant::Ghost => return None,
        };
        Some(self.theme.color(role))
    }

    fn apply(self, d: Div, fixed: Option<ButtonVariant>, variant: impl Fn() -> ButtonVariant + Clone + 'static) -> Div {
        let (i, th, design) = (self.interaction, self.theme, self.design);
        let background = variant.clone();
        let foreground = variant.clone();
        let border = variant.clone();
        let mut d = d
            .when(fixed != Some(ButtonVariant::Link), |d| {
                d.background(move || self.background(background()))
            })
            .text_color(move || self.foreground(foreground()))
            .border_color(move || {
                if i.focus_visible() {
                    if border() == ButtonVariant::Destructive {
                        th.color(ColorRole::Destructive).opacity(0.4)
                    } else {
                        th.color(ColorRole::Ring)
                    }
                } else if border() == ButtonVariant::Outline {
                    th.color(if th.scheme() == Scheme::Dark {
                        ColorRole::Input
                    } else {
                        ColorRole::Border
                    })
                } else {
                    gui::Color::TRANSPARENT
                }
            });
        if fixed.is_none() || fixed == Some(ButtonVariant::Outline) {
            let shadow = variant.clone();
            d = d.shadow(move || {
                if shadow() == ButtonVariant::Outline {
                    th.shadow(design.elevation().control)
                } else {
                    gui::style::Shadows::new()
                }
            });
        }
        if fixed.is_none() || fixed == Some(ButtonVariant::Link) {
            let underline = variant.clone();
            d = d
                .underline_offset(4.0)
                .underline(move || underline() == ButtonVariant::Link && i.hovered());
        }
        d.ring(move || {
            i.focus_visible().then(|| {
                let focus = design.focus();
                let color = if variant() == ButtonVariant::Destructive {
                    th.color(ColorRole::Destructive)
                        .opacity(if th.scheme() == Scheme::Dark { 0.4 } else { 0.2 })
                } else {
                    th.color(ColorRole::Ring).opacity(focus.ring_alpha)
                };
                Ring::new(focus.ring, color)
            })
        })
    }
}

/// The style's height, padding, gap, corner, label text and icon size for `size`.
fn sized(d: Div, size: ButtonSize, th: ThemeHandle, design: DesignHandle) -> Div {
    let (step, square) = metric(size);
    let spacing = move || design.spacing();
    let d = d
        .radius(move || th.corner(design.corners().control.get(step)))
        .gap(move || spacing().gap.get(step))
        .icon_size(move || {
            if size == ButtonSize::IconSm {
                design.button().icon_sm_glyph
            } else {
                spacing().glyph.get(step)
            }
        });
    let height = move || design.size().get(step);
    if square {
        d.size(height)
    } else {
        d.height(height).padding_x(move || spacing().control_x.get(step))
    }
}

#[cfg(test)]
mod tests {
    use gui::{Icon, icon};

    use super::*;
    use crate::design::VEGA;

    #[test]
    fn destructive_keyboard_focus_uses_the_destructive_border() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                div()
                    .child(
                        button(ButtonVariant::Destructive, ButtonSize::Default)
                            .child("Delete")
                            .transition(Properties::NONE),
                    )
                    .into_element()
            },
            160,
            60,
            1.0,
        )?;
        scene.settle()?;
        scene.press(gui::NamedKey::Tab, gui::Modifiers::default());
        scene.settle()?;
        assert!(scene.read(gui::focus::focused).is_some());
        let theme = use_theme();
        for preset in [&VEGA, &crate::design::NOVA, &crate::design::MAIA, &crate::design::LYRA] {
            scene.act("select preset", || use_design().set(preset.clone()));
            for scheme in [Scheme::Light, Scheme::Dark] {
                scene.act("change scheme", || theme.update(|t| t.scheme = scheme));
                scene.settle()?;
                let node = scene
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some("button"))
                    .expect("button");
                let expected = theme.color(ColorRole::Destructive).opacity(0.4);
                assert_eq!(node.look.border_color, Some(expected), "{} {scheme:?}", preset.name);
            }
        }
        Ok(())
    }

    #[test]
    fn primary_secondary_and_link_hover_follow_each_preset() -> Result<(), gui::ScenarioError> {
        use crate::design::{LYRA, MAIA, NOVA, with_design};

        let palette = crate::theme::Theme::default().colors.light;
        let primary = gui::Color::from(palette.primary);
        let secondary = gui::Color::from(palette.secondary);
        for preset in [&VEGA, &NOVA, &MAIA, &LYRA] {
            for (variant, rest, hover) in [
                (ButtonVariant::Default, Some(primary), Some(primary.opacity(0.8))),
                (
                    ButtonVariant::Secondary,
                    Some(secondary),
                    Some(palette.secondary.mix(palette.foreground, 0.05).into()),
                ),
                (ButtonVariant::Link, None, None),
            ] {
                let mut scene = gui::Scenario::measuring(
                    move || {
                        with_design(
                            move |d| *d = preset.clone(),
                            move || {
                                div().padding(12.0).child(
                                    Div::from(button(variant, ButtonSize::Default).child("Action"))
                                        .transition(Properties::NONE),
                                )
                            },
                        )
                        .into_element()
                    },
                    200,
                    100,
                    1.0,
                )?;
                for (x, y, hovered) in [(190.0, 90.0, false), (20.0, 20.0, true), (190.0, 90.0, false)] {
                    scene.hover(x, y);
                    scene.settle()?;
                    let node = scene
                        .last()
                        .nodes
                        .iter()
                        .find(|n| n.name == Some("button"))
                        .expect("button");
                    assert_eq!(
                        node.look.background,
                        if hovered { hover } else { rest },
                        "{} {variant:?}",
                        preset.name
                    );
                    let underline = scene.last().nodes.iter().any(|n| {
                        matches!(&n.content, gui::layout::Content::Text { text, .. } if text.decorations.underline())
                    });
                    assert_eq!(
                        underline,
                        hovered && variant == ButtonVariant::Link,
                        "{} {variant:?}",
                        preset.name
                    );
                }
            }
        }
        Ok(())
    }

    fn padding_x(b: Button) -> (f32, f32) {
        let b = b.into_element();
        let mut s = gui::Scenario::measuring(move || div().child(b).into_element(), 240, 80, 1.0).expect("scenario");
        s.settle().expect("mounted");
        let node = s
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some("button"))
            .expect("button");
        let outer = node.bounds(gui::inspect::OUTSIDE);
        let inner = node.content_box(gui::inspect::OUTSIDE);
        (
            inner.x - outer.x - node.look.border.left,
            outer.right() - inner.right() - node.look.border.right,
        )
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
