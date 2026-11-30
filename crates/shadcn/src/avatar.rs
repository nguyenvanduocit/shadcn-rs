//! Avatar shows a decoded picture, or its fallback while the picture is missing.
use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::{Div, Element, Image, ImageSource, div, image, stack};
use primitives::avatar::{Avatar, Fallback, ImageLoad, Status};

use crate::theme::{ColorRole, Tone, use_theme};

/// The only place an image or fallback can be added to an avatar.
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
}

impl AvatarParts<'_> {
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
pub struct AvatarRoot(Div);

impl Fluent for AvatarRoot {}
impl Styled for AvatarRoot {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.0.style_and_bindings()
    }
}
impl IntoElement for AvatarRoot {
    fn into_element(self) -> Element {
        once::component(move || {
            gui::provide(Avatar::new());
            self.0
        })
        .named("avatar")
        .into_element()
    }
}

/// Build this avatar's image and fallback through its part scope.
pub fn avatar(build: impl for<'s> FnOnce(&mut AvatarParts<'s>)) -> AvatarRoot {
    let mut scope = AvatarParts {
        parts: Vec::new(),
        brand: Default::default(),
    };
    build(&mut scope);
    AvatarRoot(
        stack(|lay| {
            for part in scope.parts {
                lay.matching(part);
            }
        })
        .named("avatar")
        .size(32.0)
        .flex_shrink(0.0)
        .overflow(Overflow::Hidden)
        .radius(9999.0),
    )
}
