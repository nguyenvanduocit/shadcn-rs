//! Palettes: every colour token of a shadcn theme in one scheme, and the base colours and accents that make them.

use gui::Color;
use gui::color::Oklch;

use super::data::{self, AccentData, Raw};

/// Every colour token of a shadcn theme in one scheme (`registry/themes.ts`'s `cssVars.light` or `.dark`), plus the
/// two the shadcn site adds for code (`--code`, `--code-foreground`, its `--surface` pair).
///
/// A theme keeps its tokens as [`Oklch`] (`Palette<Oklch>`, the default), as upstream writes them, so a relative
/// colour or a mix starts from the token itself, out-of-gamut chroma included. `Palette<Color>` is the same palette
/// painted ([`Palette::painted`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Palette<C = Oklch> {
    /// Page background, from `--background` in the selected scheme.
    pub background: C,
    /// Default text and icon colour, from `--foreground` in the selected scheme.
    pub foreground: C,
    /// Card surface, from `--card` in the selected scheme.
    pub card: C,
    /// Text and icon colour for the card surface, from `--card-foreground` in the selected scheme.
    pub card_foreground: C,
    /// Floating panel surface, from `--popover` in the selected scheme.
    pub popover: C,
    /// Text and icon colour for the popover surface, from `--popover-foreground` in the selected scheme.
    pub popover_foreground: C,
    /// Fill for high-emphasis controls, from `--primary` in the selected scheme.
    pub primary: C,
    /// Text and icon colour for the primary surface, from `--primary-foreground` in the selected scheme.
    pub primary_foreground: C,
    /// Fill for secondary controls, from `--secondary` in the selected scheme.
    pub secondary: C,
    /// Text and icon colour for the secondary surface, from `--secondary-foreground` in the selected scheme.
    pub secondary_foreground: C,
    /// Subdued surface, from `--muted` in the selected scheme.
    pub muted: C,
    /// Text and icon colour for the muted surface, from `--muted-foreground` in the selected scheme.
    pub muted_foreground: C,
    /// Highlight for hovered or selected items, from `--accent` in the selected scheme.
    pub accent: C,
    /// Text and icon colour for the accent surface, from `--accent-foreground` in the selected scheme.
    pub accent_foreground: C,
    /// Colour for destructive actions and errors, from `--destructive` in the selected scheme.
    pub destructive: C,
    /// Standard dividing line and outline, from `--border` in the selected scheme.
    pub border: C,
    /// Input outline colour, from `--input` in the selected scheme.
    pub input: C,
    /// Focus indicator colour, from `--ring` in the selected scheme.
    pub ring: C,
    /// `chart-1` … `chart-5`. shadcn-vue's charts follow the theme: its `chartColor` is in the schema but
    /// `buildRegistryTheme` never applies it (shadcn-ui copies another theme's chart steps), so there is no chart
    /// axis here.
    pub chart: [C; 5],
    /// Navigation panel surface, from `--sidebar` in the selected scheme.
    pub sidebar: C,
    /// Text and icon colour for the sidebar surface, from `--sidebar-foreground` in the selected scheme.
    pub sidebar_foreground: C,
    /// High-emphasis sidebar fill, from `--sidebar-primary` in the selected scheme.
    pub sidebar_primary: C,
    /// Text and icon colour for the sidebar-primary surface, from `--sidebar-primary-foreground` in the selected scheme.
    pub sidebar_primary_foreground: C,
    /// Highlighted sidebar item fill, from `--sidebar-accent` in the selected scheme.
    pub sidebar_accent: C,
    /// Text and icon colour for the sidebar-accent surface, from `--sidebar-accent-foreground` in the selected scheme.
    pub sidebar_accent_foreground: C,
    /// Dividers within the navigation panel, from `--sidebar-border` in the selected scheme.
    pub sidebar_border: C,
    /// Focus indicator within the navigation panel, from `--sidebar-ring` in the selected scheme.
    pub sidebar_ring: C,
    /// The shadcn site's `--code` (its `--surface`, `apps/v4/app/globals.css`): `oklch(0.98 0 0)`, dark
    /// `oklch(0.2 0 0)`, whatever the base colour.
    pub code: C,
    /// `--code-foreground`: the base's `foreground` in light, `oklch(0.708 0 0)` in dark.
    pub code_foreground: C,
}

impl Default for Palette {
    fn default() -> Self {
        BaseColor::Neutral.palettes().light
    }
}

impl<C> Palette<C> {
    /// Starts every role at the supplied colour.
    #[must_use]
    pub fn new(color: C) -> Self
    where
        C: Clone,
    {
        data::NEUTRAL.light.map(|_| color.clone())
    }

    setters!(
        background: C,
        foreground: C,
        card: C,
        card_foreground: C,
        popover: C,
        popover_foreground: C,
        primary: C,
        primary_foreground: C,
        secondary: C,
        secondary_foreground: C,
        muted: C,
        muted_foreground: C,
        accent: C,
        accent_foreground: C,
        destructive: C,
        border: C,
        input: C,
        ring: C,
        chart: [C; 5],
        sidebar: C,
        sidebar_foreground: C,
        sidebar_primary: C,
        sidebar_primary_foreground: C,
        sidebar_accent: C,
        sidebar_accent_foreground: C,
        sidebar_border: C,
        sidebar_ring: C,
        code: C,
        code_foreground: C,
    );
}

/// A colour token by name: what an [`super::Ink`] refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorRole {
    /// Page background, from `--background` in the selected scheme.
    Background,
    /// Default text and icon colour, from `--foreground` in the selected scheme.
    Foreground,
    /// Card surface, from `--card` in the selected scheme.
    Card,
    /// Text and icon colour for the card surface, from `--card-foreground` in the selected scheme.
    CardForeground,
    /// Floating panel surface, from `--popover` in the selected scheme.
    Popover,
    /// Text and icon colour for the popover surface, from `--popover-foreground` in the selected scheme.
    PopoverForeground,
    /// Fill for high-emphasis controls, from `--primary` in the selected scheme.
    Primary,
    /// Text and icon colour for the primary surface, from `--primary-foreground` in the selected scheme.
    PrimaryForeground,
    /// Fill for secondary controls, from `--secondary` in the selected scheme.
    Secondary,
    /// Text and icon colour for the secondary surface, from `--secondary-foreground` in the selected scheme.
    SecondaryForeground,
    /// Subdued surface, from `--muted` in the selected scheme.
    Muted,
    /// Text and icon colour for the muted surface, from `--muted-foreground` in the selected scheme.
    MutedForeground,
    /// Highlight for hovered or selected items, from `--accent` in the selected scheme.
    Accent,
    /// Text and icon colour for the accent surface, from `--accent-foreground` in the selected scheme.
    AccentForeground,
    /// Colour for destructive actions and errors, from `--destructive` in the selected scheme.
    Destructive,
    /// Standard dividing line and outline, from `--border` in the selected scheme.
    Border,
    /// Input outline colour, from `--input` in the selected scheme.
    Input,
    /// Focus indicator colour, from `--ring` in the selected scheme.
    Ring,
    /// Series colour at index 0 in the chart palette, from `--chart-1` in the selected scheme.
    Chart1,
    /// Series colour at index 1 in the chart palette, from `--chart-2` in the selected scheme.
    Chart2,
    /// Series colour at index 2 in the chart palette, from `--chart-3` in the selected scheme.
    Chart3,
    /// Series colour at index 3 in the chart palette, from `--chart-4` in the selected scheme.
    Chart4,
    /// Series colour at index 4 in the chart palette, from `--chart-5` in the selected scheme.
    Chart5,
    /// Navigation panel surface, from `--sidebar` in the selected scheme.
    Sidebar,
    /// Text and icon colour for the sidebar surface, from `--sidebar-foreground` in the selected scheme.
    SidebarForeground,
    /// High-emphasis sidebar fill, from `--sidebar-primary` in the selected scheme.
    SidebarPrimary,
    /// Text and icon colour for the sidebar-primary surface, from `--sidebar-primary-foreground` in the selected scheme.
    SidebarPrimaryForeground,
    /// Highlighted sidebar item fill, from `--sidebar-accent` in the selected scheme.
    SidebarAccent,
    /// Text and icon colour for the sidebar-accent surface, from `--sidebar-accent-foreground` in the selected scheme.
    SidebarAccentForeground,
    /// Dividers within the navigation panel, from `--sidebar-border` in the selected scheme.
    SidebarBorder,
    /// Focus indicator within the navigation panel, from `--sidebar-ring` in the selected scheme.
    SidebarRing,
    /// Code surface, from `--code` in the selected scheme.
    Code,
    /// Text and icon colour for the code surface, from `--code-foreground` in the selected scheme.
    CodeForeground,
}

impl ColorRole {
    /// Every role, in upstream's order.
    pub const ALL: [Self; 33] = [
        Self::Background,
        Self::Foreground,
        Self::Card,
        Self::CardForeground,
        Self::Popover,
        Self::PopoverForeground,
        Self::Primary,
        Self::PrimaryForeground,
        Self::Secondary,
        Self::SecondaryForeground,
        Self::Muted,
        Self::MutedForeground,
        Self::Accent,
        Self::AccentForeground,
        Self::Destructive,
        Self::Border,
        Self::Input,
        Self::Ring,
        Self::Chart1,
        Self::Chart2,
        Self::Chart3,
        Self::Chart4,
        Self::Chart5,
        Self::Sidebar,
        Self::SidebarForeground,
        Self::SidebarPrimary,
        Self::SidebarPrimaryForeground,
        Self::SidebarAccent,
        Self::SidebarAccentForeground,
        Self::SidebarBorder,
        Self::SidebarRing,
        Self::Code,
        Self::CodeForeground,
    ];

    /// The CSS variable's name without `--`: `muted-foreground`, `chart-1`.
    #[must_use]
    pub const fn css_name(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Foreground => "foreground",
            Self::Card => "card",
            Self::CardForeground => "card-foreground",
            Self::Popover => "popover",
            Self::PopoverForeground => "popover-foreground",
            Self::Primary => "primary",
            Self::PrimaryForeground => "primary-foreground",
            Self::Secondary => "secondary",
            Self::SecondaryForeground => "secondary-foreground",
            Self::Muted => "muted",
            Self::MutedForeground => "muted-foreground",
            Self::Accent => "accent",
            Self::AccentForeground => "accent-foreground",
            Self::Destructive => "destructive",
            Self::Border => "border",
            Self::Input => "input",
            Self::Ring => "ring",
            Self::Chart1 => "chart-1",
            Self::Chart2 => "chart-2",
            Self::Chart3 => "chart-3",
            Self::Chart4 => "chart-4",
            Self::Chart5 => "chart-5",
            Self::Sidebar => "sidebar",
            Self::SidebarForeground => "sidebar-foreground",
            Self::SidebarPrimary => "sidebar-primary",
            Self::SidebarPrimaryForeground => "sidebar-primary-foreground",
            Self::SidebarAccent => "sidebar-accent",
            Self::SidebarAccentForeground => "sidebar-accent-foreground",
            Self::SidebarBorder => "sidebar-border",
            Self::SidebarRing => "sidebar-ring",
            Self::Code => "code",
            Self::CodeForeground => "code-foreground",
        }
    }
}

impl<C: Copy> Palette<C> {
    /// The token `role` names.
    #[must_use]
    pub const fn get(&self, role: ColorRole) -> C {
        match role {
            ColorRole::Background => self.background,
            ColorRole::Foreground => self.foreground,
            ColorRole::Card => self.card,
            ColorRole::CardForeground => self.card_foreground,
            ColorRole::Popover => self.popover,
            ColorRole::PopoverForeground => self.popover_foreground,
            ColorRole::Primary => self.primary,
            ColorRole::PrimaryForeground => self.primary_foreground,
            ColorRole::Secondary => self.secondary,
            ColorRole::SecondaryForeground => self.secondary_foreground,
            ColorRole::Muted => self.muted,
            ColorRole::MutedForeground => self.muted_foreground,
            ColorRole::Accent => self.accent,
            ColorRole::AccentForeground => self.accent_foreground,
            ColorRole::Destructive => self.destructive,
            ColorRole::Border => self.border,
            ColorRole::Input => self.input,
            ColorRole::Ring => self.ring,
            ColorRole::Chart1 => self.chart[0],
            ColorRole::Chart2 => self.chart[1],
            ColorRole::Chart3 => self.chart[2],
            ColorRole::Chart4 => self.chart[3],
            ColorRole::Chart5 => self.chart[4],
            ColorRole::Sidebar => self.sidebar,
            ColorRole::SidebarForeground => self.sidebar_foreground,
            ColorRole::SidebarPrimary => self.sidebar_primary,
            ColorRole::SidebarPrimaryForeground => self.sidebar_primary_foreground,
            ColorRole::SidebarAccent => self.sidebar_accent,
            ColorRole::SidebarAccentForeground => self.sidebar_accent_foreground,
            ColorRole::SidebarBorder => self.sidebar_border,
            ColorRole::SidebarRing => self.sidebar_ring,
            ColorRole::Code => self.code,
            ColorRole::CodeForeground => self.code_foreground,
        }
    }

    /// The same palette with every token passed through `f`.
    #[must_use]
    pub fn map<D>(self, f: impl Fn(C) -> D) -> Palette<D> {
        Palette {
            background: f(self.background),
            foreground: f(self.foreground),
            card: f(self.card),
            card_foreground: f(self.card_foreground),
            popover: f(self.popover),
            popover_foreground: f(self.popover_foreground),
            primary: f(self.primary),
            primary_foreground: f(self.primary_foreground),
            secondary: f(self.secondary),
            secondary_foreground: f(self.secondary_foreground),
            muted: f(self.muted),
            muted_foreground: f(self.muted_foreground),
            accent: f(self.accent),
            accent_foreground: f(self.accent_foreground),
            destructive: f(self.destructive),
            border: f(self.border),
            input: f(self.input),
            ring: f(self.ring),
            chart: self.chart.map(&f),
            sidebar: f(self.sidebar),
            sidebar_foreground: f(self.sidebar_foreground),
            sidebar_primary: f(self.sidebar_primary),
            sidebar_primary_foreground: f(self.sidebar_primary_foreground),
            sidebar_accent: f(self.sidebar_accent),
            sidebar_accent_foreground: f(self.sidebar_accent_foreground),
            sidebar_border: f(self.sidebar_border),
            sidebar_ring: f(self.sidebar_ring),
            code: f(self.code),
            code_foreground: f(self.code_foreground),
        }
    }
}

impl Palette {
    /// Every token painted: clipped into sRGB channel by channel, as Chrome paints it on an sRGB surface.
    #[must_use]
    pub fn painted(self) -> Palette<Color> {
        self.map(Color::from)
    }

    /// `menuAccent: bold` (shadcn-vue `registry/config.ts:346-355`): the accent tokens take the primary ones.
    /// shadcn-vue also sets `sidebar-accent(-foreground)`; shadcn-ui has those two lines commented out. The verdict
    /// compares against shadcn-vue, so this follows it.
    #[must_use]
    pub const fn bold(self) -> Self {
        Self {
            accent: self.primary,
            accent_foreground: self.primary_foreground,
            sidebar_accent: self.primary,
            sidebar_accent_foreground: self.primary_foreground,
            ..self
        }
    }
}

/// A light and a dark [`Palette`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Palettes<C = Oklch> {
    /// Tokens selected when the active scheme is light.
    pub light: Palette<C>,
    /// Tokens selected when the active scheme is dark.
    pub dark: Palette<C>,
}

impl Default for Palettes {
    fn default() -> Self {
        BaseColor::Neutral.palettes()
    }
}

impl<C> Palettes<C> {
    /// Pairs the light and dark schemes.
    #[must_use]
    pub const fn new(light: Palette<C>, dark: Palette<C>) -> Self {
        Self { light, dark }
    }

    setters!(
        light: Palette<C>,
        dark: Palette<C>,
    );
}

impl<C: Copy> Palettes<C> {
    /// The palette of `scheme`.
    #[must_use]
    pub const fn get(&self, scheme: super::Scheme) -> &Palette<C> {
        match scheme {
            super::Scheme::Light => &self.light,
            super::Scheme::Dark => &self.dark,
        }
    }

    /// Both palettes with every token passed through `f`.
    #[must_use]
    pub fn map<D>(self, f: impl Fn(C) -> D) -> Palettes<D> {
        Palettes {
            light: self.light.map(&f),
            dark: self.dark.map(&f),
        }
    }
}

impl Palettes {
    /// Both palettes with [`Palette::bold`].
    #[must_use]
    pub const fn bold(self) -> Self {
        Self {
            light: self.light.bold(),
            dark: self.dark.bold(),
        }
    }
}

fn oklch([l, c, h, alpha]: Raw) -> Oklch {
    Oklch::new(l, c, h).with_alpha(alpha)
}

/// One of shadcn's seven base colours (shadcn-vue `registry/base-colors.ts`): the whole palette, light and dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum BaseColor {
    /// Loads the registry’s neutral base tokens for both schemes.
    #[default]
    Neutral,
    /// Loads the registry’s stone base tokens for both schemes.
    Stone,
    /// Loads the registry’s zinc base tokens for both schemes.
    Zinc,
    /// Loads the registry’s mauve base tokens for both schemes.
    Mauve,
    /// Loads the registry’s olive base tokens for both schemes.
    Olive,
    /// Loads the registry’s mist base tokens for both schemes.
    Mist,
    /// Loads the registry’s taupe base tokens for both schemes.
    Taupe,
}

impl BaseColor {
    /// All registry choices in picker order.
    pub const ALL: [Self; 7] = [
        Self::Neutral,
        Self::Stone,
        Self::Zinc,
        Self::Mauve,
        Self::Olive,
        Self::Mist,
        Self::Taupe,
    ];

    /// Its name in upstream's registry.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Stone => "stone",
            Self::Zinc => "zinc",
            Self::Mauve => "mauve",
            Self::Olive => "olive",
            Self::Mist => "mist",
            Self::Taupe => "taupe",
        }
    }

    /// Its palettes, light and dark.
    #[must_use]
    pub fn palettes(self) -> Palettes {
        let raw = match self {
            Self::Neutral => data::NEUTRAL,
            Self::Stone => data::STONE,
            Self::Zinc => data::ZINC,
            Self::Mauve => data::MAUVE,
            Self::Olive => data::OLIVE,
            Self::Mist => data::MIST,
            Self::Taupe => data::TAUPE,
        };
        raw.map(oklch)
    }
}

/// One of shadcn's seventeen accent themes: it writes `primary`, `primary-foreground`, `secondary`,
/// `secondary-foreground`, `chart-1…5`, `sidebar-primary` and `sidebar-primary-foreground` over a base colour, in
/// light and dark (rose's dark also writes `sidebar`). Every accent's secondary pair is zinc's, whatever the base, as
/// upstream has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Accent {
    /// Applies the amber accent overrides to the selected base palette.
    Amber,
    /// Applies the blue accent overrides to the selected base palette.
    Blue,
    /// Applies the cyan accent overrides to the selected base palette.
    Cyan,
    /// Applies the emerald accent overrides to the selected base palette.
    Emerald,
    /// Applies the fuchsia accent overrides to the selected base palette.
    Fuchsia,
    /// Applies the green accent overrides to the selected base palette.
    Green,
    /// Applies the indigo accent overrides to the selected base palette.
    Indigo,
    /// Applies the lime accent overrides to the selected base palette.
    Lime,
    /// Applies the orange accent overrides to the selected base palette.
    Orange,
    /// Applies the pink accent overrides to the selected base palette.
    Pink,
    /// Applies the purple accent overrides to the selected base palette.
    Purple,
    /// Applies the red accent overrides to the selected base palette.
    Red,
    /// Applies the rose accent overrides to the selected base palette.
    Rose,
    /// Applies the sky accent overrides to the selected base palette.
    Sky,
    /// Applies the teal accent overrides to the selected base palette.
    Teal,
    /// Applies the violet accent overrides to the selected base palette.
    Violet,
    /// Applies the yellow accent overrides to the selected base palette.
    Yellow,
}

impl Accent {
    /// All registry choices in picker order.
    pub const ALL: [Self; 17] = [
        Self::Amber,
        Self::Blue,
        Self::Cyan,
        Self::Emerald,
        Self::Fuchsia,
        Self::Green,
        Self::Indigo,
        Self::Lime,
        Self::Orange,
        Self::Pink,
        Self::Purple,
        Self::Red,
        Self::Rose,
        Self::Sky,
        Self::Teal,
        Self::Violet,
        Self::Yellow,
    ];

    /// Its name in upstream's registry.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Amber => "amber",
            Self::Blue => "blue",
            Self::Cyan => "cyan",
            Self::Emerald => "emerald",
            Self::Fuchsia => "fuchsia",
            Self::Green => "green",
            Self::Indigo => "indigo",
            Self::Lime => "lime",
            Self::Orange => "orange",
            Self::Pink => "pink",
            Self::Purple => "purple",
            Self::Red => "red",
            Self::Rose => "rose",
            Self::Sky => "sky",
            Self::Teal => "teal",
            Self::Violet => "violet",
            Self::Yellow => "yellow",
        }
    }

    const fn data(self) -> AccentData {
        match self {
            Self::Amber => data::AMBER,
            Self::Blue => data::BLUE,
            Self::Cyan => data::CYAN,
            Self::Emerald => data::EMERALD,
            Self::Fuchsia => data::FUCHSIA,
            Self::Green => data::GREEN,
            Self::Indigo => data::INDIGO,
            Self::Lime => data::LIME,
            Self::Orange => data::ORANGE,
            Self::Pink => data::PINK,
            Self::Purple => data::PURPLE,
            Self::Red => data::RED,
            Self::Rose => data::ROSE,
            Self::Sky => data::SKY,
            Self::Teal => data::TEAL,
            Self::Violet => data::VIOLET,
            Self::Yellow => data::YELLOW,
        }
    }

    /// `palettes` with this accent written over them (upstream's `buildRegistryTheme`).
    #[must_use]
    pub fn over(self, palettes: Palettes) -> Palettes {
        let d = self.data();
        Palettes {
            light: over(palettes.light, &d.light),
            dark: over(palettes.dark, &d.dark),
        }
    }
}

fn over(p: Palette, o: &data::Overrides) -> Palette {
    Palette {
        primary: oklch(o.primary),
        primary_foreground: oklch(o.primary_foreground),
        secondary: oklch(o.secondary),
        secondary_foreground: oklch(o.secondary_foreground),
        chart: o.chart.map(oklch),
        sidebar_primary: oklch(o.sidebar_primary),
        sidebar_primary_foreground: oklch(o.sidebar_primary_foreground),
        sidebar: o.sidebar.map_or(p.sidebar, oklch),
        ..p
    }
}
