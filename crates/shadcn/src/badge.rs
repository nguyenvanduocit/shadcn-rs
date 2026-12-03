//! Badge (`ui/badge`): a small label in four variants.

use gui::prelude::*;
use gui::{Color, Div, Element, Properties, div};

use crate::design::{BadgeKind, DesignHandle, use_design};
use crate::theme::{ColorRole, use_theme};

/// Selects the badge colours for the active design’s boxed or text treatment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BadgeVariant {
    /// Uses primary colours, with primary foreground on a boxed badge.
    #[default]
    Default,
    /// Uses secondary colours when boxed and foreground text otherwise.
    Secondary,
    /// Uses destructive text with a scheme-dependent tint when boxed.
    Destructive,
    /// Uses foreground text and adds a border to boxed badges.
    Outline,
}

/// A badge. Mark an icon with [`Badge::icon_start`] or [`Badge::icon_end`] for a narrower inset there.
pub fn badge(variant: BadgeVariant) -> Badge {
    let t = use_theme();
    let design = use_design();
    let boxed = move || design.badge().kind == BadgeKind::Box;
    let words = t.bind_text(move || design.badge().text);
    let d = div()
        .provide_content(move || {
            let mut content = words();
            content.icon_size = Some(design.spacing().glyph.xs);
            content
        })
        .named("badge")
        .transition(Properties::COLOR | Properties::SHADOW)
        .display(Display::Flex)
        .inline(true)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || t.corner(design.badge().corner))
        .border(move || if boxed() { 1.0 } else { 0.0 })
        .height(move || {
            if boxed() {
                px(design.badge().height)
            } else {
                Length::Auto
            }
        })
        .padding_x(move || if boxed() { design.badge().padding_x } else { 0.0 })
        .nowrap(true)
        .flex_shrink(0.0)
        .gap(4.0)
        .overflow(Overflow::Hidden);
    let el = d
        .border_color(move || {
            if boxed() && variant == BadgeVariant::Outline {
                t.color(ColorRole::Border)
            } else {
                Color::TRANSPARENT
            }
        })
        .background(move || {
            if !boxed() {
                return None;
            }
            match variant {
                BadgeVariant::Default => Some(t.color(ColorRole::Primary)),
                BadgeVariant::Secondary => Some(t.color(ColorRole::Secondary)),
                // `cn-badge-variant-destructive`: `bg-destructive/10 text-destructive
                // dark:bg-destructive/20` (style-vega.css:107-109).
                BadgeVariant::Destructive => Some(
                    t.color(ColorRole::Destructive)
                        .opacity(if t.scheme() == crate::Scheme::Dark { 0.2 } else { 0.1 }),
                ),
                BadgeVariant::Outline => None,
            }
        })
        .text_color(move || match (variant, boxed()) {
            (BadgeVariant::Default, true) => t.color(ColorRole::PrimaryForeground),
            (BadgeVariant::Secondary, true) => t.color(ColorRole::SecondaryForeground),
            (BadgeVariant::Destructive, _) => t.color(ColorRole::Destructive),
            (BadgeVariant::Default, false) => t.color(ColorRole::Primary),
            (BadgeVariant::Secondary, false) | (BadgeVariant::Outline, _) => t.color(ColorRole::Foreground),
        });
    Badge {
        el,
        design,
        icon_start: false,
        icon_end: false,
    }
}

/// A badge box with a label and optional leading or trailing icon.
#[must_use]
pub struct Badge {
    el: Div,
    design: DesignHandle,
    icon_start: bool,
    icon_end: bool,
}

impl Badge {
    /// Append content. Direct icons, including spinners, take the badge glyph size.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        let child = child.into_element();
        let child = if matches!(child, Element::Icon(_)) {
            child.restyle(|mut style| {
                style.content.icon_size = None;
                style.size(Length::Auto)
            })
        } else {
            child
        };
        self.el = self.el.child(child);
        self
    }

    /// Append children in order.
    pub fn children<E: IntoElement>(self, children: impl IntoIterator<Item = E>) -> Self {
        children.into_iter().fold(self, Self::child)
    }

    /// Append a leading icon and narrow its side's inset.
    pub fn icon_start(mut self, icon: gui::IconElement) -> Self {
        self.icon_start = true;
        self.child(icon)
    }

    /// Append a trailing icon and narrow its side's inset.
    pub fn icon_end(mut self, icon: gui::IconElement) -> Self {
        self.icon_end = true;
        self.child(icon)
    }

    /// The finished badge as a box.
    pub fn into_div(self) -> Div {
        let design = self.design;
        let inset = move || marked_inset(design);
        let el = if self.icon_start {
            self.el.padding_left(inset)
        } else {
            self.el
        };
        if self.icon_end { el.padding_right(inset) } else { el }
    }
}

fn marked_inset(design: DesignHandle) -> f32 {
    let badge = design.badge();
    match badge.kind {
        BadgeKind::Box => (badge.padding_x - 2.0).max(0.0),
        BadgeKind::Text => 0.0,
    }
}

impl Fluent for Badge {}

impl Styled for Badge {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.el.style_and_bindings()
    }
}

impl IntoElement for Badge {
    fn into_element(self) -> Element {
        self.into_div().into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_icons_use_the_badge_glyph_and_only_marked_insets_narrow() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::column(|lay| {
                    lay.hug(
                        badge(BadgeVariant::Outline)
                            .icon_start(crate::spinner())
                            .child("Syncing")
                            .icon_end(gui::icon(gui::Icon::Check).named("check").size(32.0))
                            .padding_x(0.0),
                    );
                    lay.hug(
                        badge(BadgeVariant::Secondary)
                            .child(gui::icon(gui::Icon::Search).named("unmarked").size(32.0))
                            .child(gui::div().child(gui::icon(gui::Icon::Search).named("nested").size(24.0))),
                    );
                })
                .into_element()
            },
            240,
            80,
            1.0,
        )?;
        scene.settle()?;
        let mounted = gui::component::stats();
        for size in [12.0, 10.0] {
            scene.act("set badge glyph size", || {
                use_design().update(|d| d.spacing.glyph.xs = size);
            });
            scene.settle()?;
            for (name, width) in [("spinner", size), ("check", size), ("unmarked", size), ("nested", 24.0)] {
                let node = scene.last().nodes.iter().find(|n| n.name == Some(name)).expect("icon");
                assert_eq!(node.bounds(gui::inspect::OUTSIDE).width, width);
            }
            let pads: Vec<_> = scene
                .last()
                .nodes
                .iter()
                .filter(|n| n.name == Some("badge"))
                .map(|n| {
                    let b = n.bounds(gui::inspect::OUTSIDE);
                    let c = n.content_box(gui::inspect::OUTSIDE);
                    (
                        c.x - b.x - n.look.border.left,
                        b.right() - c.right() - n.look.border.right,
                    )
                })
                .collect();
            assert_eq!(pads, [(6.0, 6.0), (8.0, 8.0)]);
            assert_eq!(gui::component::stats(), mounted);
        }
        Ok(())
    }
}
