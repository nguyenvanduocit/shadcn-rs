//! A style is a [`Design`] (ADR-0022): every value the eight upstream styles disagree on, typed and named by
//! meaning (research §3.8, §7.4). Components read it, and the [`crate::theme::Theme`], through their defaults.
//!
//! Each preset states every value. The residual registry identifies the optional treatments and their upstream hooks.
//! Values all eight styles share are not here; the component writes them once. No style const is built from
//! another; an app's own design may start from one (`..VEGA`).

mod handle;
mod parts;
#[cfg(test)]
mod tests;
// Declaring a preset here exports its complete Design and exercises it on a mounted component.
macro_rules! presets {
    ($($module:ident::$preset:ident),+ $(,)?) => {
        $(
            mod $module;
            pub use $module::$preset;
        )+

        #[cfg(test)]
        const BUILT_PRESETS: &[(&str, Design)] = &[$((stringify!($module), $preset)),+];
    };
}

presets!(
    vega::VEGA,
    nova::NOVA,
    maia::MAIA,
    lyra::LYRA,
    mira::MIRA,
    luma::LUMA,
    rhea::RHEA,
    sera::SERA,
);

use std::time::Duration;

pub use handle::{DesignHandle, use_design, with_design};
pub use parts::*;

use crate::theme::{ColorRole, Ink, RadiusStep, ShadowStep, StateTones, TextStep, Tone};

/// A style.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Design {
    /// Registry name identifying this design preset.
    pub name: &'static str,
    /// Control heights; icon-only sizes are squares of them.
    pub size: BySize<f32>,
    /// The padding ladder, independent of height.
    pub spacing: Spacing,
    /// Container spacing keyed by the regular preset’s steps.
    pub space: Space,
    /// Corners of roles several components share.
    pub corners: Corners,
    /// Typography settings used by this preset.
    pub text: TextRoles,
    /// Appearance of visible keyboard focus.
    pub focus: Focus,
    /// Surface shadow and border treatments by elevation role.
    pub elevation: Elevation,
    /// Defines the frame, fills and padding used by input fields.
    pub field: Field,
    /// Padding and spacing rules for component layouts.
    pub density: Density,
    /// Timing and transition policy for interactive surfaces.
    pub motion: Motion,
    /// Where styles pick other tones.
    pub colors: ColorUse,
    /// What roles do not explain, one struct per component.
    pub parts: Parts,
}

impl Default for Design {
    fn default() -> Self {
        crate::design::VEGA
    }
}

impl Design {
    setters!(
        name: &'static str,
        size: BySize<f32>,
        spacing: Spacing,
        space: Space,
        corners: Corners,
        text: TextRoles,
        focus: Focus,
        elevation: Elevation,
        field: Field,
        density: Density,
        motion: Motion,
        colors: ColorUse,
        parts: Parts,
    );
}

/// A control's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Size {
    /// Uses the extra-small size from the component’s scale.
    Xs,
    /// Uses the small size from the component’s scale.
    Sm,
    /// Uses the standard control dimensions.
    #[default]
    Default,
    /// Uses the large size from the component’s scale.
    Lg,
}

/// A value per control size.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct BySize<T> {
    /// Value selected for the xs size.
    pub xs: T,
    /// Value selected for the sm size.
    pub sm: T,
    /// Value selected for the default size.
    pub default_size: T,
    /// Value selected for the lg size.
    pub lg: T,
}

impl<T> BySize<T> {
    /// Builds a scale from its four size-specific values.
    #[must_use]
    pub const fn new(xs: T, sm: T, default_size: T, lg: T) -> Self {
        Self {
            xs,
            sm,
            default_size,
            lg,
        }
    }

    setters!(
        xs: T,
        sm: T,
        default_size: T,
        lg: T,
    );
}

impl<T: Copy> BySize<T> {
    /// The same value at every size.
    #[must_use]
    pub const fn all(v: T) -> Self {
        Self {
            xs: v,
            sm: v,
            default_size: v,
            lg: v,
        }
    }

    /// The value at `size`.
    #[must_use]
    pub const fn get(&self, size: Size) -> T {
        match size {
            Size::Xs => self.xs,
            Size::Sm => self.sm,
            Size::Default => self.default_size,
            Size::Lg => self.lg,
        }
    }
}

/// Control padding and the glyphs beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Spacing {
    /// Table-cell inset, panel-link padding and the default outer edge of a block addon.
    pub inset: f32,
    /// Horizontal padding of a control.
    pub control_x: BySize<f32>,
    /// The padding on the side next to a start or end icon.
    pub beside_icon: BySize<f32>,
    /// The gap between a control's icon and label.
    pub gap: BySize<f32>,
    /// A control's icon size.
    pub glyph: BySize<f32>,
}

impl Default for Spacing {
    fn default() -> Self {
        crate::design::VEGA.spacing
    }
}

impl Spacing {
    setters!(const
        inset: f32,
        control_x: BySize<f32>,
        beside_icon: BySize<f32>,
        gap: BySize<f32>,
        glyph: BySize<f32>,
    );
}

/// A corner as a style writes it, resolved against the theme's radius ([`crate::theme::ThemeHandle::corner`]).
/// A step on a short box can exceed half its height; `gui` shrinks overlapping radii as CSS does, so it draws a
/// stadium.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Corner {
    /// Leaves the corners square.
    None,
    /// `rounded-md`: a step of the theme's radius.
    Step(RadiusStep),
    /// `rounded-[calc(var(--radius-md)-5px)]`: a step plus pixels (never below 0).
    Plus(RadiusStep, f32),
    /// `rounded-[min(var(--radius-md),10px)]`: a step, at most this many pixels.
    Capped(RadiusStep, f32),
    /// `rounded-[4px]`, `rounded-xs` (2 px): pixels, whatever the theme's radius.
    Px(f32),
    /// `rounded-full`.
    Full,
}

impl Corner {
    /// Inner radius of a concentric box, in logical pixels in the supplied theme.
    #[must_use]
    pub fn inset(self, px: f32, theme: crate::theme::ThemeHandle) -> f32 {
        (theme.corner(self) - px).max(0.0)
    }

    /// One radius step smaller, preserving fixed corners, offsets and caps.
    #[must_use]
    pub const fn down(self) -> Self {
        const fn smaller(step: RadiusStep) -> RadiusStep {
            use RadiusStep::*;
            match step {
                Sm | Md => Sm,
                Lg => Md,
                Xl => Lg,
                Xl2 => Xl,
                Xl3 => Xl2,
                Xl4 => Xl3,
            }
        }
        match self {
            Self::Step(step) => Self::Step(smaller(step)),
            Self::Plus(step, offset) => Self::Plus(smaller(step), offset),
            Self::Capped(step, cap) => Self::Capped(smaller(step), cap),
            fixed => fixed,
        }
    }
}

/// Corners of the roles several components share. A surface's own corner (card, alert…) is in its `parts`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Corners {
    /// Buttons, toggles, text in a button group, buttons in an input group.
    pub control: BySize<Corner>,
    /// Controls inside a button group.
    pub control_in_group: BySize<Corner>,
    /// Single-line fields: input, select, native select, combobox chips, input group, the OTP group.
    pub field: Corner,
    /// Rows of menus, select, combobox.
    pub item: Corner,
    /// Content of menus, select, combobox (and nav triggers and links).
    pub popup: Corner,
    /// Dialog, alert dialog, command.
    pub modal: Corner,
    /// Slider, progress, scroll thumb.
    pub indicator: Corner,
}

impl Default for Corners {
    fn default() -> Self {
        crate::design::VEGA.corners
    }
}

impl Corners {
    setters!(const
        control: BySize<Corner>,
        control_in_group: BySize<Corner>,
        field: Corner,
        item: Corner,
        popup: Corner,
        modal: Corner,
        indicator: Corner,
    );
}

impl Corners {
    /// Every role square: lyra's and sera's.
    pub const SQUARE: Self = Self {
        control: BySize::all(Corner::None),
        control_in_group: BySize::all(Corner::None),
        field: Corner::None,
        item: Corner::None,
        popup: Corner::None,
        modal: Corner::None,
        indicator: Corner::None,
    };
}

/// A font size: a step of the theme's type scale, or pixels (`text-[0.625rem]`).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum TextSize {
    /// Resolves the font size from the theme’s named type scale.
    Step(TextStep),
    /// Uses the supplied font size in logical pixels.
    Px(f32),
}

/// A line height.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Leading {
    /// The size step's own (a size in pixels takes the normal leading, as text inheriting the body's does).
    Step,
    /// Uses the theme's normal line height (1.5 by default).
    Normal,
    /// `leading-relaxed`.
    Relaxed,
    /// Uses the theme's snug line height (1.375 by default).
    Snug,
    /// `leading-none`: the font size.
    None,
}

/// Letter case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Case {
    /// Preserves the supplied capitalization.
    AsWritten,
    /// Displays the text in uppercase.
    Upper,
}

/// Letter spacing, a step of the theme's tracking scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Tracking {
    /// Resolves letter spacing from the theme’s tighter tracking step.
    Tighter,
    /// Resolves letter spacing from the theme’s tight tracking step.
    Tight,
    /// Resolves letter spacing from the theme’s normal tracking step.
    Normal,
    /// Resolves letter spacing from the theme’s wide tracking step.
    Wide,
    /// Resolves letter spacing from the theme’s wider tracking step.
    Wider,
    /// Resolves letter spacing from the theme’s widest tracking step.
    Widest,
}

/// Which of the theme's fonts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FontRole {
    /// Uses the theme’s body family.
    Sans,
    /// Uses the theme’s heading family.
    Heading,
    /// Uses the theme’s monospace family.
    Mono,
}

/// Text of one role.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextRole {
    /// Size used to lay out the text role.
    pub size: TextSize,
    /// Rule for resolving the line height.
    pub leading: Leading,
    /// Numeric font weight used when shaping text.
    pub weight: u16,
    /// Transformation applied to the displayed letter case.
    pub case: Case,
    /// Letter-spacing step used when shaping text.
    pub tracking: Tracking,
    /// Selects the theme font family for this text role.
    pub font: FontRole,
}

impl Default for TextRole {
    fn default() -> Self {
        crate::design::VEGA.text.field
    }
}

impl TextRole {
    setters!(const
        size: TextSize,
        leading: Leading,
        weight: u16,
        case: Case,
        tracking: Tracking,
        font: FontRole,
    );
}

impl TextRole {
    /// A step at `weight`, in the sans font, as written, with the step's leading and normal tracking.
    #[must_use]
    pub const fn step(step: TextStep, weight: u16) -> Self {
        Self {
            size: TextSize::Step(step),
            leading: Leading::Step,
            weight,
            case: Case::AsWritten,
            tracking: Tracking::Normal,
            font: FontRole::Sans,
        }
    }
}

/// Text by role.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextRoles {
    /// Control labels by size.
    pub control: BySize<TextRole>,
    /// Field text on a wide viewport.
    pub field: TextRole,
    /// Typography of a fieldset legend.
    pub legend: TextRole,
    /// Typography of a fieldset legend in the explicit label variant.
    pub legend_label: TextRole,
    /// Menu items.
    pub item: TextRole,
    /// Select, combobox, command and menubar items.
    pub list_item: TextRole,
    /// Typography applied to text roles body content.
    pub body: TextRole,
    /// Context labels in breadcrumb lists and thread markers.
    pub metadata: TextRole,
    /// Muted descriptions.
    pub description: TextRole,
    /// Titles of card, dialog, sheet, drawer, popover (a component's own in its `parts`).
    pub title: TextRole,
    /// Titles of alert dialog, empty.
    pub title_large: TextRole,
    /// Form labels.
    pub label: TextRole,
    /// Menu and select group labels.
    pub group_label: TextRole,
}

impl Default for TextRoles {
    fn default() -> Self {
        crate::design::VEGA.text
    }
}

impl TextRoles {
    setters!(const
        control: BySize<TextRole>,
        field: TextRole,
        legend: TextRole,
        legend_label: TextRole,
        item: TextRole,
        list_item: TextRole,
        body: TextRole,
        metadata: TextRole,
        description: TextRole,
        title: TextRole,
        title_large: TextRole,
        label: TextRole,
        group_label: TextRole,
    );
}

/// How focus shows.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Focus {
    /// Ring width; the invalid ring has the same.
    pub ring: f32,
    /// The ring's alpha of the `ring` token.
    pub ring_alpha: f32,
}

impl Default for Focus {
    fn default() -> Self {
        crate::design::VEGA.focus
    }
}

impl Focus {
    setters!(const
        ring: f32,
        ring_alpha: f32,
    );
}

/// How a surface stands off what is behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Level {
    /// Tone of the perimeter ring that defines the elevated surface.
    pub ring: Tone,
    /// Shadow scale step painted beneath the surface.
    pub shadow: ShadowStep,
}

impl Default for Level {
    fn default() -> Self {
        crate::design::VEGA.parts.card.elevation
    }
}

impl Level {
    setters!(const
        ring: Tone,
        shadow: ShadowStep,
    );
}

/// Surfaces by role.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Elevation {
    /// Ring tone and shadow step applied to popup surfaces.
    pub popup: Level,
    /// Ring tone and shadow step applied to submenu surfaces.
    pub submenu: Level,
    /// Ring tone and shadow step applied to modal surfaces.
    pub modal: Level,
    /// Fields, outline buttons, toggles, checkbox, switch, menubar, OTP.
    pub control: ShadowStep,
}

impl Default for Elevation {
    fn default() -> Self {
        crate::design::VEGA.elevation
    }
}

impl Elevation {
    setters!(const
        popup: Level,
        submenu: Level,
        modal: Level,
        control: ShadowStep,
    );
}

/// How a field is drawn. Underline fields show focus on their bottom border instead of a ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FieldKind {
    /// A border all round (`Field::fill` tints it, as maia's and mira's).
    Outline,
    /// A fill and no visible border.
    Filled,
    /// A bottom border only.
    Underline,
}

/// Fields.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Field {
    /// Chooses an outline, filled box or underline for field controls.
    pub kind: FieldKind,
    /// Border tone of an invalid field, resolved in the active scheme.
    pub invalid_border: Tone,
    /// Show the invalid ring even while the field lacks focus.
    pub invalid_ring_at_rest: bool,
    /// Scheme-dependent colour applied to the field fill.
    pub fill: Tone,
    /// Select's fill under the pointer.
    pub hover_fill: Tone,
    /// Background tone used when interaction is disabled.
    pub disabled_fill: Tone,
    /// `[x, y]`.
    pub padding: [f32; 2],
    /// Textarea's `[x, y]`.
    pub multiline_padding: [f32; 2],
}

impl Default for Field {
    fn default() -> Self {
        crate::design::VEGA.field
    }
}

impl Field {
    /// Nova and Lyra pair a distinct disabled fill with `has-disabled:opacity-50`.
    /// Vega, Maia, Mira, Luma, Rhea and Sera omit both treatments in the React sheets.
    /// A sheet that varies them independently will need a separate input-group setting.
    pub(crate) fn dims_disabled_group(self) -> bool {
        self.disabled_fill != self.fill
    }

    setters!(const
        kind: FieldKind,
        invalid_border: Tone,
        invalid_ring_at_rest: bool,
        fill: Tone,
        hover_fill: Tone,
        disabled_fill: Tone,
        padding: [f32; 2],
        multiline_padding: [f32; 2],
    );
}

/// Container spacing in logical pixels, named by the regular Tailwind step.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Space {
    /// Regular step 0.5, in this style.
    pub s0_5: f32,
    /// Regular step 1, in this style.
    pub s1: f32,
    /// Regular step 1.5, in this style.
    pub s1_5: f32,
    /// Regular step 2, in this style.
    pub s2: f32,
    /// Regular step 2.5, in this style.
    pub s2_5: f32,
    /// Regular step 3, in this style.
    pub s3: f32,
    /// Regular step 4, in this style.
    pub s4: f32,
    /// Regular step 5, in this style.
    pub s5: f32,
    /// Regular step 6, in this style.
    pub s6: f32,
    /// Regular step 7, in this style.
    pub s7: f32,
    /// Regular step 12, in this style.
    pub s12: f32,
}

impl Default for Space {
    fn default() -> Self {
        VEGA.space
    }
}

impl Space {
    setters!(const
        s0_5: f32,
        s1: f32,
        s1_5: f32,
        s2: f32,
        s2_5: f32,
        s3: f32,
        s4: f32,
        s5: f32,
        s6: f32,
        s7: f32,
        s12: f32,
    );
}

/// Menus.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct MenuDensity {
    /// Content padding.
    pub content: f32,
    /// Item `[x, y]`.
    pub item: [f32; 2],
}

impl Default for MenuDensity {
    fn default() -> Self {
        crate::design::VEGA.density.menu
    }
}

impl MenuDensity {
    setters!(const
        content: f32,
        item: [f32; 2],
    );
}

/// Container spacing.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Density {
    /// Sets padding around menu content and individual entries.
    pub menu: MenuDensity,
}

impl Default for Density {
    fn default() -> Self {
        crate::design::VEGA.density
    }
}

impl Density {
    setters!(const
        menu: MenuDensity,
    );
}

/// What a field transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FieldTransition {
    /// Every colour, no shadow: the ring shows at once.
    AllColors,
    /// Text colour and the ring: the ring fades in, border and fill change at once.
    TextAndRing,
    /// As `TextAndRing`, and the fill.
    TextRingAndFill,
    /// Text and border colours.
    TextAndBorder,
}

/// State transitions.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Motion {
    /// Time taken by the preset’s standard transition.
    pub duration: Duration,
    /// Chooses which field colours and shadows animate between states.
    pub field: FieldTransition,
}

impl Default for Motion {
    fn default() -> Self {
        crate::design::VEGA.motion
    }
}

impl Motion {
    setters!(const
        duration: Duration,
        field: FieldTransition,
    );
}

impl Motion {
    /// The message scroller's scroll-to-edge button enters quickly and
    /// recedes past the edge more slowly (milliseconds and CSS timing curve).
    pub(crate) fn scroller_button(visible: bool) -> (f32, gui::Easing) {
        if visible {
            (200.0, gui::Easing::CubicBezier(0.23, 1.0, 0.32, 1.0))
        } else {
            (400.0, gui::Easing::CubicBezier(0.7, 0.0, 0.84, 0.0))
        }
    }
}

/// Which default buttons change on hover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HoverOn {
    /// Applies hover styling to every item.
    All,
    /// Only links (`[a]:hover:`).
    LinksOnly,
}

/// What dims and blurs behind a modal.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Backdrop {
    /// Scheme-dependent colour applied to the backdrop tint.
    pub tint: Tone,
    /// Blur radius in pixels; 0 blurs nothing.
    pub blur: f32,
}

impl Default for Backdrop {
    fn default() -> Self {
        crate::design::VEGA.colors.backdrop
    }
}

impl Backdrop {
    setters!(const
        tint: Tone,
        blur: f32,
    );
}

/// Where styles pick other tones.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ColorUse {
    /// The fill of outline buttons by state.
    pub outline: StateTones,
    /// Chooses whether default hover styling applies to links alone or every item.
    pub default_hover: HoverOn,
    /// Secondary buttons' fill under the pointer.
    pub secondary_hover: Tone,
    /// Tint and blur used behind a modal surface.
    pub backdrop: Backdrop,
    /// Unchecked checkbox and radio: their border (outline styles) or fill (filled ones).
    pub unchecked: Tone,
    /// Scheme-dependent colour applied to the color use chip.
    pub chip: Tone,
}

impl Default for ColorUse {
    fn default() -> Self {
        crate::design::VEGA.colors
    }
}

impl ColorUse {
    setters!(const
        outline: StateTones,
        default_hover: HoverOn,
        secondary_hover: Tone,
        backdrop: Backdrop,
        unchecked: Tone,
        chip: Tone,
    );
}

/// The colours of one button variant.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ButtonColors {
    /// Resolves button surface colours across interaction states.
    pub container: StateTones,
    /// Resolves button text and icon colours across interaction states.
    pub content: StateTones,
    /// Border colour for this button variant when focus is outside it.
    pub border: Tone,
    /// Border colour applied while focus is inside.
    pub border_focused: Tone,
    /// The focus ring.
    pub ring: Tone,
}

impl ButtonColors {
    /// Builds the value from its required fields.
    #[must_use]
    pub const fn new(
        container: StateTones,
        content: StateTones,
        border: Tone,
        border_focused: Tone,
        ring: Tone,
    ) -> Self {
        Self {
            container,
            content,
            border,
            border_focused,
            ring,
        }
    }
    setters!(const
        container: StateTones,
        content: StateTones,
        border: Tone,
        border_focused: Tone,
        ring: Tone,
    );
}

/// The invalid state's colours: the same in all eight styles, so not a field of [`Design`]. Its ring width is
/// [`Focus::ring`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Invalid {
    /// Scheme-dependent colour applied to the invalid border.
    pub border: Tone,
    /// Tone used to paint the focus indicator.
    pub ring: Tone,
}

impl Default for Invalid {
    fn default() -> Self {
        crate::design::INVALID
    }
}

impl Invalid {
    setters!(const
        border: Tone,
        ring: Tone,
    );
}

/// `aria-invalid:border-destructive dark:aria-invalid:border-destructive/50`, and the ring `destructive/20`
/// (dark `/40`).
pub const INVALID: Invalid = Invalid {
    border: Tone {
        light: Ink::Role(ColorRole::Destructive),
        dark: Ink::Alpha(ColorRole::Destructive, 0.5),
    },
    ring: Tone {
        light: Ink::Alpha(ColorRole::Destructive, 0.2),
        dark: Ink::Alpha(ColorRole::Destructive, 0.4),
    },
};

impl ButtonColors {
    /// The border tone: invalid wins over focus-visible, written once here.
    #[must_use]
    pub const fn border_for(&self, focus_visible: bool, invalid: bool) -> Tone {
        if invalid {
            INVALID.border
        } else if focus_visible {
            self.border_focused
        } else {
            self.border
        }
    }

    /// The ring tone, if a ring shows: invalid wins over focus-visible.
    #[must_use]
    pub const fn ring_for(&self, focus_visible: bool, invalid: bool) -> Option<Tone> {
        if invalid {
            Some(INVALID.ring)
        } else if focus_visible {
            Some(self.ring)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod preset_tests {
    use super::*;
    use gui::prelude::*;

    #[test]
    fn sera_switches_mounted_metadata_without_replacing_source_text() -> Result<(), gui::ScenarioError> {
        use crate::{MarkerVariant, breadcrumb, breadcrumb_link, breadcrumb_page, marker};
        use gui::layout::Content;
        use gui::style::TextCase;

        let mut scene = gui::Scenario::measuring(
            || {
                gui::div()
                    .child(marker(MarkerVariant::Default, gui::Element::Empty, |p| {
                        p.child(gui::text("Files explored"))
                    }))
                    .child(breadcrumb(|trail| {
                        trail
                            .list()
                            .child(trail.item().child(breadcrumb_link("Project history")))
                            .child(trail.separator())
                            .child(trail.item().child(breadcrumb_page("Current page")))
                    }))
            },
            420,
            180,
            1.0,
        )?;
        scene.settle()?;
        let originals = ["Files explored", "Project history", "Current page"];
        let ids = |scene: &gui::Scenario| {
            scene
                .last()
                .nodes
                .iter()
                .filter_map(|node| match &node.content {
                    Content::Text { content, .. } if originals.contains(&content.as_ref()) => Some(node.id),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let mounted = ids(&scene);
        assert_eq!(mounted.len(), originals.len());
        let counts = gui::component::stats();
        let theme = crate::use_theme();
        let body = TextRole::step(TextStep::Sm, 400);
        let compact = TextRole::step(TextStep::Xs, 400);
        for (preset, role) in [
            (VEGA, body),
            (SERA, compact.case(Case::Upper).tracking(Tracking::Wide)),
            (MIRA, compact.leading(Leading::Relaxed)),
            (VEGA, body),
        ] {
            scene.act(preset.name, || use_design().set(preset));
            scene.settle()?;
            let expected = theme.text(role);
            for original in originals {
                let actual = scene
                    .last()
                    .nodes
                    .iter()
                    .find_map(|node| match &node.content {
                        Content::Text { content, text, .. } if content.as_ref() == original => Some(text),
                        _ => None,
                    })
                    .expect(original);
                assert_eq!(
                    (
                        actual.size,
                        actual.line_height,
                        actual.weight,
                        actual.tracking,
                        actual.family
                    ),
                    (
                        expected.size,
                        expected.line_height,
                        expected.weight,
                        expected.tracking,
                        expected.family
                    ),
                    "{original}"
                );
                assert_eq!(actual.case == TextCase::Upper, expected.uppercase, "{original}");
            }
            assert_eq!(ids(&scene), mounted);
            assert_eq!(gui::component::stats(), counts);
        }
        Ok(())
    }

    #[test]
    fn sera_switches_card_leading_and_alert_row_gap_independently() -> Result<(), gui::ScenarioError> {
        use crate::{AlertVariant, alert, card};
        use gui::inspect::OUTSIDE;
        use gui::layout::Content;

        let mut scene = gui::Scenario::measuring(
            || {
                gui::div()
                    .child(card(|c| {
                        c.header(|h| h.title("Card title").description("Custom description"))
                    }))
                    .child(alert(AlertVariant::Default, None, |a| {
                        a.title("Alert title").description(|d| {
                            d.paragraphs([
                                gui::text("First paragraph").named("first-paragraph"),
                                gui::text("Second paragraph").named("second-paragraph"),
                            ])
                        })
                    }))
            },
            420,
            300,
            1.0,
        )?;
        scene.settle()?;
        let counts = gui::component::stats();
        let custom = TextRole::step(TextStep::Sm, 700)
            .leading(Leading::Snug)
            .tracking(Tracking::Wide)
            .font(FontRole::Mono);
        let theme = crate::use_theme();
        for (preset, gap, leading) in [
            (VEGA, 2.0, Leading::Snug),
            (SERA, 4.0, Leading::Relaxed),
            (VEGA, 2.0, Leading::Snug),
        ] {
            let mut design = preset;
            design.text.description = custom;
            scene.act(design.name, || use_design().set(design));
            scene.settle()?;
            let node = |name| {
                scene
                    .last()
                    .nodes
                    .iter()
                    .find(|node| node.name == Some(name))
                    .expect(name)
            };
            let bounds = |name| node(name).bounds(OUTSIDE);
            assert_eq!(bounds("alert-description").y - bounds("alert-title").bottom(), gap);
            assert_eq!(bounds("second-paragraph").y - bounds("first-paragraph").bottom(), 16.0);
            let Content::Text { text, .. } = &node("card-description").content else {
                panic!("card description text");
            };
            let expected = theme.text(custom.leading(leading));
            assert_eq!(
                (text.size, text.line_height, text.weight, text.tracking, text.family),
                (
                    expected.size,
                    expected.line_height,
                    expected.weight,
                    expected.tracking,
                    expected.family
                )
            );
            let Content::Text { text, .. } = &node("first-paragraph").content else {
                panic!("alert paragraph text");
            };
            assert_eq!(text.line_height, theme.text(custom).line_height);
            assert_eq!(gui::component::stats(), counts);
        }
        Ok(())
    }

    #[test]
    fn sera_switches_mounted_alerts_and_check_controls() -> Result<(), gui::ScenarioError> {
        use crate::theme::Scheme;
        use crate::{AlertVariant, alert, checkbox, radio_group};
        use gui::Side;
        use gui::inspect::OUTSIDE;
        use gui::shape::EdgeBar;

        let mut scene = gui::Scenario::measuring(
            || {
                gui::div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Start)
                    .padding(8.0)
                    .gap(8.0)
                    .child(alert(AlertVariant::Default, None, |a| a.title("Default alert")))
                    .child(alert(AlertVariant::Destructive, None, |a| a.title("Destructive alert")))
                    .child(checkbox().default_checked(true))
                    .child(radio_group().default_value("checked").item("checked", |radio, _| radio))
            },
            260,
            240,
            1.0,
        )?;
        scene.settle()?;
        let ids = |scene: &gui::Scenario| {
            scene
                .last()
                .nodes
                .iter()
                .filter(|node| {
                    matches!(
                        node.name,
                        Some("alert" | "checkbox" | "radio-group-item" | "radio-group-indicator")
                    )
                })
                .map(|node| node.id)
                .collect::<Vec<_>>()
        };
        let mounted = ids(&scene);
        let counts = gui::component::stats();
        let theme = crate::use_theme();
        for (preset, outer) in [(VEGA, 16.0), (SERA, 18.0), (VEGA, 16.0)] {
            let sera = preset.name == "sera";
            scene.act(preset.name, || use_design().set(preset));
            for scheme in [Scheme::Light, Scheme::Dark] {
                scene.act("scheme", || theme.update(|theme| theme.scheme = scheme));
                scene.settle()?;
                for (name, size) in [
                    ("checkbox", outer),
                    ("radio-group-item", outer),
                    ("checkbox-indicator", 14.0),
                    ("radio-group-indicator", 8.0),
                ] {
                    let bounds = scene
                        .last()
                        .nodes
                        .iter()
                        .find(|node| node.name == Some(name) && (name != "checkbox" || node.look.border.left == 1.0))
                        .expect(name)
                        .bounds(OUTSIDE);
                    assert_eq!((bounds.width, bounds.height), (size, size), "{name}");
                }
                let alerts = scene
                    .last()
                    .nodes
                    .iter()
                    .filter(|node| node.name == Some("alert"))
                    .map(|node| (node.bounds(OUTSIDE), node.look.decoration.edge_bar))
                    .collect::<Vec<_>>();
                assert_eq!(alerts.len(), 2);
                let pixels = if sera { Some(scene.shot(false)?) } else { None };
                for ((bounds, bar), role) in alerts.into_iter().zip([ColorRole::Foreground, ColorRole::Destructive]) {
                    let ink = theme.color(role);
                    assert_eq!(bar, sera.then(|| EdgeBar::new(Side::Left, 2.0, ink)));
                    if let Some(pixels) = &pixels {
                        let physical = |value| gui::text::physical(value, 1.0);
                        let left = physical(bounds.x);
                        let color = ink.to_rgba8();
                        let is_stripe = |pixel: [u8; 4]| pixel.into_iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 2);
                        for y in [physical(bounds.y), physical(bounds.bottom()).saturating_sub(1)] {
                            for x in [left, left.saturating_add(1)] {
                                let actual = pixels.straight(x, y).expect("stripe pixel");
                                assert!(is_stripe(actual));
                            }
                            assert!(!pixels.straight(left.saturating_add(2), y).is_some_and(is_stripe));
                        }
                    }
                }
                assert_eq!(ids(&scene), mounted);
                assert_eq!(gui::component::stats(), counts);
            }
        }
        Ok(())
    }

    #[test]
    fn sera_applies_inherited_case_to_mounted_labels() -> Result<(), gui::ScenarioError> {
        use crate::{AlertVariant, BadgeVariant, ButtonSize, ButtonVariant, alert, badge, button, card};
        use gui::layout::Content;
        use gui::style::TextCase;

        let mut scene = gui::Scenario::measuring(
            || {
                gui::div()
                    .child(button(ButtonVariant::Default, ButtonSize::Default).child(gui::text("Button label")))
                    .child(badge(BadgeVariant::Default).child(gui::text("Badge label")))
                    .child(card(|c| c.header(|h| h.title_text(gui::text("Card title")))))
                    .child(alert(AlertVariant::Default, None, |a| a.title("Alert title")))
            },
            320,
            240,
            1.0,
        )?;
        scene.settle()?;
        let counts = gui::component::stats();
        for preset in [SERA, VEGA] {
            let sera = preset.name == "sera";
            scene.act(preset.name, || use_design().set(preset));
            scene.settle()?;
            for (label, size, uppercase) in [
                ("Button label", 12.0, true),
                ("Badge label", 10.0, true),
                ("Card title", 18.0, true),
                ("Alert title", 14.0, false),
            ] {
                let text = scene
                    .last()
                    .nodes
                    .iter()
                    .find_map(|node| match &node.content {
                        Content::Text { content, text, .. } if content.as_ref() == label => Some(text),
                        _ => None,
                    })
                    .expect(label);
                if sera {
                    assert_eq!((text.size, text.weight), (size, 600), "{label}");
                }
                assert_eq!(text.case == TextCase::Upper, sera && uppercase, "{label}");
            }
            assert_eq!(gui::component::stats(), counts);
        }
        Ok(())
    }

    #[test]
    fn rhea_updates_mounted_controls_and_surfaces() -> Result<(), gui::ScenarioError> {
        use crate::{ButtonSize, ButtonVariant, Orientation, ToggleSize, ToggleVariant};
        use gui::inspect::OUTSIDE;

        let mut scene = gui::Scenario::measuring(
            || {
                let mut root = gui::div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Start);
                for size in [ButtonSize::Xs, ButtonSize::Sm, ButtonSize::Default, ButtonSize::Lg] {
                    root = root
                        .child(crate::button(ButtonVariant::Secondary, size).child(gui::div().width(40.0).height(4.0)));
                }
                for size in [ToggleSize::Sm, ToggleSize::Default, ToggleSize::Lg] {
                    root = root.child(
                        crate::toggle_variants(ToggleVariant::Default, size, false)
                            .child(gui::div().width(40.0).height(4.0)),
                    );
                }
                root.child(crate::input().named("rhea-input"))
                    .child(crate::switch())
                    .child(crate::slider(Orientation::Horizontal).default_value(vec![25.0]))
                    .child(
                        crate::card(|card| {
                            card.content(|body| body.child(gui::div().named("rhea-card-body").height(12.0)))
                        })
                        .width(200.0),
                    )
                    .child(crate::dialog("Surface", |dialog| dialog).default_open(true))
                    .into_element()
            },
            640,
            480,
            1.0,
        )?;
        scene.settle()?;
        let counts = gui::component::stats();
        let controls = |scene: &gui::Scenario| {
            scene
                .last()
                .nodes
                .iter()
                .filter(|n| {
                    matches!(
                        n.name,
                        Some("button" | "toggle" | "rhea-input" | "card" | "dialog-content")
                    )
                })
                .map(|n| n.id)
                .collect::<Vec<_>>()
        };
        let mounted = controls(&scene);
        let theme = crate::theme::use_theme();
        scene.act("Rhea preset with a large custom radius", || {
            use_design().set(RHEA);
            theme.update(|t| t.radius = 16.0);
        });
        scene.settle()?;
        let node = |name| scene.last().nodes.iter().find(|n| n.name == Some(name)).expect(name);
        let dimensions = |name| {
            scene
                .last()
                .nodes
                .iter()
                .filter(|n| n.name == Some(name))
                .map(|n| {
                    let bounds = n.bounds(OUTSIDE);
                    (bounds.width, bounds.height)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            dimensions("button").get(..4),
            Some([(62.0, 24.0), (66.0, 28.0), (66.0, 32.0), (74.0, 36.0)].as_slice())
        );
        assert_eq!(dimensions("toggle"), [(60.0, 28.0), (60.0, 32.0), (60.0, 36.0)]);
        let input = node("rhea-input");
        assert_eq!(input.bounds(OUTSIDE).height, 32.0);
        assert_eq!(input.look.background, Some(theme.colors().input.opacity(0.5)));
        assert_eq!(input.look.border_color, Some(gui::Color::TRANSPARENT));
        for surface in ["card", "dialog-content"] {
            assert_eq!(node(surface).look.shape.radii(), gui::style::Corners::all(24.0));
        }
        let card = node("card").bounds(OUTSIDE);
        let body = node("rhea-card-body").bounds(OUTSIDE);
        assert_eq!(
            (body.x - card.x, body.y - card.y, card.right() - body.right()),
            (20.0, 20.0, 20.0)
        );
        let slider = node("slider-thumb");
        assert_eq!(
            (slider.bounds(OUTSIDE).width, slider.bounds(OUTSIDE).height),
            (16.0, 16.0)
        );
        assert_eq!(slider.look.shadows, theme.shadow(ShadowStep::Md));
        assert_eq!(
            slider.look.ring,
            Some(gui::style::Ring::new(1.0, gui::Color::BLACK.opacity(0.1)))
        );
        assert_eq!(node("switch-thumb").look.shadows, theme.shadow(ShadowStep::Sm));
        assert_eq!(gui::component::stats(), counts);
        assert_eq!(controls(&scene), mounted);
        Ok(())
    }

    #[test]
    fn rhea_switch_changes_field_and_slider_transition_time() -> Result<(), gui::ScenarioError> {
        use gui::inspect::OUTSIDE;

        let input = gui::TextField::new("");
        for (name, is_input, expected_width) in [("rhea-input", true, 3.0), ("slider-thumb", false, 4.0)] {
            let mut scene = gui::Scenario::measuring(
                move || {
                    let control = if is_input {
                        crate::input().field(input).named("rhea-input").into_element()
                    } else {
                        crate::slider(crate::Orientation::Horizontal)
                            .default_value(vec![25.0])
                            .into_element()
                    };
                    gui::div().padding(16.0).child(control)
                },
                320,
                160,
                1.0,
            )?;
            let target = |scene: &gui::Scenario| {
                let node = scene.last().nodes.iter().find(|n| n.name == Some(name)).expect(name);
                (node.id, node.bounds(OUTSIDE), node.look.ring)
            };
            scene.settle()?;
            let mounted = target(&scene).0;
            let before = gui::component::stats();
            for preset in [VEGA, RHEA, VEGA] {
                let style = preset.name;
                scene.still_motion();
                scene.leave();
                scene.act("switch preset at rest", || {
                    if is_input {
                        input.focus.blur();
                    }
                    use_design().set(preset);
                });
                scene.settle()?;
                let (id, bounds, _) = target(&scene);
                assert_eq!(id, mounted);
                scene.play_motion();
                if is_input {
                    scene.press(gui::NamedKey::Tab, gui::Modifiers::default());
                } else {
                    scene.hover(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
                }
                scene.settle()?;
                scene.wait(Duration::from_millis(175));
                scene.settle()?;
                let width = target(&scene).2.expect(name).width;
                scene.wait(Duration::from_millis(50));
                scene.settle()?;
                assert_eq!(target(&scene).2.expect(name).width, expected_width, "{style} {name}");
                if style == "rhea" {
                    assert!(width < expected_width, "{style} {name} ended early at width {width}");
                } else {
                    assert_eq!(width, expected_width, "{style} {name}");
                }
            }
            assert_eq!(gui::component::stats(), before);
        }
        Ok(())
    }

    #[test]
    fn rectangular_slider_thumb_follows_its_track() {
        use crate::Orientation::{Horizontal, Vertical};
        for axis in [Horizontal, Vertical] {
            let mut scene = gui::Scenario::measuring(
                move || {
                    gui::div()
                        .child(crate::slider(axis).default_value(vec![25.0]))
                        .into_element()
                },
                320,
                240,
                1.0,
            )
            .expect("slider scene");
            scene.settle().expect("mounted");
            let counts = gui::component::stats();
            scene.act("Luma preset", || use_design().set(LUMA));
            scene.settle().expect("resized");
            assert_eq!(gui::component::stats(), counts);
            let bounds = |name| {
                scene
                    .last()
                    .nodes
                    .iter()
                    .find(|node| node.name == Some(name))
                    .expect("slider part")
                    .bounds(gui::inspect::OUTSIDE)
            };
            let thumb = bounds("slider-thumb");
            let rail = bounds("slider-track");
            match axis {
                Horizontal => {
                    assert_eq!((thumb.width, thumb.height), (24.0, 16.0));
                    assert_eq!(thumb.x, rail.x + (rail.width - 24.0) * 0.25);
                    assert_eq!(thumb.y + 8.0, rail.y + rail.height / 2.0);
                }
                Vertical => {
                    assert_eq!((thumb.width, thumb.height), (16.0, 24.0));
                    assert_eq!(thumb.y, rail.y + (rail.height - 24.0) * 0.75);
                    assert_eq!(thumb.x + 8.0, rail.x + rail.width / 2.0);
                }
            }
        }
    }

    #[test]
    fn every_design_text_role_updates_the_shaped_labels_tracking() {
        use crate::*;
        let mut scene =
            gui::Scenario::measuring(
                || {
                    gui::div()
                        .child(navigation_menu_trigger_style(false).child("Navigation label text"))
                        .child(navigation_menu().child(
                            navigation_menu_list().child(
                                navigation_menu_item("owned").child(navigation_menu_trigger("Navigation trigger")),
                            ),
                        ))
                        .child(menubar().child(menubar_menu().child(menubar_trigger("Menubar label"))))
                        .child(button(ButtonVariant::Default, ButtonSize::Default).child("Button label"))
                        .child(badge(BadgeVariant::Default).child("Badge label"))
                        .child(alert(AlertVariant::Default, None, |a| a.title("Alert title")))
                        .child(card(|c| {
                            c.header(|h| h.title("Card title")).content(|p| p.child("Card body"))
                        }))
                        .child(empty(|e| e.header(|h| h.title("Empty title"))))
                        .into_element()
                },
                640,
                720,
                1.0,
            )
            .expect("text role scene");
        scene.settle().expect("mounted");
        let width = |s: &gui::Scenario| {
            s.last().nodes.iter()
            .find(|n| matches!(&n.content, gui::layout::Content::Text { content, .. } if content.as_ref() == "Navigation label text"))
            .expect("navigation label").bounds(gui::inspect::OUTSIDE).width
        };
        let design = use_design();
        let custom = TextRole {
            size: TextSize::Px(19.0),
            leading: Leading::Relaxed,
            font: FontRole::Mono,
            weight: 700,
            tracking: Tracking::Widest,
            case: Case::Upper,
        };
        for (name, preset) in BUILT_PRESETS {
            scene.act(*name, || design.set(preset.clone()));
            scene.settle().expect("preset");
            let counts = gui::component::stats();
            scene.act("custom text roles", || {
                design.update(|d| {
                    for role in [
                        &mut d.text.body,
                        &mut d.text.control.default_size,
                        &mut d.parts.badge.text,
                        &mut d.parts.alert.title,
                        &mut d.parts.card.title,
                        d.parts.card.body.get_or_insert_default(),
                        &mut d.parts.empty.title,
                    ] {
                        *role = custom;
                    }
                })
            });
            scene.settle().expect("restyled");
            let expected = use_theme().text(custom);
            for label in [
                "Navigation label text",
                "Navigation trigger",
                "Menubar label",
                "Button label",
                "Badge label",
                "Alert title",
                "Card title",
                "Card body",
                "Empty title",
            ] {
                let text = scene
                    .last()
                    .nodes
                    .iter()
                    .find_map(|n| match &n.content {
                        gui::layout::Content::Text { content, text, .. } if content.as_ref() == label => Some(text),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing shaped label {label}"));
                assert_eq!(text.case, gui::style::TextCase::Upper, "{name} {label}");
                assert_eq!(
                    (text.size, text.line_height, text.weight, text.tracking, text.family),
                    (
                        expected.size,
                        expected.line_height,
                        if matches!(label, "Navigation label text" | "Navigation trigger" | "Menubar label") {
                            500
                        } else {
                            expected.weight
                        },
                        expected.tracking,
                        expected.family
                    ),
                    "{name} {label}"
                );
            }
            let wide = width(&scene);
            scene.act("normal tracking", || {
                design.update(|d| d.text.body.tracking = Tracking::Normal)
            });
            scene.settle().expect("reshaped navigation label");
            assert!(width(&scene) < wide);
            assert_eq!(counts, gui::component::stats());
        }
    }

    #[test]
    fn every_preset_resizes_a_mounted_toggle_without_remounting() {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::div()
                    .child(crate::toggle(crate::ToggleVariant::Default, crate::ToggleSize::Default))
                    .into_element()
            },
            240,
            100,
            1.0,
        )
        .expect("toggle scene");
        scene.settle().expect("initial mount");
        let design = use_design();
        let mounted = |scene: &gui::Scenario| {
            let node = scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("toggle"))
                .expect("mounted toggle");
            let bounds = node.bounds(gui::inspect::OUTSIDE);
            (node.id, bounds.width, bounds.height)
        };
        let id = mounted(&scene).0;
        for (name, preset) in BUILT_PRESETS {
            assert_eq!(preset.name, *name);
            let height = preset.size.default_size;
            scene.act("distinct control size", || {
                design.update(|d| {
                    d.size.default_size = height + 8.0;
                    d.parts.toggle.padding.default_size = 64.0;
                })
            });
            scene.settle().expect("custom size");
            let (custom_id, custom_width, custom_height) = mounted(&scene);
            assert_eq!((custom_id, custom_height), (id, height + 8.0));
            assert!(custom_width >= 128.0);
            let before = gui::component::stats();
            scene.act(*name, || design.set(preset.clone()));
            scene.settle().expect("preset switch");
            assert_eq!(before, gui::component::stats());
            let (next_id, next_width, next_height) = mounted(&scene);
            assert_eq!((next_id, next_height), (id, height));
            assert!(next_width < custom_width);
            assert_eq!(&design.get(), preset);
        }
    }
}
