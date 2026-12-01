//! Tooltip (`ui/tooltip`): a short label that shows while the pointer rests
//! on its trigger, or while the trigger holds focus, with an arrow pointing
//! at it.
//!
//! The root owns its trigger and floating content. The provider supplies the delay.

use std::f32::consts::FRAC_1_SQRT_2;
use std::time::Duration;

use gui::prelude::*;
use gui::{Bind, Color, Div, Element, Model, Path, PathBuilder, Side, SideAlign, div, figures, provide, px};
use primitives::popper::Popper;
use primitives::presence::Presence;
use primitives::tooltip::{Tooltip, TooltipOptions, TooltipOverrides, TooltipProvider};

use gui::style::Origin;

use crate::motion::popper;
use crate::theme::{ColorRole, use_theme};

/// shadcn's `TooltipProvider` defaults: reka's, with no delay.
fn provider_options() -> TooltipOptions {
    TooltipOptions::default().delay(Duration::ZERO)
}

/// What [`tooltip_provider`] is given.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TooltipProviderProps {
    /// Delays and interaction settings shared by descendant tooltips.
    pub options: TooltipOptions,
}

impl TooltipProviderProps {
    setters!(
        options: TooltipOptions,
    );
}

impl Default for TooltipProviderProps {
    fn default() -> Self {
        Self {
            options: provider_options(),
        }
    }
}

/// The tooltips inside share its delays (`TooltipProvider`; shadcn's
/// opens at once): a plain `div` its caller lays out. One tooltip is open
/// in the window whatever its provider.
#[must_use]
pub fn tooltip_provider() -> TooltipProviderProps {
    TooltipProviderProps::default()
}

impl TooltipProviderProps {
    /// How long the pointer rests before a tooltip opens (`:delay-duration`).
    #[must_use]
    pub fn delay_duration(mut self, delay: Duration) -> Self {
        self.options.delay = delay;
        self
    }

    /// How long after one closes another opens at once
    /// (`:skip-delay-duration`, 300ms).
    #[must_use]
    pub fn skip_delay_duration(mut self, delay: Duration) -> Self {
        self.options.skip_delay = delay;
        self
    }

    /// Place a child under this tooltip provider so it inherits timing policy.
    pub fn child(self, child: impl IntoElement) -> Element {
        let child = child.into_element();
        gui::component::once::component(move || {
            provide(TooltipProvider::new(move || self.options));
            div().named("tooltip-provider").child(child)
        })
        .into_element()
    }
}

/// A tooltip owns both its trigger and the content that describes it.
pub struct TooltipRoot {
    trigger: Div,
    content: Element,
    root: Div,
    open: Bind<bool>,
    delay: Option<Duration>,
    side: Side,
    align: SideAlign,
    enabled: std::rc::Rc<dyn Fn() -> bool>,
}

/// Attach a tooltip panel to a trigger, opened by hover or keyboard focus.
#[must_use]
pub fn tooltip(trigger: impl Into<Div>, content: impl IntoElement) -> TooltipRoot {
    TooltipRoot {
        trigger: trigger.into(),
        content: content.into_element(),
        root: div().named("tooltip").display(Display::Flex).inline(true),
        open: Bind::default(),
        delay: None,
        side: Side::Top,
        align: SideAlign::Center,
        enabled: std::rc::Rc::new(|| true),
    }
}

impl TooltipRoot {
    /// Evaluate whether the tooltip may open as the caller's state changes.
    #[must_use]
    pub fn enabled_when(mut self, enabled: impl Fn() -> bool + 'static) -> Self {
        self.enabled = std::rc::Rc::new(enabled);
        self
    }

    /// Bind the visible state to a caller-owned model.
    #[must_use]
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// Set the initial visible state for an uncontrolled tooltip.
    #[must_use]
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Notify the caller when the requested visible state changes.
    #[must_use]
    pub fn on_open_change(mut self, callback: impl Into<gui::Callback<bool>>) -> Self {
        self.open = self.open.on_change(callback);
        self
    }

    /// Set the wait before pointer hover opens the tooltip.
    #[must_use]
    pub fn delay_duration(mut self, delay: Duration) -> Self {
        self.delay = Some(delay);
        self
    }

    /// Choose the preferred side of the trigger for the floating panel.
    #[must_use]
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Align the panel along the preferred side of the trigger.
    #[must_use]
    pub fn align(mut self, align: SideAlign) -> Self {
        self.align = align;
        self
    }

    /// Set the tooltip panel's width.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.root = self.root.width(width.into());
        self
    }
}

impl IntoElement for TooltipRoot {
    fn into_element(self) -> Element {
        let Self {
            root,
            trigger,
            content,
            open,
            delay,
            side,
            align,
            enabled,
        } = self;
        gui::component::once::component(move || {
            let theme = use_theme();
            let design = crate::use_design();
            let tip = Tooltip::new(
                gui::component::once::use_model(open),
                TooltipProvider::nearest_or_window(provider_options()),
                {
                    let enabled = enabled.clone();
                    move || {
                        TooltipOverrides::default()
                            .delay(delay)
                            .disabled((!enabled()).then_some(true))
                    }
                },
            );
            root.child(tip.trigger(trigger)).child(gui::component::show(
                move || enabled() && tip.presence() == Presence::Open,
                move || {
                    let at = Popper::DEFAULT.side(side).align(align).side_offset(4.0);
                    let surface = popper(div(), Origin::Anchor)
                        .named("tooltip-content")
                        .background(theme.bind_ink(crate::theme::Tone::role(ColorRole::Foreground)))
                        .text_color(theme.bind_ink(crate::theme::Tone::role(ColorRole::Background)))
                        .radius(move || theme.corner(design.tooltip().corner))
                        .padding_x(12.0)
                        .padding_y(6.0)
                        .text_size(12.0)
                        .line_height(16.0)
                        .text_wrap(WrapStyle::Balance)
                        .child(content.clone())
                        // Placement can flip at a viewport edge. Build the arrow on its resolved side.
                        .child(gui::component::each(
                            move || {
                                let Some(placement) = tip.placement() else {
                                    return Vec::new();
                                };
                                let ink = theme.color(ColorRole::Foreground);
                                vec![(placement.side, ink.to_rgba().map(f32::to_bits))]
                            },
                            |(side, ink)| (std::mem::discriminant(side), *ink),
                            |row| {
                                let (side, bits) = row.item_untracked();
                                let [r, g, b, a] = bits.map(f32::from_bits);
                                tooltip_arrow(side, Color { r, g, b, a })
                            },
                        ));
                    tip.floating(surface, &at)
                },
            ))
        })
        .into_element()
    }
}

/// `TooltipArrow` as shadcn styles it (`size-2.5 rotate-45 rounded-xs
/// translate-y-[calc(-50%_-_2px)]`): a 10px square turned to a diamond whose
/// centre sits 2px inside the edge facing the trigger, so half a diamond
/// points out of the tooltip.
fn tooltip_arrow(side: Side, color: Color) -> gui::Figures {
    const SQUARE: f32 = 10.0;
    const RADIUS: f32 = 2.0;
    const INSET: f32 = 2.0;
    let half_diagonal = SQUARE * FRAC_1_SQRT_2;
    let box_size = half_diagonal * 2.0;
    let out = px(INSET - half_diagonal);
    // Back by half its box, to centre it on the edge.
    let shift = half_diagonal;
    let arrow = figures(vec![diamond(SQUARE / 2.0, RADIUS, half_diagonal).fill(color)])
        .named("tooltip-arrow")
        .pass_through()
        .position(Position::Absolute)
        .size(box_size);
    match side {
        Side::Top => arrow.bottom(out).left(pct(50.0)).margin_left(-shift),
        Side::Bottom => arrow.top(out).left(pct(50.0)).margin_left(-shift),
        Side::Left => arrow.right(out).top(pct(50.0)).margin_top(-shift),
        Side::Right => arrow.left(out).top(pct(50.0)).margin_top(-shift),
    }
}

/// A square of half-side `h` with corners rounded by `r`, turned 45° and
/// centred at `(c, c)`.
fn diamond(h: f32, r: f32, c: f32) -> PathBuilder {
    let turn = |x: f32, y: f32| ((x - y).mul_add(FRAC_1_SQRT_2, c), (x + y).mul_add(FRAC_1_SQRT_2, c));
    // Each corner: where its rounding starts, the corner itself, where it ends.
    let corners = [
        ((h - r, -h), (h, -h), (h, r - h)),
        ((h, h - r), (h, h), (h - r, h)),
        ((r - h, h), (-h, h), (-h, h - r)),
        ((-h, r - h), (-h, -h), (r - h, -h)),
    ];
    let (sx, sy) = turn(r - h, -h);
    let mut shape = Path::builder().move_to(sx, sy);
    for (start, corner, end) in corners {
        let (ax, ay) = turn(start.0, start.1);
        let (cx, cy) = turn(corner.0, corner.1);
        let (ex, ey) = turn(end.0, end.1);
        shape = shape.line_to(ax, ay).quad_to(cx, cy, ex, ey);
    }
    shape.close()
}
