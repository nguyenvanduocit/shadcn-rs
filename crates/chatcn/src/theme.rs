//! chatcn's tokens: the colours, gray ramp, status colours and radii every element reads, as one `Copy` value
//! ([`ChatcnTokens`]) read through [`use_chatcn`].
//!
//! The tokens come from a source ([`ChatcnTheme`]): the shadcn theme in scope (the default, so the kit follows the
//! app's palette), or one of the ten presets. Either way the light or dark half is the shadcn theme's scheme, so a
//! scheme switch re-reads every binding that read a token. Status colours are the same in every source.
//!
//! [`Preset::Ink`] holds the kit's own values (the `--chatcn-*` variables of the site's stylesheet,
//! `references/chatcn-docs/css/`); the other presets tint its gray ramp and set an accent.
//!
//! ```ignore
//! let c = use_chatcn();
//! div().text_color(move || c.get().fg_muted).radius(move || c.get().radius.lg)
//! ```

use gui::color::Oklch;
use gui::{Color, ComponentElement, IntoElement, Signal, provide, use_context};
use shadcn::theme::{Palette, Scheme, ThemeHandle, use_theme};

/// The ten presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Preset {
    /// Neutral grays and an ink accent: the kit's own look.
    #[default]
    Ink,
    /// Cool blue grays with an ink accent.
    Slate,
    /// A clear blue for buttons and focus on neutral grays.
    Cobalt,
    /// Teal accents on cool grays, softer corners.
    Lagoon,
    /// Sage grays and a deep green for primary actions.
    Forest,
    /// Warm green grays with an ink accent.
    Olive,
    /// Paper warm grays and an amber accent.
    Sand,
    /// Terracotta buttons on warm grays, round corners.
    Clay,
    /// Mauve grays and a muted plum accent.
    Plum,
    /// Darker secondary text, stronger hairlines, square corners.
    Contrast,
}

impl Preset {
    /// Every preset, in the order a picker lists them.
    pub const ALL: [Self; 10] = [
        Self::Ink,
        Self::Slate,
        Self::Cobalt,
        Self::Lagoon,
        Self::Forest,
        Self::Olive,
        Self::Sand,
        Self::Clay,
        Self::Plum,
        Self::Contrast,
    ];

    /// Its name, lower case (`"forest"`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ink => "ink",
            Self::Slate => "slate",
            Self::Cobalt => "cobalt",
            Self::Lagoon => "lagoon",
            Self::Forest => "forest",
            Self::Olive => "olive",
            Self::Sand => "sand",
            Self::Clay => "clay",
            Self::Plum => "plum",
            Self::Contrast => "contrast",
        }
    }

    /// The preset named `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    const fn spec(self) -> Spec {
        const INK: Spec = Spec {
            tint: (0.0, 0.0),
            accent: None,
            primary: None,
            radius: 1.0,
            contrast: false,
        };
        match self {
            Self::Ink => INK,
            Self::Slate => Spec {
                tint: (0.014, 255.0),
                ..INK
            },
            Self::Cobalt => Spec {
                accent: Some(([0.55, 0.2, 262.0], [0.72, 0.18, 262.0])),
                primary: Some(([0.55, 0.2, 262.0], [0.72, 0.18, 262.0])),
                ..INK
            },
            Self::Lagoon => Spec {
                tint: (0.01, 220.0),
                accent: Some(([0.6, 0.11, 195.0], [0.76, 0.11, 195.0])),
                radius: 1.25,
                ..INK
            },
            Self::Forest => Spec {
                tint: (0.012, 150.0),
                primary: Some(([0.45, 0.09, 152.0], [0.72, 0.11, 152.0])),
                accent: Some(([0.45, 0.09, 152.0], [0.72, 0.11, 152.0])),
                ..INK
            },
            Self::Olive => Spec {
                tint: (0.012, 115.0),
                ..INK
            },
            Self::Sand => Spec {
                tint: (0.012, 75.0),
                accent: Some(([0.7, 0.15, 70.0], [0.8, 0.14, 72.0])),
                ..INK
            },
            Self::Clay => Spec {
                tint: (0.01, 50.0),
                primary: Some(([0.58, 0.14, 40.0], [0.7, 0.13, 40.0])),
                accent: Some(([0.58, 0.14, 40.0], [0.7, 0.13, 40.0])),
                radius: 1.5,
                ..INK
            },
            Self::Plum => Spec {
                tint: (0.014, 330.0),
                accent: Some(([0.5, 0.1, 330.0], [0.72, 0.1, 330.0])),
                ..INK
            },
            Self::Contrast => Spec {
                radius: 0.0,
                contrast: true,
                ..INK
            },
        }
    }
}

/// What a preset changes from ink, in OKLCH (`[l, c, h]`, light then dark).
#[derive(Clone, Copy)]
struct Spec {
    /// The gray ramp's chroma and hue.
    tint: (f32, f32),
    accent: Option<([f32; 3], [f32; 3])>,
    primary: Option<([f32; 3], [f32; 3])>,
    /// Times ink's radii.
    radius: f32,
    contrast: bool,
}

/// Where the tokens come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChatcnTheme {
    /// The shadcn theme in scope, mapped onto chatcn's tokens: the kit matches the app's palette and radius.
    #[default]
    Shadcn,
    /// One of the ten presets, light or dark as the shadcn theme's scheme is.
    Preset(Preset),
}

impl From<Preset> for ChatcnTheme {
    fn from(p: Preset) -> Self {
        Self::Preset(p)
    }
}

/// The ten steps of the gray ramp, `get(100)` (subtle fill) to `get(1000)` (primary text).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrayRamp(pub [Color; 10]);

impl GrayRamp {
    /// The step `step`: 100, 200, …, 1000 (anything else is rounded and clamped).
    #[must_use]
    pub fn get(&self, step: u16) -> Color {
        let i = usize::from(step.saturating_add(50) / 100)
            .clamp(1, 10)
            .saturating_sub(1);
        self.0.get(i).copied().unwrap_or(Color::BLACK)
    }
}

/// One status colour: the colour itself (an icon, a short label), a faint fill and a border to go with it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatusTone {
    /// The colour of the icon or label.
    pub fg: Color,
    /// A faint fill behind it.
    pub bg: Color,
    /// A border around that fill.
    pub border: Color,
}

/// The status colours, the same in every theme. Red marks failures, as an icon or a short label beside a word
/// saying so, never as a fill on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatusColors {
    /// Failure.
    pub red: StatusTone,
    /// Success.
    pub green: StatusTone,
    /// Warning, waiting.
    pub amber: StatusTone,
    /// Information, running.
    pub blue: StatusTone,
    /// Agents, special states.
    pub purple: StatusTone,
}

/// The corner radii, in logical pixels, smallest to largest.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Radii {
    /// 4 px in ink: chips, carets, small marks.
    pub xs: f32,
    /// 6 px: small controls, menu items.
    pub sm: f32,
    /// 8 px: controls.
    pub md: f32,
    /// 12 px: popups, inputs, cards.
    pub lg: f32,
    /// 16 px: large cards.
    pub xl: f32,
    /// 24 px: dialogs, composers.
    pub xxl: f32,
}

impl Radii {
    /// The corner of a box inset `padding` inside one rounded `outer`, so the two curves stay concentric.
    #[must_use]
    pub fn concentric(outer: f32, padding: f32) -> f32 {
        (outer - padding).max(0.0)
    }

    /// The scale whose `lg` is `lg`, in ink's proportions (4, 6, 8, 12, 16, 24).
    fn of(lg: f32) -> Self {
        Self {
            xs: lg / 3.0,
            sm: lg / 2.0,
            md: lg * 2.0 / 3.0,
            lg,
            xl: lg * 4.0 / 3.0,
            xxl: lg * 2.0,
        }
    }
}

/// Every token, resolved for one scheme: what a binding reads (`c.get().fg`).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChatcnTokens {
    /// Whether these are the dark scheme's.
    pub dark: bool,
    /// Primary text (`gray-1000`).
    pub fg: Color,
    /// Secondary text and icons (`gray-900`).
    pub fg_muted: Color,
    /// Tertiary text, placeholders, idle icons (`gray-800`).
    pub fg_subtle: Color,
    /// Decorative text never read on its own (`gray-700`).
    pub fg_faint: Color,
    /// Hairlines and dividers (`gray-400`).
    pub border: Color,
    /// A hairline under the pointer (`gray-500`).
    pub border_hover: Color,
    /// A stronger outline (`gray-600`).
    pub border_strong: Color,
    /// The canvas.
    pub bg: Color,
    /// A canvas a step off the page (sidebars).
    pub bg_subtle: Color,
    /// A surface raised a little off the canvas.
    pub surface: Color,
    /// Raised surfaces: white in light, a lighter gray in dark.
    pub card: Color,
    /// Code and output wells inside a card.
    pub inset: Color,
    /// A quiet fill (`gray-100`): chips, idle rows.
    pub fill: Color,
    /// That fill under the pointer (`gray-200`).
    pub fill_hover: Color,
    /// That fill pressed or selected (`gray-300`).
    pub fill_active: Color,
    /// Solid buttons and the send button.
    pub primary: Color,
    /// Text and icons on `primary`.
    pub primary_fg: Color,
    /// `primary` under the pointer.
    pub primary_hover: Color,
    /// Focus rings, selection, links, active toggles, progress.
    pub accent: Color,
    /// Text and icons on `accent`.
    pub accent_fg: Color,
    /// The dimmer behind a modal.
    pub scrim: Color,
    /// The gray ramp.
    pub gray: GrayRamp,
    /// The status colours.
    pub status: StatusColors,
    /// The radii.
    pub radius: Radii,
}

/// Ink's radii: `lg`.
const INK_RADIUS: f32 = 12.0;
/// Ink's gray ramp, light, 100 to 1000.
const RAMP_LIGHT: [u32; 10] = [
    0xf5f5f5, 0xeeeeee, 0xe8e8e8, 0xe1e1e1, 0xd1d1d1, 0xbebebe, 0x9e9e9e, 0x6a6a6a, 0x525252, 0x0a0a0a,
];
/// Ink's gray ramp, dark, 100 to 1000.
const RAMP_DARK: [u32; 10] = [
    0x151515, 0x1c1c1c, 0x232323, 0x2a2a2a, 0x383838, 0x4a4a4a, 0x636363, 0x868686, 0xa4a4a4, 0xf5f5f5,
];
/// Ink's canvases, light then dark: bg, bg-subtle, surface, card, inset.
const CANVAS: [[u32; 5]; 2] = [
    [0xffffff, 0xfafafa, 0xffffff, 0xffffff, 0xf7f7f7],
    [0x0a0a0a, 0x111111, 0x171717, 0x101010, 0x0c0c0c],
];
/// Where the shadcn-derived ramp sits between the background (0) and the foreground (1).
const RAMP_MIX: [f32; 10] = [0.04, 0.07, 0.09, 0.12, 0.18, 0.26, 0.4, 0.58, 0.68, 1.0];

impl ChatcnTokens {
    /// The tokens of `source` in `scheme`, with `palette` and `radius` the shadcn theme's.
    #[must_use]
    pub fn resolve(source: ChatcnTheme, scheme: Scheme, palette: &Palette, radius: f32) -> Self {
        let dark = scheme.is_dark();
        match source {
            ChatcnTheme::Shadcn => from_shadcn(dark, palette, radius),
            ChatcnTheme::Preset(p) => from_preset(dark, p.spec()),
        }
    }
}

/// `rgb` at `alpha / 255`.
fn hexa(rgb: u32, alpha: u8) -> Color {
    Color::hex(rgb).opacity(f32::from(alpha) / 255.0)
}

fn status(dark: bool) -> StatusColors {
    // Light: colour, fill, border; dark: colour, then the colour's base at a low alpha for the fill and border.
    let tone = |light: [u32; 3], dark_fg: u32, dark_base: u32, alphas: [u8; 2]| {
        if dark {
            StatusTone {
                fg: Color::hex(dark_fg),
                bg: hexa(dark_base, alphas[0]),
                border: hexa(dark_base, alphas[1]),
            }
        } else {
            StatusTone {
                fg: Color::hex(light[0]),
                bg: Color::hex(light[1]),
                border: Color::hex(light[2]),
            }
        }
    };
    StatusColors {
        red: tone([0xd02c2a, 0xfff1f1, 0xfdcdcc], 0xf86a6b, 0xf0555b, [0x21, 0x57]),
        green: tone([0x218041, 0xe9faee, 0xb6e5c5], 0x5bcc80, 0x4ac777, [0x1f, 0x52]),
        amber: tone([0xa75e0f, 0xfff6e3, 0xf5d6a3], 0xf3af49, 0xf0a732, [0x1f, 0x52]),
        blue: tone([0x1f6dd8, 0xeef6ff, 0xc0dafc], 0x5ba5f6, 0x4e9ff5, [0x24, 0x5c]),
        purple: tone([0x7f47c7, 0xf7f4ff, 0xe0d3fb], 0xbf93f1, 0xb682ed, [0x24, 0x5c]),
    }
}

fn scrim(dark: bool) -> Color {
    Color::BLACK.opacity(if dark { 0.6 } else { 0.32 })
}

fn from_shadcn(dark: bool, p: &Palette, radius: f32) -> ChatcnTokens {
    let (bg, fg) = (p.background, p.foreground);
    let ramp = RAMP_MIX.map(|t| Color::from(bg.mix(fg, t)));
    let step = |i: usize| ramp.get(i).copied().unwrap_or(Color::BLACK);
    ChatcnTokens {
        dark,
        fg: fg.into(),
        fg_muted: p.muted_foreground.into(),
        fg_subtle: p.muted_foreground.mix(bg, 0.3).into(),
        fg_faint: step(6),
        border: p.border.into(),
        border_hover: step(4),
        border_strong: step(5),
        bg: bg.into(),
        bg_subtle: bg.mix(p.muted, 0.4).into(),
        surface: bg.mix(p.muted, 0.5).into(),
        card: p.card.into(),
        inset: p.muted.into(),
        fill: step(0),
        fill_hover: step(1),
        fill_active: step(2),
        primary: p.primary.into(),
        primary_fg: p.primary_foreground.into(),
        primary_hover: p.primary.mix(bg, 0.12).into(),
        accent: p.ring.into(),
        accent_fg: p.primary_foreground.into(),
        scrim: scrim(dark),
        gray: GrayRamp(ramp),
        status: status(dark),
        radius: Radii::of(radius),
    }
}

fn from_preset(dark: bool, spec: Spec) -> ChatcnTokens {
    let (chroma, hue) = spec.tint;
    // Ink's value, exactly; tinted, the preset's hue at its chroma, less towards black and white.
    let tint = |rgb: u32| -> Color {
        let ink = Color::hex(rgb);
        if chroma == 0.0 {
            return ink;
        }
        let ink = ink.to_oklch();
        let weight = (1.0 - (2.0 * ink.lightness() - 1.0).abs()).max(0.25);
        ink.with_chroma(chroma * weight).with_hue(hue).into()
    };
    let ramp = (if dark { RAMP_DARK } else { RAMP_LIGHT }).map(tint);
    let step = |i: usize| ramp.get(i).copied().unwrap_or(Color::BLACK);
    let [bg, bg_subtle, surface, card, inset] = CANVAS.get(usize::from(dark)).copied().unwrap_or_default().map(tint);
    let pick = |pair: Option<([f32; 3], [f32; 3])>, ink: Color| {
        pair.map_or(ink, |(light, d)| {
            let [l, c, h] = if dark { d } else { light };
            Color::from(Oklch::new(l, c, h))
        })
    };
    let fg = step(9);
    let primary = pick(spec.primary, fg);
    let accent = pick(spec.accent, fg);
    // Text on a fill: whichever of the canvas and the ink reads better on it.
    let on = |fill: Color| -> Color { if fill.contrast(bg) >= fill.contrast(fg) { bg } else { fg } };
    let (fg_muted, border) = if spec.contrast {
        (fg.mix_oklab(step(8), 0.4), step(5))
    } else {
        (step(8), step(3))
    };
    ChatcnTokens {
        dark,
        fg,
        fg_muted,
        fg_subtle: step(7),
        fg_faint: step(6),
        border,
        border_hover: step(4),
        border_strong: step(5),
        bg,
        bg_subtle,
        surface,
        card,
        inset,
        fill: step(0),
        fill_hover: step(1),
        fill_active: step(2),
        primary,
        primary_fg: on(primary),
        primary_hover: if spec.primary.is_some() {
            primary.mix_oklab(bg, 0.12)
        } else {
            step(8)
        },
        accent,
        accent_fg: on(accent),
        scrim: scrim(dark),
        gray: GrayRamp(ramp),
        status: status(dark),
        radius: Radii::of(INK_RADIUS * spec.radius),
    }
}

/// The source installed for a subtree.
#[derive(Clone, Copy)]
struct Installed(Signal<ChatcnTheme>);

/// The chatcn theme in scope: a `Copy` handle a binding captures. [`Self::get`] reads the tokens and subscribes
/// the running binding to the shadcn scheme (and, for the shadcn source, its palette and radius) and to the
/// chatcn source, nothing else.
#[derive(Clone, Copy, Debug)]
pub struct ChatcnHandle {
    theme: ThemeHandle,
    source: Option<Signal<ChatcnTheme>>,
}

impl ChatcnHandle {
    /// The tokens, for the scheme in scope (tracked).
    #[must_use]
    pub fn get(self) -> ChatcnTokens {
        let source = self.source();
        let scheme = self.theme.scheme();
        match source {
            ChatcnTheme::Shadcn => from_shadcn(scheme.is_dark(), &self.theme.palette(), self.theme.radius()),
            ChatcnTheme::Preset(p) => from_preset(scheme.is_dark(), p.spec()),
        }
    }

    /// The source (tracked).
    #[must_use]
    pub fn source(self) -> ChatcnTheme {
        self.source
            .filter(|s| s.is_alive())
            .map_or(ChatcnTheme::Shadcn, |s| s.get())
    }

    /// Install another source where this handle's was [`install`]ed; a handle with nothing installed ignores it.
    pub fn set(self, source: ChatcnTheme) {
        if let Some(s) = self.source.filter(|s| s.is_alive()) {
            s.set(source);
        }
    }

    /// The monospace family of the shadcn theme in scope (tracked): code, paths, tool input.
    #[must_use]
    pub fn mono(self) -> gui::FontFamily {
        self.theme.font(shadcn::design::FontRole::Mono)
    }

    /// The shadcn theme it reads its scheme from.
    #[must_use]
    pub fn shadcn(self) -> ThemeHandle {
        self.theme
    }
}

/// The chatcn theme in scope: the nearest [`install`] or [`with_chatcn`] above, else the shadcn theme mapped.
#[must_use]
pub fn use_chatcn() -> ChatcnHandle {
    ChatcnHandle {
        theme: use_theme(),
        source: use_context::<Installed>().map(|i| i.0),
    }
}

/// Make `source` the chatcn theme of the instance in setup and everything under it; the handle writes it
/// (`handle.set(Preset::Forest.into())`).
pub fn install(source: ChatcnTheme) -> ChatcnHandle {
    let signal = Signal::labeled("chatcn theme", source);
    provide(Installed(signal));
    ChatcnHandle {
        theme: use_theme(),
        source: Some(signal),
    }
}

/// `child` under the chatcn theme `source`.
#[must_use]
pub fn with_chatcn<E: IntoElement>(
    source: ChatcnTheme,
    child: impl FnOnce() -> E + Clone + 'static,
) -> ComponentElement {
    gui::component::once::component(move || {
        install(source);
        child().into_element()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use shadcn::theme::Theme;

    fn tokens(source: ChatcnTheme, scheme: Scheme) -> ChatcnTokens {
        let theme = Theme::default();
        let palette = *theme.colors.get(scheme);
        ChatcnTokens::resolve(source, scheme, &palette, theme.radius)
    }

    #[test]
    fn ink_is_the_sites_stylesheet() {
        let light = tokens(Preset::Ink.into(), Scheme::Light);
        assert_eq!(light.fg, Color::hex(0x0a0a0a));
        assert_eq!(light.fg_muted, Color::hex(0x525252));
        assert_eq!(light.border, Color::hex(0xe1e1e1));
        assert_eq!(light.inset, Color::hex(0xf7f7f7));
        assert_eq!(light.primary_hover, Color::hex(0x525252));
        assert_eq!(light.primary_fg, Color::hex(0xffffff));
        let dark = tokens(Preset::Ink.into(), Scheme::Dark);
        assert_eq!(dark.fg, Color::hex(0xf5f5f5));
        assert_eq!(dark.card, Color::hex(0x101010));
        assert_eq!(dark.status.red.fg, Color::hex(0xf86a6b));
        let r = light.radius;
        assert_eq!([r.xs, r.sm, r.md, r.lg, r.xl, r.xxl], [4.0, 6.0, 8.0, 12.0, 16.0, 24.0]);
    }

    #[test]
    fn every_preset_keeps_text_readable_and_status_colours_fixed() {
        for scheme in [Scheme::Light, Scheme::Dark] {
            let reference = tokens(ChatcnTheme::Shadcn, scheme).status;
            for p in Preset::ALL {
                let t = tokens(p.into(), scheme);
                assert_eq!(t.status, reference, "{p:?} leaves status colours alone");
                assert!(t.fg.contrast(t.bg) >= 7.0, "{p:?} {scheme:?} primary text");
                assert!(t.fg_muted.contrast(t.bg) >= 4.5, "{p:?} {scheme:?} secondary text");
                assert!(t.primary_fg.contrast(t.primary) >= 3.0, "{p:?} {scheme:?} on primary");
                assert_eq!(t.dark, scheme.is_dark());
            }
        }
    }

    #[test]
    fn the_shadcn_source_maps_its_tokens() {
        let theme = Theme::default();
        let p = theme.colors.light;
        let t = tokens(ChatcnTheme::Shadcn, Scheme::Light);
        assert_eq!(t.fg, Color::from(p.foreground));
        assert_eq!(t.border, Color::from(p.border));
        assert_eq!(t.primary, Color::from(p.primary));
        assert_eq!(t.accent, Color::from(p.ring));
        assert_eq!(t.radius.lg, theme.radius);
        assert_eq!(t.gray.get(1000), Color::from(p.foreground));
    }

    #[test]
    fn contrast_has_square_corners_and_presets_differ() {
        assert_eq!(tokens(Preset::Contrast.into(), Scheme::Light).radius.lg, 0.0);
        let forest = tokens(Preset::Forest.into(), Scheme::Light);
        let ink = tokens(Preset::Ink.into(), Scheme::Light);
        assert_ne!(forest.primary, ink.primary);
        assert_ne!(forest.gray, ink.gray);
        assert_eq!(Preset::from_name("forest"), Some(Preset::Forest));
    }

    #[test]
    fn a_scheme_switch_and_a_preset_switch_reach_a_binding_that_read_a_token() {
        use std::cell::OnceCell;
        use std::rc::Rc;
        let slot = Rc::new(OnceCell::new());
        let keep = slot.clone();
        let mut s = gui::Scenario::measuring(
            move || {
                gui::component::once::component(move || {
                    let (theme, _) = shadcn::install(Theme::default(), shadcn::VEGA);
                    let c = install(Preset::Forest.into());
                    slot.get_or_init(|| (theme, c));
                    gui::text_bound(move || {
                        let t = c.get();
                        format!("{} {:?}", if t.dark { "dark" } else { "light" }, c.source())
                    })
                })
            },
            300,
            40,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("mounted");
        s.locate("light Preset(Forest)").expect("light first");
        let (theme, c) = *keep.get().expect("installed");
        s.act("dark", || theme.update(|t| t.scheme = Scheme::Dark));
        s.settle().expect("settled");
        s.locate("dark Preset(Forest)").expect("the scheme reached it");
        s.act("preset", || c.set(Preset::Plum.into()));
        s.settle().expect("settled");
        s.locate("dark Preset(Plum)").expect("the preset reached it");
    }
}
