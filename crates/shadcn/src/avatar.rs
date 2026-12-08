//! Avatar shows a decoded picture, or its fallback while the picture is missing.
use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::layout::engine::typed::{Anchor, Edge, Offset};
use gui::prelude::*;
use gui::{Div, Element, IconElement, Image, ImageSource, div, image, row, stack};
use primitives::avatar::{Avatar, Fallback, ImageLoad, Status};

use crate::theme::{ColorRole, Tone, use_theme};

/// The three sizes from the avatar component.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum AvatarSize {
    /// A 24 px avatar with an 8 px status dot.
    Sm,
    /// A 32 px avatar with a 10 px status dot.
    #[default]
    Default,
    /// A 40 px avatar with a 12 px status dot.
    Lg,
}

impl AvatarSize {
    fn diameter(self) -> f32 {
        match self {
            Self::Sm => 24.0,
            Self::Default => 32.0,
            Self::Lg => 40.0,
        }
    }
}

/// The scope for adding an image, fallback or badge to an avatar.
/// Parts belong to their own frame.
///
/// ```compile_fail
/// shadcn::avatar(|outer| {
///     shadcn::avatar(|inner| std::mem::swap(outer, inner));
/// });
/// ```
pub struct AvatarParts<'s> {
    brand: crate::part::Brand<'s>,
    parts: Vec<Element>,
    badges: Vec<Div>,
    size: AvatarSize,
}

/// A status dot. Use the style builders to customize its background.
pub struct AvatarBadge {
    dot: Div,
    size: AvatarSize,
}

impl AvatarBadge {
    /// Place an 8 px glyph inside the dot. Small avatars show only the dot.
    #[must_use]
    pub fn icon(mut self, icon: IconElement) -> Self {
        if self.size != AvatarSize::Sm {
            self.dot = self.dot.child(icon.size(8.0));
        }
        self
    }
}

impl Fluent for AvatarBadge {}
impl Styled for AvatarBadge {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.dot.style_and_bindings()
    }
}

impl AvatarParts<'_> {
    /// Place a status dot at the bottom right. The small size hides the icon.
    /// The decorator can change the dot's fill, including for a theme switch.
    pub fn badge(&mut self, decorate: impl FnOnce(AvatarBadge) -> AvatarBadge) {
        let theme = use_theme();
        let diameter = match self.size {
            AvatarSize::Sm => 8.0,
            AvatarSize::Default => 10.0,
            AvatarSize::Lg => 12.0,
        };
        let dot = div()
            .named("avatar-badge")
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .size(diameter)
            .radius(9999.0)
            .background(theme.bind_ink(Tone::role(ColorRole::Primary)))
            .text_color(theme.bind_ink(Tone::role(ColorRole::PrimaryForeground)))
            .ring(move || Ring::new(2.0, theme.color(ColorRole::Background)));
        self.badges.push(decorate(AvatarBadge { dot, size: self.size }).dot);
    }

    /// A decoded image, a missing source, or a known load state.
    pub fn image(&mut self, load: impl Into<ImageLoad>) {
        let load = load.into();
        self.image_with(move || load.clone(), |_| {}, |image| image);
    }

    /// Follow a changing image load, report status transitions and style the picture.
    pub fn image_with(
        &mut self,
        load: impl Fn() -> ImageLoad + Clone + 'static,
        on_status: impl Fn(Status) + Clone + 'static,
        decorate: impl Fn(Image) -> Image + Clone + 'static,
    ) {
        self.parts.push(
            once::component(move || {
                let Some(avatar) = gui::use_context::<Avatar>() else {
                    return Element::Empty;
                };
                let part = avatar.image(load, on_status);
                dynamic_view(
                    move || Picture(part.source()),
                    move |key| {
                        key.0.clone().map(|source| {
                            decorate(image(source).named("avatar-image").aspect_ratio(1.0).size(pct(100.0)))
                        })
                    },
                )
                .into_element()
            })
            .into_element(),
        );
    }

    /// Initials while the picture is missing.
    pub fn fallback(&mut self, initials: impl Into<String>) {
        self.fallback_with(initials, None, |node| node);
    }

    /// Show the styled fallback once its delay has elapsed.
    pub fn fallback_with(
        &mut self,
        initials: impl Into<String>,
        delay: Option<Duration>,
        decorate: impl Fn(Div) -> Div + Clone + 'static,
    ) {
        let initials = initials.into();
        let step = match self.size {
            AvatarSize::Sm => crate::theme::TextStep::Xs,
            AvatarSize::Default | AvatarSize::Lg => crate::theme::TextStep::Sm,
        };
        self.parts.push(
            once::component(move || {
                let Some(avatar) = gui::use_context::<Avatar>() else {
                    return Element::Empty;
                };
                let state = Fallback::new(delay, move || avatar.status());
                let theme = use_theme();
                show(
                    move || state.shown(),
                    move || {
                        decorate(
                            div()
                                .named("avatar-fallback")
                                .background(theme.bind_ink(Tone::role(ColorRole::Muted)))
                                .provide_content(move || {
                                    let metrics = theme.type_scale().get(step);
                                    gui::style::ContentStyle::default()
                                        .color(Some(theme.color(ColorRole::MutedForeground)))
                                        .text(
                                            gui::style::TextStyle::default()
                                                .size(Some(metrics.size))
                                                .line_height(Some(gui::style::LineHeight::Px(metrics.line_height))),
                                        )
                                })
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .size(pct(100.0))
                                .radius(9999.0)
                                .child(initials.clone()),
                        )
                    },
                )
                .into_element()
            })
            .into_element(),
        );
    }
}

// ImageSource compares by allocation identity, an equivalence relation.
#[derive(Clone, Debug, PartialEq)]
struct Picture(Option<ImageSource>);
impl Eq for Picture {}

/// The styled frame of an avatar.
pub struct AvatarRoot {
    frame: Div,
    size: AvatarSize,
}

impl Fluent for AvatarRoot {}
impl Styled for AvatarRoot {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.frame.style_and_bindings()
    }
}
impl IntoElement for AvatarRoot {
    fn into_element(self) -> Element {
        once::component(move || {
            gui::provide(Avatar::new());
            self.frame
        })
        .named("avatar")
        .into_element()
    }
}

/// Build this avatar's image and fallback through its part scope.
pub fn avatar(build: impl for<'s> FnOnce(&mut AvatarParts<'s>)) -> AvatarRoot {
    avatar_sized(AvatarSize::Default, build)
}

/// Build an avatar whose frame and badge share a size.
pub fn avatar_sized(size: AvatarSize, build: impl for<'s> FnOnce(&mut AvatarParts<'s>)) -> AvatarRoot {
    let mut scope = AvatarParts {
        parts: Vec::new(),
        badges: Vec::new(),
        size,
        brand: Default::default(),
    };
    build(&mut scope);
    let picture = stack(|lay| {
        for part in scope.parts {
            lay.matching(part);
        }
    })
    .overflow(Overflow::Hidden)
    .radius(9999.0);
    let frame = if scope.badges.is_empty() {
        picture
    } else {
        // Clip the picture to its circle while letting the status dot and its ring paint outside it.
        stack(|lay| {
            lay.matching(picture);
            let end = Edge::End(Offset::ZERO);
            for badge in scope.badges {
                lay.overlay(Anchor { x: end, y: end }, badge);
            }
        })
        .radius(9999.0)
    };
    AvatarRoot {
        frame: frame.named("avatar").size(size.diameter()).flex_shrink(0.0),
        size,
    }
}

enum GroupMember {
    Avatar(Element),
    Count(Element),
}

/// Members of an overlapping avatar group.
pub struct AvatarGroupParts<'s> {
    brand: crate::part::Brand<'s>,
    members: Vec<GroupMember>,
    count_size: AvatarSize,
}

impl AvatarGroupParts<'_> {
    /// Add an avatar with the group's background-coloured ring.
    pub fn avatar(&mut self, avatar: AvatarRoot) {
        // In the sheets the group's small-size rule follows its large-size rule.
        self.count_size = match (self.count_size, avatar.size) {
            (AvatarSize::Sm, _) | (_, AvatarSize::Sm) => AvatarSize::Sm,
            (AvatarSize::Lg, _) | (_, AvatarSize::Lg) => AvatarSize::Lg,
            _ => AvatarSize::Default,
        };
        let theme = use_theme();
        let avatar = avatar
            .when(!self.members.is_empty(), |a| a.margin_start(-8.0))
            .ring(move || Ring::new(2.0, theme.color(ColorRole::Background)));
        self.members.push(GroupMember::Avatar(avatar.into_element()));
    }

    /// Add a count label such as `"+3"`, or an icon. Its size follows the group's avatars.
    pub fn count(&mut self, content: impl IntoElement) {
        self.members.push(GroupMember::Count(content.into_element()));
    }
}

/// Build an overlapping group of avatars and count indicators.
pub fn avatar_group(build: impl for<'s> FnOnce(&mut AvatarGroupParts<'s>)) -> Div {
    let mut group = AvatarGroupParts {
        brand: Default::default(),
        members: Vec::new(),
        count_size: AvatarSize::Default,
    };
    build(&mut group);
    let diameter = group.count_size.diameter();
    row(|lay| {
        for (index, member) in group.members.into_iter().enumerate() {
            match member {
                GroupMember::Avatar(node) => {
                    lay.hug(node);
                }
                GroupMember::Count(content) => {
                    let theme = use_theme();
                    let design = crate::use_design();
                    let text = theme.bind_text(move || design.text().body);
                    lay.hug(
                        div()
                            .named("avatar-group-count")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .size(diameter)
                            .flex_shrink(0.0)
                            .radius(9999.0)
                            .when(index > 0, |d| d.margin_start(-8.0))
                            .background(theme.bind_ink(Tone::role(ColorRole::Muted)))
                            .text_color(theme.bind_ink(Tone::role(ColorRole::MutedForeground)))
                            .provide_content(move || text().icon_size(Some(diameter / 2.0)))
                            .ring(move || Ring::new(2.0, theme.color(ColorRole::Background)))
                            .child(content),
                    );
                }
            }
        }
    })
    .named("avatar-group")
}

#[cfg(test)]
mod tests {
    use super::*;
    use gui::inspect::OUTSIDE;
    use gui::{Icon, Scenario, icon};

    #[test]
    fn fallback_initials_follow_size_and_muted_ink_in_both_schemes() {
        use crate::theme::Scheme;

        let mut scene = Scenario::measuring(
            || {
                row(|lay| {
                    lay.hug(avatar_sized(AvatarSize::Sm, |a| a.fallback("SM")));
                    lay.hug(avatar(|a| a.fallback("DF")));
                })
                .into_element()
            },
            120,
            60,
            1.0,
        )
        .expect("mount fallbacks");
        let theme = use_theme();
        for scheme in [Scheme::Light, Scheme::Dark] {
            scene.act("set design and scheme", || {
                crate::use_design().set(crate::design::NOVA);
                theme.update(|t| t.scheme = scheme);
            });
            scene.settle().expect("settle fallbacks");
            for (label, expected) in [("SM", 12.0), ("DF", 14.0)] {
                let text = scene
                    .last()
                    .walk()
                    .find_map(|n| match &n.content {
                        gui::layout::Content::Text { content, text, .. } if content.as_ref() == label => Some(text),
                        _ => None,
                    })
                    .expect("initials");
                assert_eq!(
                    (text.size, text.color),
                    (expected, theme.color(ColorRole::MutedForeground))
                );
            }
        }
    }

    #[test]
    fn status_badges_use_the_avatar_corner_and_hide_the_small_icon() {
        let mut scene = Scenario::measuring(
            || {
                row(|lay| {
                    for size in [AvatarSize::Sm, AvatarSize::Default, AvatarSize::Lg] {
                        let mut avatar = avatar_sized(size, |parts| {
                            parts.fallback("AB");
                            parts.badge(|dot| {
                                dot.icon(icon(Icon::Plus).named("status-glyph"))
                                    .when(size == AvatarSize::Sm, |d| {
                                        d.background(use_theme().bind_ink(Tone::role(ColorRole::Secondary)))
                                    })
                            });
                        });
                        avatar.frame = avatar.frame.named("badge-host");
                        lay.hug(avatar);
                    }
                })
                .into_element()
            },
            180,
            60,
            1.0,
        )
        .expect("mount badges");
        scene.settle().expect("settled badges");
        let nodes = &scene.last().walk().cloned().collect::<Vec<_>>();
        let hosts: Vec<_> = nodes.iter().filter(|n| n.name == Some("badge-host")).collect();
        let dots: Vec<_> = nodes.iter().filter(|n| n.name == Some("avatar-badge")).collect();
        assert_eq!((hosts.len(), dots.len()), (3, 3));
        let theme = use_theme();
        for ((host, dot), (frame, diameter, role)) in hosts.iter().zip(dots).zip([
            (24.0, 8.0, ColorRole::Secondary),
            (32.0, 10.0, ColorRole::Primary),
            (40.0, 12.0, ColorRole::Primary),
        ]) {
            let outer = host.bounds(OUTSIDE);
            let badge = dot.bounds(OUTSIDE);
            assert_eq!((outer.width, outer.height), (frame, frame));
            assert_eq!((badge.width, badge.height), (diameter, diameter));
            assert_eq!((badge.right(), badge.bottom()), (outer.right(), outer.bottom()));
            assert_eq!(dot.look.background, Some(theme.color(role)));
            assert_eq!(dot.look.ring, Some(Ring::new(2.0, theme.color(ColorRole::Background))));
        }
        let glyphs: Vec<_> = nodes
            .iter()
            .filter(|n| n.name == Some("status-glyph"))
            .map(|n| n.bounds(OUTSIDE).width)
            .collect();
        assert_eq!(glyphs, [8.0, 8.0]);
    }

    #[test]
    fn group_count_uses_the_member_sizes_and_accepts_labels_and_icons() {
        let mut scene = Scenario::measuring(
            || {
                gui::column(|lay| {
                    for sizes in [
                        &[AvatarSize::Default][..],
                        &[AvatarSize::Lg][..],
                        &[AvatarSize::Lg, AvatarSize::Sm][..],
                    ] {
                        lay.hug(avatar_group(|group| {
                            group.count(icon(Icon::Plus).named("count-glyph"));
                            for &size in sizes {
                                group.avatar(avatar_sized(size, |parts| parts.fallback("AB")));
                            }
                            group.count("+3");
                        }));
                    }
                })
                .into_element()
            },
            300,
            160,
            1.0,
        )
        .expect("mount counts");
        scene.settle().expect("settled counts");
        assert!(scene.locate("+3").is_ok());
        let nodes = &scene.last().walk().cloned().collect::<Vec<_>>();
        let counts: Vec<_> = nodes.iter().filter(|n| n.name == Some("avatar-group-count")).collect();
        let theme = use_theme();
        assert_eq!(counts.len(), 6);
        for (n, diameter) in counts.iter().zip([32.0, 32.0, 40.0, 40.0, 24.0, 24.0]) {
            let bounds = n.bounds(OUTSIDE);
            assert_eq!((bounds.width, bounds.height), (diameter, diameter));
            assert_eq!(n.look.background, Some(theme.color(ColorRole::Muted)));
            assert_eq!(n.look.ring, Some(Ring::new(2.0, theme.color(ColorRole::Background))));
        }
        let glyphs: Vec<_> = nodes
            .iter()
            .filter(|n| n.name == Some("count-glyph"))
            .map(|n| n.bounds(OUTSIDE).width)
            .collect();
        assert_eq!(glyphs, [16.0, 20.0, 12.0]);
        for ([first, last], distance) in counts.as_chunks::<2>().0.iter().zip([48.0, 64.0, 64.0]) {
            assert_eq!(last.bounds(OUTSIDE).x - first.bounds(OUTSIDE).x, distance);
        }
        let labels = |scene: &Scenario| {
            scene
                .last()
                .walk()
                .filter_map(|n| match &n.content {
                    gui::layout::Content::Text { content, text, .. } if content.as_ref() == "+3" => {
                        Some((n.id, text.size))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let initial = labels(&scene);
        assert_eq!(initial.len(), 3);
        assert!(initial.iter().all(|(_, px)| *px == 14.0));
        scene.act("switch to Lyra", || crate::use_design().set(crate::design::LYRA));
        scene.settle().expect("updated counts");
        let expected: Vec<_> = initial.into_iter().map(|(id, _)| (id, 12.0)).collect();
        assert_eq!(labels(&scene), expected);
    }
}
