//! The theme in scope, as reactive groups (ADR-0022, research §7.12): one node per field of [`Theme`], each a
//! computed of the whole value with equality cutoff, so writing a whole theme wakes only the bindings that read a
//! group it changed (Flutter's `InheritedModel` aspects). A subtree's override is a computed of the enclosing theme,
//! so an app-wide change still reaches it.

use std::ops::Deref;
use std::rc::Rc;

use gui::color::Oklch;
use gui::style::{FontFamily, Shadows};
use gui::value::{FixedOr, Group, Grouped};
use gui::{Color, ComponentElement, Computed, IntoElement, Signal, detached, provide, use_context};

use super::{
    ColorRole, FontWeights, Fonts, Menu, MenuAccent, Palette, Palettes, Scheme, ShadowScale, ShadowStep, Theme, Tone,
    TypeScale,
};
use crate::design::{Case, Corner, Design, DesignHandle, FontRole, Leading, TextRole, TextSize, Tracking};
use crate::icons::IconSet;

/// The radius `rounded-full` draws: CSS's `calc(infinity * 1px)`, which `gui` shrinks to a stadium.
const FULL: f32 = 9999.0;

/// A whole value in scope: the app's own, written by hand, or a subtree's, computed from the one around it.
pub(crate) enum Whole<T: 'static> {
    Root(Signal<T>),
    Derived(Computed<T>),
}

impl<T: 'static> Clone for Whole<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Whole<T> {}

impl<T: 'static> Whole<T> {
    /// Borrow the value, subscribing the running reader.
    pub(crate) fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        match self {
            Self::Root(s) => s.with(f),
            Self::Derived(c) => c.with(f),
        }
    }
}

/// The groups of a theme in scope: computeds a closure reads, and over them the [`Group`]s a setter's mount
/// registers with ([`ThemeHandle::bind_ink`]), one tracker each for every node that reads it.
#[derive(Clone)]
struct Groups {
    root: Signal<Theme>,
    whole: Whole<Theme>,
    scheme: Computed<Scheme>,
    palettes: Computed<Palettes>,
    /// `palettes` with the menu accent applied: what inks resolve against.
    read: Computed<Palettes>,
    radius: Computed<f32>,
    fonts: Computed<Fonts>,
    type_scale: Computed<TypeScale>,
    weights: Computed<FontWeights>,
    shadows: Computed<ShadowScale>,
    menu: Computed<Menu>,
    icons: Computed<IconSet>,
    /// The scheme and its palette as read: what an ink resolves against.
    inks: Group<(Scheme, Palette)>,
    /// `--radius`: what a corner that follows it resolves against.
    corners: Group<f32>,
    /// The shadow scale.
    layers: Group<ShadowScale>,
}

impl Groups {
    fn new(root: Signal<Theme>, whole: Whole<Theme>) -> Self {
        let palettes = Computed::new(move || whole.with(|t| t.colors));
        let menu = Computed::new(move || whole.with(|t| t.menu));
        let accent = Computed::new(move || menu.with(|m| m.accent));
        // The mode stops here at equality, so the system is read again only when the mode or the system changed.
        let mode = Computed::new(move || whole.with(|t| t.mode));
        let scheme = Computed::new(move || mode.get().scheme());
        let read = Computed::new(move || match accent.get() {
            MenuAccent::Subtle => palettes.get(),
            MenuAccent::Bold => palettes.with(|p| p.bold()),
        });
        let radius = Computed::new(move || whole.with(|t| t.radius));
        let shadows = Computed::new(move || whole.with(|t| t.shadows.clone()));
        Self {
            root,
            whole,
            scheme,
            palettes,
            read,
            radius,
            fonts: Computed::new(move || whole.with(|t| t.fonts)),
            type_scale: Computed::new(move || whole.with(|t| t.type_scale)),
            weights: Computed::new(move || whole.with(|t| t.weights)),
            shadows,
            menu,
            icons: Computed::new(move || whole.with(|t| t.icons)),
            inks: Group::new(move || {
                let s = scheme.get();
                (s, read.with(|p| *p.get(s)))
            }),
            corners: Group::new(move || radius.get()),
            layers: Group::new(move || shadows.get()),
        }
    }
}

/// The theme in scope: a `Copy` handle a binding captures. Each read subscribes the running reader to the one group
/// it needs: [`Self::ink`] to the scheme and colours, [`Self::corner`] to the radius, [`Self::text`] to the type
/// scale and fonts, [`Self::shadow`] to the shadows.
#[derive(Clone, Copy)]
pub struct ThemeHandle(Signal<Groups>);

impl std::fmt::Debug for ThemeHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ThemeHandle")
    }
}

impl ThemeHandle {
    pub(crate) fn provider_free() -> Self {
        DEFAULT.with(|t| *t)
    }

    fn root(theme: Theme) -> Self {
        let root = Signal::labeled("theme", theme);
        Self(Signal::new(Groups::new(root, Whole::Root(root))))
    }

    fn derived(root: Signal<Theme>, whole: Computed<Theme>) -> Self {
        Self(Signal::new(Groups::new(root, Whole::Derived(whole))))
    }

    /// What `f` takes of the groups (one field, not the whole), untracked.
    fn groups<R>(self, f: impl FnOnce(&Groups) -> R) -> R {
        if self.0.is_alive() {
            self.0.with_untracked(f)
        } else {
            DEFAULT.with(|d| d.0.with_untracked(f))
        }
    }

    /// The whole theme in scope (subscribing to all of it).
    #[must_use]
    pub fn get(self) -> Theme {
        self.groups(|g| g.whole).with(Theme::clone)
    }

    /// Write the app's theme. Each group stops at equality cutoff, so only what changed reruns; a subtree's override
    /// applies again on top.
    pub fn set(self, theme: Theme) {
        if self.0.is_alive() {
            self.groups(|g| g.root).set(theme);
        }
    }

    /// Change the app's theme in place: `theme.update(|t| t.mode = t.mode.toggled())`.
    pub fn update(self, f: impl FnOnce(&mut Theme)) {
        if !self.0.is_alive() {
            return;
        }
        let root = self.groups(|g| g.root);
        let mut theme = root.get_untracked();
        f(&mut theme);
        if self.0.is_alive() {
            root.set(theme);
        }
    }

    /// Whether the theme is light or dark now, tracked: the one the app chose, or the system's ([`super::ThemeMode`]).
    #[must_use]
    pub fn scheme(self) -> Scheme {
        self.groups(|g| g.scheme).get()
    }

    /// The palettes as the theme writes them.
    #[must_use]
    pub fn palettes(self) -> Palettes {
        self.groups(|g| g.palettes).get()
    }

    /// The palette of the scheme in scope, as read (the menu accent applied).
    #[must_use]
    pub fn palette(self) -> Palette {
        let (scheme, read) = self.groups(|g| (g.scheme, g.read));
        let scheme = scheme.get();
        read.with(|p| *p.get(scheme))
    }

    /// `--radius`, in logical pixels.
    #[must_use]
    pub fn radius(self) -> f32 {
        self.groups(|g| g.radius).get()
    }

    /// Read the font families selected by the current theme.
    #[must_use]
    pub fn fonts(self) -> Fonts {
        self.groups(|g| g.fonts).get()
    }

    /// Read the text sizes and line heights selected by the current theme.
    #[must_use]
    pub fn type_scale(self) -> TypeScale {
        self.groups(|g| g.type_scale).get()
    }

    /// Read the weight the current theme draws for each weight text asks for.
    #[must_use]
    pub fn weights(self) -> FontWeights {
        self.groups(|g| g.weights).get()
    }

    /// Read the elevations used by surfaces in the current theme.
    #[must_use]
    pub fn shadows(self) -> ShadowScale {
        self.groups(|g| g.shadows).get()
    }

    /// Read the theme's menu appearance settings.
    #[must_use]
    pub fn menu(self) -> Menu {
        self.groups(|g| g.menu).get()
    }

    /// Read the selected family of component icons.
    #[must_use]
    pub fn icons(self) -> IconSet {
        self.groups(|g| g.icons).get()
    }

    /// `tone` in the scheme in scope, kept in OKLCH; [`super::Ink::Content`] is `content`.
    #[must_use]
    pub fn oklch_on(self, tone: Tone, content: Oklch) -> Oklch {
        let (scheme, read) = self.groups(|g| (g.scheme, g.read));
        let scheme = scheme.get();
        read.with(|p| tone.get(scheme).resolve(p.get(scheme), content))
    }

    /// `tone` in the scheme in scope, kept in OKLCH, with the palette's `foreground` as the content colour.
    #[must_use]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn oklch(self, tone: Tone) -> Oklch {
        let (scheme, read) = self.groups(|g| (g.scheme, g.read));
        let scheme = scheme.get();
        read.with(|p| {
            let palette = p.get(scheme);
            tone.get(scheme).resolve(palette, palette.foreground)
        })
    }

    /// `tone` painted, in the scheme in scope; [`super::Ink::Content`] is the palette's `foreground`.
    #[must_use]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn ink(self, tone: Tone) -> Color {
        self.oklch(tone).into()
    }

    /// `tone` painted, with `content` as the enclosing content colour.
    #[must_use]
    pub fn ink_on(self, tone: Tone, content: Oklch) -> Color {
        self.oklch_on(tone, content).into()
    }

    /// The token `role`, painted, in the scheme in scope.
    #[must_use]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn color(self, role: ColorRole) -> Color {
        self.ink(Tone::role(role))
    }

    /// [`Self::ink`] as a setter's value (`.background(theme.bind_ink(tone))`): each node it is mounted on
    /// registers with the theme's colour group, with no tracker of its own, and runs again only when the scheme
    /// or the palette changes. A closure that reads the theme (`move || theme.ink(tone)`) still works, under a
    /// tracker of its own.
    #[must_use]
    #[track_caller]
    pub fn bind_ink(self, tone: Tone) -> Grouped<(Scheme, Palette), impl Fn(&(Scheme, Palette)) -> Color + Clone> {
        self.groups(|g| g.inks.clone())
            .map(move |(scheme, palette)| Color::from(tone.get(*scheme).resolve(palette, palette.foreground)))
    }

    /// [`Self::corner`] as a setter's value: a corner that follows the theme's radius registers with its radius
    /// group; another is a plain value, registering nowhere.
    #[must_use]
    #[track_caller]
    pub fn bind_corner(self, corner: Corner) -> FixedOr<f32, Grouped<f32, impl Fn(&f32) -> f32 + Clone>> {
        if let Corner::None | Corner::Px(_) | Corner::Full = corner {
            return FixedOr::Fixed(corner_of(corner, 0.0));
        }
        FixedOr::Source(
            self.groups(|g| g.corners.clone())
                .map(move |&radius| corner_of(corner, radius)),
        )
    }

    /// [`Self::shadow`] as a setter's value: registers with the theme's shadow group; [`ShadowStep::None`] is a
    /// plain value, registering nowhere.
    #[must_use]
    #[track_caller]
    pub fn bind_shadow(
        self,
        step: ShadowStep,
    ) -> FixedOr<Shadows, Grouped<ShadowScale, impl Fn(&ShadowScale) -> Shadows + Clone>> {
        if step == ShadowStep::None {
            return FixedOr::Fixed(Shadows::new());
        }
        FixedOr::Source(self.groups(|g| g.layers.clone()).map(move |scale| scale.get(step)))
    }

    /// The radius `corner` draws, in logical pixels. Only a corner that follows the theme's radius reads it.
    #[must_use]
    pub fn corner(self, corner: Corner) -> f32 {
        match corner {
            Corner::None | Corner::Px(_) | Corner::Full => corner_of(corner, 0.0),
            Corner::Step(_) | Corner::Plus(..) | Corner::Capped(..) => corner_of(corner, self.radius()),
        }
    }

    /// The family of `role`.
    #[must_use]
    pub fn font(self, role: FontRole) -> FontFamily {
        let fonts = self.fonts();
        match role {
            FontRole::Sans => fonts.sans,
            FontRole::Heading => fonts.heading_family(),
            FontRole::Mono => fonts.mono,
        }
    }

    /// `role`'s text, resolved against the type scale and fonts.
    #[must_use]
    pub fn text(self, role: TextRole) -> TextStyle {
        let scale = self.type_scale();
        let (size, step_line) = match role.size {
            TextSize::Step(s) => {
                let step = scale.get(s);
                (step.size, step.line_height)
            }
            TextSize::Px(px) => (px, px * scale.leading.normal),
        };
        let line_height = match role.leading {
            Leading::Step => step_line,
            Leading::Normal => size * scale.leading.normal,
            Leading::Relaxed => size * scale.leading.relaxed,
            Leading::Snug => size * scale.leading.snug,
            Leading::None => size,
        };
        let t = scale.tracking;
        TextStyle {
            size,
            line_height,
            weight: self.weights().drawn(role.weight),
            tracking: match role.tracking {
                Tracking::Tighter => t.tighter,
                Tracking::Tight => t.tight,
                Tracking::Normal => t.normal,
                Tracking::Wide => t.wide,
                Tracking::Wider => t.wider,
                Tracking::Widest => t.widest,
            },
            family: self.font(role.font),
            uppercase: role.case == Case::Upper,
        }
    }

    /// Provide a role on a fresh node, before the component adds colour, wrapping or icon size.
    pub(crate) fn bind_text(self, role: impl Fn() -> TextRole + 'static) -> impl Fn() -> gui::style::ContentStyle {
        move || {
            let mut content = gui::style::ContentStyle::default();
            self.text(role()).apply_to(&mut content.text);
            content
        }
    }

    /// The layers of the shadow step `step`; none for [`ShadowStep::None`], without reading the scale.
    #[must_use]
    pub fn shadow(self, step: ShadowStep) -> Shadows {
        if step == ShadowStep::None {
            return Shadows::new();
        }
        self.groups(|g| g.shadows).with(|s| s.get(step))
    }

    /// The painted palette of the scheme in scope and whether it is dark: what render reads today ([`super::theme`]).
    #[must_use]
    pub fn colors(self) -> Colors {
        let scheme = self.scheme();
        Colors {
            dark: scheme.is_dark(),
            palette: self.palette().painted(),
        }
    }
}

/// The radius `corner` draws against the theme's `--radius` of `radius`.
fn corner_of(corner: Corner, radius: f32) -> f32 {
    match corner {
        Corner::None => 0.0,
        Corner::Px(px) => px,
        Corner::Full => FULL,
        Corner::Step(s) => s.of(radius),
        Corner::Plus(s, px) => (s.of(radius) + px).max(0.0),
        Corner::Capped(s, px) => s.of(radius).min(px),
    }
}

/// Text of a role, resolved: what a text node's setters take.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextStyle {
    /// Text size in logical pixels for this typography role.
    pub size: f32,
    /// Distance between consecutive baselines in logical pixels.
    pub line_height: f32,
    /// Font weight used when shaping text in this role.
    pub weight: u16,
    /// Letter spacing, in em.
    pub tracking: f32,
    /// Font family used for this typography role.
    pub family: FontFamily,
    /// Whether text should be displayed in uppercase.
    pub uppercase: bool,
}

impl TextStyle {
    pub(crate) fn apply_to(self, text: &mut gui::style::TextStyle) {
        text.size = Some(self.size);
        text.line_height = Some(gui::style::LineHeight::Px(self.line_height));
        text.weight = Some(self.weight);
        text.tracking = Some(self.tracking);
        text.family = Some(self.family);
        // An ordinary role inherits. A case set on caller-supplied text takes precedence.
        text.case = text.case.or(self.uppercase.then_some(gui::style::TextCase::Upper));
    }
}

/// The painted palette of a scheme and whether it is dark, as a render reads it ([`super::theme`]): token by name
/// (`t.border`, through `Deref` to its [`Palette`]) and `t.dark`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Colors {
    /// Whether the resolved colours use the dark scheme.
    pub dark: bool,
    /// Resolved role colours available within this scope.
    pub palette: Palette<Color>,
}

impl Deref for Colors {
    type Target = Palette<Color>;
    fn deref(&self) -> &Palette<Color> {
        &self.palette
    }
}

gui::engine_local! {
    /// The theme read where none is installed: neutral, light. Made once per thread, owned by nothing.
    [Shared("a handle to signals made outside any cold frame, in the live arena")]
    static DEFAULT: ThemeHandle = detached(|| ThemeHandle::root(Theme::default()));
}

/// The theme in scope: the nearest [`with_theme`] above, else the one [`install`]ed, else neutral and light.
#[must_use]
pub fn use_theme() -> ThemeHandle {
    use_context::<ThemeHandle>().unwrap_or_else(|| DEFAULT.with(|d| *d))
}

/// Make `theme` and `design` the app's (or, in an instance, its subtree's): each a writable value split into
/// groups. The handles it returns write them: `theme.update(|t| t.mode = ThemeMode::Dark)`.
pub fn install(theme: Theme, design: Design) -> (ThemeHandle, DesignHandle) {
    let t = ThemeHandle::root(theme);
    let d = DesignHandle::root(design);
    provide(t);
    provide(d);
    crate::item::ItemStyles::provide(t, d);
    (t, d)
}

/// A child built after its provider installs the override. A component
/// description already delays its own setup until it mounts.
pub trait ScopeBody<Kind> {
    /// Convert the supplied content into a reusable builder for the themed subtree.
    fn into_builder(self) -> impl FnOnce() -> gui::Element + Clone + 'static;
}

impl ScopeBody<()> for ComponentElement {
    fn into_builder(self) -> impl FnOnce() -> gui::Element + Clone + 'static {
        let child = self.into_element();
        move || child
    }
}

impl<E: IntoElement, F: FnOnce() -> E + Clone + 'static> ScopeBody<fn() -> E> for F {
    fn into_builder(self) -> impl FnOnce() -> gui::Element + Clone + 'static {
        move || self().into_element()
    }
}

/// `child` under the theme around it edited by `edit` (`with_theme(|t| t.mode = ThemeMode::Dark, || menu())`): a
/// computed of the enclosing theme, so a change to the app's theme reaches the subtree with the edit applied again.
/// The edit can read signals. The child builder runs inside the resulting scope.
///
/// ```compile_fail
/// shadcn::with_theme(|t| t.mode = shadcn::ThemeMode::Dark,shadcn::badge(shadcn::BadgeVariant::Default));
/// ```
#[must_use]
pub fn with_theme<K>(edit: impl Fn(&mut Theme) + 'static, child: impl ScopeBody<K>) -> ComponentElement {
    let edit = Rc::new(edit);
    let child = child.into_builder();
    gui::component::once::component(move || {
        let outer = use_theme();
        let whole = Computed::new(move || {
            let mut value = outer.get();
            edit(&mut value);
            value
        });
        let t = ThemeHandle::derived(outer.groups(|g| g.root), whole);
        provide(t);
        crate::item::ItemStyles::provide(t, crate::use_design());
        child()
    })
}

/// The fork tests: forks are built in debug builds only (ADR-0028, F2).
#[cfg(all(test, debug_assertions))]
mod tests {
    use super::{Scheme, use_theme};
    use crate::design::use_design;

    /// The default theme and style read first inside a cold frame are made
    /// live: the next live reader gets the same handles, and they work.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs on a fresh thread for a fresh engine; no component code"
    )]
    fn the_defaults_read_first_in_a_cold_frame_are_live_ones() {
        std::thread::spawn(|| {
            gui::testing::in_check(|| (use_theme().scheme(), use_design().get()));
            let (t, d) = (use_theme(), use_design());
            t.update(|t| t.mode = Scheme::Dark.into());
            assert_eq!(t.scheme(), Scheme::Dark, "the theme works");
            let before = d.get();
            d.set(before.clone());
            assert!(d.get() == before, "the style works");
        })
        .join()
        .expect("the thread ends");
    }
}
