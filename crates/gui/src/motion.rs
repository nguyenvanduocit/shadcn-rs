//! Motion, the CSS way. A property listed in a node's transition eases from
//! its old value to its new one ([`MotionStyle::transition`]); a node plays a
//! keyframe [`Animation`] from the frame it first has it
//! ([`MotionStyle::animation`]); and a node that leaves the tree stays
//! painted, inert, while its exit animation plays ([`MotionStyle::exit`],
//! reka's `Presence`).
//!
//! A node is the same node across frames when its [`NodeId`] is (keys keep
//! it through a reorder, ADR-0026). The presence ledger keeps each exiting
//! row mounted until its animation ends. Layout samples motion by node id
//! on the frame clock and releases its state when the ledger drops the row.

use crate::hash::Map;
use std::ops::BitOr;
use std::rc::Rc;
use std::sync::Arc;

use crate::clock;
use crate::color::Color;
use crate::element::Element;
use crate::geometry::{NodeId, NodePath, PathSeg};
use crate::style::{Calc, Edges, Length, Ring, Shadow, Style};

/// A CSS timing function: how far along a value is at a share of its time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Easing {
    /// Advance at a constant rate over the interval.
    Linear,
    /// `cubic-bezier(x1, y1, x2, y2)`.
    CubicBezier(f32, f32, f32, f32),
}

impl Easing {
    /// CSS `ease`, an animation's default timing.
    pub const EASE: Self = Self::CubicBezier(0.25, 0.1, 0.25, 1.0);
    /// CSS `ease-in`.
    pub const EASE_IN: Self = Self::CubicBezier(0.42, 0.0, 1.0, 1.0);
    /// CSS `ease-out`.
    pub const EASE_OUT: Self = Self::CubicBezier(0.0, 0.0, 0.58, 1.0);
    /// CSS `ease-in-out`.
    pub const EASE_IN_OUT: Self = Self::CubicBezier(0.42, 0.0, 0.58, 1.0);
    /// `cubic-bezier(0.4, 0, 1, 1)`, leaving fast (Material's accelerate
    /// curve; Tailwind's `--ease-in`).
    pub const ACCELERATE: Self = Self::CubicBezier(0.4, 0.0, 1.0, 1.0);
    /// `cubic-bezier(0, 0, 0.2, 1)`, arriving slow (Material's decelerate
    /// curve; Tailwind's `--ease-out`).
    pub const DECELERATE: Self = Self::CubicBezier(0.0, 0.0, 0.2, 1.0);
    /// `cubic-bezier(0.4, 0, 0.2, 1)` (Material's standard curve;
    /// Tailwind's `--ease-in-out`), a transition's default timing.
    pub const STANDARD: Self = Self::CubicBezier(0.4, 0.0, 0.2, 1.0);

    /// The output progress at input progress `x` (`0.0..=1.0`): the curve's
    /// `y` where its `x` is `x`.
    #[must_use]
    pub fn at(self, x: f32) -> f32 {
        let Self::CubicBezier(x1, y1, x2, y2) = self else {
            return x;
        };
        if x == 0.0 || x == 1.0 {
            return x;
        }
        let x = f64::from(x);
        let bezier = |t: f64, p1: f32, p2: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * f64::from(p1) + 3.0 * u * t * t * f64::from(p2) + t * t * t
        };
        // Round only the final progress. A single-precision inversion can
        // move transformed glyph edges across a coverage boundary.
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        for _ in 0..48 {
            let mid = f64::midpoint(lo, hi);
            let abscissa = bezier(mid, x1, x2);
            // A stationary midpoint can share its rounded x with adjacent t's.
            if abscissa == x {
                return crate::convert::f64_to_f32(bezier(mid, y1, y2));
            }
            if abscissa < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        crate::convert::f64_to_f32(bezier(f64::midpoint(lo, hi), y1, y2))
    }
}

/// The properties a transition eases (CSS `transition-property`), as
/// Tailwind's `transition-*` utilities list them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Properties(u16);

impl Properties {
    /// Disable interpolation for all properties.
    pub const NONE: Self = Self(0);
    /// `color`: the text colour (and the icons that take it).
    pub const COLOR: Self = Self(1);
    /// Interpolate changes to the background.
    pub const BACKGROUND: Self = Self(2);
    /// Interpolate changes to the border colour.
    pub const BORDER_COLOR: Self = Self(4);
    /// Interpolate changes to the node's opacity.
    pub const OPACITY: Self = Self(8);
    /// `box-shadow`: the shadows and the ring Tailwind draws as one.
    pub const SHADOW: Self = Self(16);
    /// `transform`, `translate`, `scale`, `scale_x`, `scale_y`, `rotate`.
    pub const TRANSFORM: Self = Self(32);
    /// Interpolate changes to the laid-out width.
    pub const WIDTH: Self = Self(64);
    /// Interpolate changes to the laid-out height.
    pub const HEIGHT: Self = Self(128);
    /// Interpolate changes to the outer margins.
    pub const MARGIN: Self = Self(256);
    /// Interpolate changes to the inner padding.
    pub const PADDING: Self = Self(512);
    /// `top`, `right`, `bottom`, `left`.
    pub const INSET: Self = Self(1024);
    /// `transition-colors`.
    pub const COLORS: Self = Self(1 | 2 | 4);
    /// `transition`: colours, opacity, shadow and transform.
    pub const DEFAULT: Self = Self(1 | 2 | 4 | 8 | 16 | 32);
    /// `transition-all`.
    pub const ALL: Self = Self(u16::MAX);

    /// Whether every property of `other` is listed.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Properties {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// How a node moves, as CSS's `transition` and `animation` properties and
/// Tailwind's `duration-*`, `ease-*` and `delay-*` say.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct MotionStyle {
    /// What eases to a new value instead of jumping to it.
    pub transition: Properties,
    /// `duration-*`, in seconds: the transitions' and every themed animation's.
    pub duration: Option<f32>,
    /// `ease-*`: the transitions' and every themed animation's.
    pub easing: Option<Easing>,
    /// `delay-*`, in seconds, before a transition starts.
    pub delay: Option<f32>,
    /// What plays from the frame the node first has it, or has a new one.
    pub animation: Option<Rc<Animation>>,
    /// What plays when the node leaves the tree; it stays painted, inert,
    /// until that ends (`data-[state=closed]:animate-out` under reka's `Presence`).
    pub exit: Option<Rc<Animation>>,
    /// Told each [`Stage`] the node reaches, as it reaches it
    /// ([`crate::Div::on_stage`]).
    pub report: Option<StageReport>,
}

impl MotionStyle {
    gui_api!(
        /// Set [`transition`](Self::transition).
        transition: Properties => [const],
        /// Set [`duration`](Self::duration).
        duration: Option<f32> => [const],
        /// Set [`easing`](Self::easing).
        easing: Option<Easing> => [const],
        /// Set [`delay`](Self::delay).
        delay: Option<f32> => [const],
        /// Set [`animation`](Self::animation).
        animation: Option<Rc<Animation>> => [],
        /// Set [`exit`](Self::exit).
        exit: Option<Rc<Animation>> => [],
        /// Set [`report`](Self::report).
        report: Option<StageReport> => [],
    );
}

/// A point in a node's life its look's animations mark (reka's `Presence`
/// events `enter`, `after-enter`, `leave`, `after-leave`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    /// It is laid out for the first time (or again, back before its exit
    /// ended): its entry animation, if any, starts.
    Entering,
    /// Its entry animation ended, or it has none (an endless one never
    /// ends).
    Entered,
    /// It left the tree: its exit animation, if any, starts.
    Exiting,
    /// Its exit ended (or it had none, or its parent left first): it is
    /// gone from the screen.
    Exited,
}

/// What a node is told of its [`Stage`]s: run after the layout pass that
/// reached each, in order, every one of them, as the work of the owner
/// that built the node (none once it is disposed).
#[derive(Clone)]
#[non_exhaustive]
pub struct StageReport(pub Rc<dyn Fn(Stage)>, pub Option<crate::component::Owner>);

/// The same closure is the same report.
impl PartialEq for StageReport {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for StageReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StageReport")
    }
}

impl MotionStyle {
    /// Whether it sets anything moving.
    fn moves(&self) -> bool {
        self.transition != Properties::NONE || self.animation.is_some() || self.exit.is_some() || self.report.is_some()
    }

    /// When its exit, started at `since`, ends (nanoseconds on the frame
    /// clock); `None` with no exit, or an endless one (K4d, D041: what a
    /// control node's leaving row waits for).
    pub(crate) fn exit_end(&self, since: u64) -> Option<u64> {
        let exit = self.exit.as_ref()?;
        let (duration, _) = exit.timing(self);
        exit.end(since, duration)
    }
}

/// A height a keyframe sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extent {
    /// Set an explicit height in logical pixels.
    Px(f32),
    /// The height the node takes without one (reka's
    /// `--reka-accordion-content-height`, measured once it has laid out).
    Natural,
}

/// The values one keyframe sets; what it leaves `None` follows the node's
/// own value.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Pose {
    /// Opacity to reach at this keyframe.
    pub opacity: Option<f32>,
    /// Gaussian standard deviation in logical pixels. Replaces the first
    /// blur in the filter list, or adds one if the node has none.
    pub blur: Option<f32>,
    /// Horizontal displacement in pixels or relative to the node's width.
    pub translate_x: Option<Calc>,
    /// Vertical displacement in pixels or relative to the node's height.
    pub translate_y: Option<Calc>,
    /// Pixels toward the layer's anchor (see [`crate::style::Transform::toward_anchor`]).
    pub toward_anchor: Option<f32>,
    /// Uniform scale factor to reach at this keyframe.
    pub scale: Option<f32>,
    /// Degrees.
    pub rotate: Option<f32>,
    /// Height to use when this pose is sampled.
    pub height: Option<Extent>,
    /// `background-position-x`, a fraction of the room the background tile moves in.
    pub background_x: Option<f32>,
}

macro_rules! pose_setters {
    ($($(#[$doc:meta])* $field:ident: $ty:ty),+ $(,)?) => {
        $(
            $(#[$doc])*
            #[must_use]
            pub const fn $field(mut self, value: $ty) -> Self {
                self.$field = value;
                self.normalized()
            }
        )+
    };
}

impl Pose {
    pose_setters!(
        /// Set [`opacity`](Self::opacity).
        opacity: Option<f32>,
        /// Set [`blur`](Self::blur). Non-finite and negative values use zero.
        blur: Option<f32>,
        /// Set [`translate_x`](Self::translate_x).
        translate_x: Option<Calc>,
        /// Set [`translate_y`](Self::translate_y).
        translate_y: Option<Calc>,
        /// Set [`toward_anchor`](Self::toward_anchor).
        toward_anchor: Option<f32>,
        /// Set [`scale`](Self::scale).
        scale: Option<f32>,
        /// Set [`rotate`](Self::rotate).
        rotate: Option<f32>,
        /// Set [`height`](Self::height).
        height: Option<Extent>,
        /// Set [`background_x`](Self::background_x).
        background_x: Option<f32>,
    );

    const fn normalized(mut self) -> Self {
        use crate::style::{blur_sigma, finite_or};
        const fn finite(value: Option<f32>, identity: f32) -> Option<f32> {
            match value {
                Some(v) => Some(finite_or(v, identity)),
                None => None,
            }
        }
        const fn distance(value: Option<Calc>) -> Option<Calc> {
            match value {
                Some(v) => Some(v.finite()),
                None => None,
            }
        }
        self.opacity = finite(self.opacity, 1.0);
        self.scale = finite(self.scale, 1.0);
        self.rotate = finite(self.rotate, 0.0);
        self.toward_anchor = finite(self.toward_anchor, 0.0);
        self.background_x = finite(self.background_x, 0.0);
        self.translate_x = distance(self.translate_x);
        self.translate_y = distance(self.translate_y);
        self.blur = match self.blur {
            Some(v) => Some(blur_sigma(v)),
            None => None,
        };
        if let Some(Extent::Px(px)) = self.height
            && !px.is_finite()
        {
            self.height = None;
        }
        self
    }
}

/// Where an [`Animation::enter`] slides in from, or an
/// [`Animation::exit`] slides out to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slide {
    /// Along the row: `Calc::px(-8.0)` comes in from 8 px to the left,
    /// `Calc::fraction(1.0)` leaves by its own width to the right.
    X(Calc),
    /// Down the column: `Calc::px(-8.0)` comes in from 8 px above.
    Y(Calc),
    /// This many pixels toward the anchor of its layer, on whichever side
    /// the layer opened ([`crate::Placement::side`]; reka's `data-side`
    /// with tw-animate's four `slide-in-from-*` at once).
    FromAnchor(f32),
}

/// A keyframe: a [`Pose`] at a share `at` (`0.0..=1.0`) of the animation.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Keyframe {
    /// Fraction of the animation duration at which the pose is reached.
    pub at: f32,
    /// Property values to reach at this time.
    pub pose: Pose,
}

impl Keyframe {
    /// Place a pose at a fraction of the animation duration. A non-finite
    /// fraction uses zero, and non-finite pose inputs use their identity.
    #[must_use]
    pub const fn new(at: f32, pose: Pose) -> Self {
        Self {
            at: crate::style::finite_or(at, 0.0),
            pose: pose.normalized(),
        }
    }

    /// Set [`at`](Self::at), using zero for a non-finite value.
    #[must_use]
    pub const fn at(self, value: f32) -> Self {
        Self::new(value, self.pose)
    }

    /// Set [`pose`](Self::pose), using identity values for non-finite inputs.
    #[must_use]
    pub const fn pose(self, value: Pose) -> Self {
        Self::new(self.at, value)
    }
}

/// A keyframe animation (`@keyframes` with its `animation` timing).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Animation {
    /// Poses in the order sampled by the animation.
    pub keyframes: Vec<Keyframe>,
    /// One iteration, in seconds.
    pub duration: f32,
    /// Easing applied between successive poses.
    pub easing: Easing,
    /// Seconds to wait before playback.
    pub delay: f32,
    /// How many times it runs; `None` runs forever.
    pub iterations: Option<f32>,
    /// Whether playback runs backwards.
    pub reverse: bool,
    /// The node's `duration-*` and `ease-*` win over the animation's own, as
    /// tw-animate's `var(--tw-duration, …)` and `var(--tw-ease, …)` let them.
    pub themed: bool,
    /// It plays only on a node that appears under a parent already shown.
    pub after_mount: bool,
}

impl Animation {
    gui_api!(
        /// Set [`duration`](Self::duration).
        duration: f32 => [const],
        /// Set [`easing`](Self::easing).
        easing: Easing => [const],
        /// Set [`delay`](Self::delay).
        delay: f32 => [const],
        /// Set [`iterations`](Self::iterations).
        iterations: Option<f32> => [const],
        /// Set [`reverse`](Self::reverse).
        reverse: bool => [const],
        /// Set [`themed`](Self::themed).
        themed: bool => [const],
        /// Set [`after_mount`](Self::after_mount).
        after_mount: bool => [const],
    );
}

impl Animation {
    /// `keyframes` once over `duration` seconds, each segment eased by `easing`.
    #[must_use]
    pub fn new(keyframes: Vec<Keyframe>, duration: f32, easing: Easing) -> Self {
        Self {
            keyframes,
            duration,
            easing,
            delay: 0.0,
            iterations: Some(1.0),
            reverse: false,
            themed: false,
            after_mount: false,
        }
        .normalized()
    }

    /// Set [`keyframes`](Self::keyframes), normalizing each keyframe's inputs.
    #[must_use]
    pub fn keyframes(mut self, value: Vec<Keyframe>) -> Self {
        self.keyframes = value;
        self.normalized()
    }

    pub(crate) fn normalized(mut self) -> Self {
        for k in &mut self.keyframes {
            *k = Keyframe::new(k.at, k.pose);
        }
        self
    }

    fn blurs(&self) -> bool {
        self.keyframes.iter().any(|k| k.pose.blur.is_some())
    }

    /// Run forever (`infinite`).
    #[must_use]
    pub fn infinite(self) -> Self {
        Self {
            iterations: None,
            ..self
        }
    }

    /// tw-animate's `animate-in`: from the pose its modifiers set to the
    /// node's own, over `--tw-duration` (150ms) with `--tw-ease` (`ease`).
    #[must_use]
    pub fn enter() -> Self {
        Self::new(
            vec![Keyframe {
                at: 0.0,
                pose: Pose::default(),
            }],
            0.15,
            Easing::EASE,
        )
        .themed(true)
    }

    /// tw-animate's `animate-out`: from the node's own pose to the one its
    /// modifiers set.
    #[must_use]
    pub fn exit() -> Self {
        Self::new(
            vec![Keyframe {
                at: 1.0,
                pose: Pose::default(),
            }],
            0.15,
            Easing::EASE,
        )
        .themed(true)
    }

    /// The pose of an [`Animation::enter`] or [`Animation::exit`] its modifiers edit.
    fn edge(mut self, f: impl FnOnce(&mut Pose)) -> Self {
        if let Some(k) = self.keyframes.first_mut() {
            f(&mut k.pose);
        }
        self
    }

    /// `fade-in-n`, `fade-out-n`: opacity `n / 100` at the edge (`fade-in` is `fade(0.0)`).
    #[must_use]
    pub fn fade(self, opacity: f32) -> Self {
        self.edge(|p| p.opacity = Some(opacity))
    }

    /// `zoom-in-n`, `zoom-out-n`: scale `n / 100` at the edge.
    #[must_use]
    pub fn zoom(self, scale: f32) -> Self {
        self.edge(|p| p.scale = Some(scale))
    }

    /// Where it slides from (`slide-in-from-*`) or to (`slide-out-to-*`)
    /// at the edge.
    #[must_use]
    pub fn slide(self, slide: Slide) -> Self {
        self.edge(|p| match slide {
            Slide::X(x) => p.translate_x = Some(x),
            Slide::Y(y) => p.translate_y = Some(y),
            Slide::FromAnchor(px) => p.toward_anchor = Some(px),
        })
    }

    /// `animate-accordion-down` (and `animate-collapsible-down`): height
    /// from 0 to the content's, 200ms `ease-out`.
    #[must_use]
    pub fn accordion_down() -> Self {
        let at = |at, h| Keyframe {
            at,
            pose: Pose {
                height: Some(h),
                ..Pose::default()
            },
        };
        Self::new(
            vec![at(0.0, Extent::Px(0.0)), at(1.0, Extent::Natural)],
            0.2,
            Easing::EASE_OUT,
        )
        .themed(true)
    }

    /// `animate-accordion-up` (and `animate-collapsible-up`): height from the
    /// content's to 0.
    #[must_use]
    pub fn accordion_up() -> Self {
        let at = |at, h| Keyframe {
            at,
            pose: Pose {
                height: Some(h),
                ..Pose::default()
            },
        };
        Self::new(
            vec![at(0.0, Extent::Natural), at(1.0, Extent::Px(0.0))],
            0.2,
            Easing::EASE_OUT,
        )
        .themed(true)
    }

    /// `animate-spin`: one linear turn a second, forever.
    #[must_use]
    pub fn spin() -> Self {
        Self::new(
            vec![Keyframe {
                at: 1.0,
                pose: Pose {
                    rotate: Some(360.0),
                    ..Pose::default()
                },
            }],
            1.0,
            Easing::Linear,
        )
        .infinite()
    }

    /// `animate-pulse`: opacity to 0.5 and back every two seconds,
    /// `cubic-bezier(0.4, 0, 0.6, 1)`.
    #[must_use]
    pub fn pulse() -> Self {
        Self::new(
            vec![Keyframe {
                at: 0.5,
                pose: Pose {
                    opacity: Some(0.5),
                    ..Pose::default()
                },
            }],
            2.0,
            Easing::CubicBezier(0.4, 0.0, 0.6, 1.0),
        )
        .infinite()
    }

    /// `animate-caret-blink`: shown at 0%, 70% and 100%, hidden at 20% and
    /// 50%, 1.25s `ease-out`, for as long as a caret blinks
    /// (`crate::paint::CARET_BLINK_TIMEOUT`) and then shown: CSS's
    /// `infinite` would keep an idle window drawing every frame of it
    /// forever. A caret that moves is a new one, and blinks again.
    #[must_use]
    pub fn caret_blink() -> Self {
        const PERIOD: f32 = 1.25;
        let at = |at, opacity| Keyframe {
            at,
            pose: Pose {
                opacity: Some(opacity),
                ..Pose::default()
            },
        };
        Self::new(
            vec![at(0.0, 1.0), at(0.2, 0.0), at(0.5, 0.0), at(0.7, 1.0), at(1.0, 1.0)],
            PERIOD,
            Easing::EASE_OUT,
        )
        .iterations(Some((crate::paint::CARET_BLINK_TIMEOUT / PERIOD).ceil()))
    }

    /// How long and how it runs on a node styled `style`.
    fn timing(&self, style: &MotionStyle) -> (f32, Easing) {
        if self.themed {
            (
                style.duration.unwrap_or(self.duration),
                style.easing.unwrap_or(self.easing),
            )
        } else {
            (self.duration, self.easing)
        }
    }

    /// When it ends (nanoseconds on the frame clock), `duration` seconds an
    /// iteration after `start`; never when infinite.
    fn end(&self, start: u64, duration: f32) -> Option<u64> {
        self.iterations
            .map(|n| clock::shifted(start, self.delay + duration * n))
    }

    fn phase(&self, start: Option<u64>, duration: f32, now: u64) -> Playback {
        if let Some(start) = start {
            let begins = clock::shifted(start, self.delay);
            if now < begins {
                return Playback::Waiting;
            }
        }
        let elapsed = start.map_or(f32::INFINITY, |s| (clock::span(s, now) - self.delay).max(0.0));
        if duration <= 0.0 || self.iterations.is_some_and(|n| elapsed >= duration * n) {
            Playback::Ended
        } else {
            Playback::Active(elapsed)
        }
    }

    /// Whether it moves something only a UI frame shows: a height, which
    /// lays out again.
    fn lays_out(&self) -> bool {
        self.keyframes.iter().any(|k| k.pose.height.is_some())
    }

    /// Whether it moves its background's position.
    fn slides(&self) -> bool {
        self.keyframes.iter().any(|k| k.pose.background_x.is_some())
    }

    fn reads_natural_height(&self) -> bool {
        self.keyframes
            .iter()
            .any(|k| matches!(k.pose.height, Some(Extent::Natural)))
    }

    fn moves_transform(&self) -> bool {
        self.keyframes.iter().any(|k| {
            let p = &k.pose;
            p.translate_x.is_some()
                || p.translate_y.is_some()
                || p.toward_anchor.is_some()
                || p.scale.is_some()
                || p.rotate.is_some()
        })
    }
}

/// Values that ease from one to another.
trait Mix: Clone + PartialEq {
    fn mix(&self, to: &Self, t: f32) -> Self;
}

impl Mix for f32 {
    fn mix(&self, to: &Self, t: f32) -> Self {
        self + (to - self) * t
    }
}

impl Mix for Calc {
    fn mix(&self, to: &Self, t: f32) -> Self {
        Self {
            fraction: self.fraction.mix(&to.fraction, t),
            px: self.px.mix(&to.px, t),
            ch: self.ch.mix(&to.ch, t),
        }
    }
}

impl Mix for Color {
    fn mix(&self, to: &Self, t: f32) -> Self {
        self.mix_oklab(*to, t)
    }
}

/// A background or border colour: none is transparent.
impl Mix for Option<Color> {
    fn mix(&self, to: &Self, t: f32) -> Self {
        if self.is_none() && to.is_none() {
            return None;
        }
        let (a, b) = (self.unwrap_or(Color::TRANSPARENT), to.unwrap_or(Color::TRANSPARENT));
        Some(a.mix(&b, t))
    }
}

/// Tailwind draws the ring as a box shadow, which eases from `0 0 #0000`.
impl Mix for Option<Ring> {
    fn mix(&self, to: &Self, t: f32) -> Self {
        let none = |r: &Ring| Ring {
            width: 0.0,
            offset: r.offset,
            color: Color::TRANSPARENT,
            corners: r.corners,
        };
        match (self, to) {
            (None, None) => None,
            (a, b) => {
                // A ring easing in or out keeps the offset and corners of
                // the one shown; between two, the corners switch halfway.
                let (a, b) = match (a, b) {
                    (Some(a), Some(b)) => (*a, *b),
                    (Some(a), None) => (*a, none(a)),
                    (None, Some(b)) => (none(b), *b),
                    (None, None) => return None,
                };
                Some(Ring {
                    width: a.width.mix(&b.width, t),
                    offset: a.offset.mix(&b.offset, t),
                    color: a.color.mix(&b.color, t),
                    corners: if t < 0.5 { a.corners } else { b.corners },
                })
            }
        }
    }
}

/// CSS pads the shorter shadow list with transparent zero shadows.
impl Mix for crate::style::Shadows {
    fn mix(&self, to: &Self, t: f32) -> Self {
        let none = Shadow {
            x: 0.0,
            y: 0.0,
            blur: 0.0,
            spread: 0.0,
            color: Color::TRANSPARENT,
        };
        (0..self.len().max(to.len()))
            .map(|i| {
                let (a, b) = (self.get(i).copied().unwrap_or(none), to.get(i).copied().unwrap_or(none));
                Shadow {
                    x: a.x.mix(&b.x, t),
                    y: a.y.mix(&b.y, t),
                    blur: a.blur.mix(&b.blur, t),
                    spread: a.spread.mix(&b.spread, t),
                    color: a.color.mix(&b.color, t),
                }
            })
            .collect()
    }
}

/// Lengths of one unit ease; `auto` against a length does not, and flips half way.
impl<T: Mix> Mix for Edges<T> {
    fn mix(&self, to: &Self, t: f32) -> Self {
        Self {
            top: self.top.mix(&to.top, t),
            right: self.right.mix(&to.right, t),
            bottom: self.bottom.mix(&to.bottom, t),
            left: self.left.mix(&to.left, t),
        }
    }
}

impl Mix for Length {
    fn mix(&self, to: &Self, t: f32) -> Self {
        match (self, to) {
            (Self::Px(a), Self::Px(b)) => Self::Px(a.mix(b, t)),
            (Self::Fraction(a), Self::Fraction(b)) => Self::Fraction(a.mix(b, t)),
            (Self::Calc { fraction: fa, px: pa }, Self::Calc { fraction: fb, px: pb }) => Self::Calc {
                fraction: fa.mix(fb, t),
                px: pa.mix(pb, t),
            },
            _ if t < 0.5 => *self,
            _ => *to,
        }
    }
}

/// When a transition runs and how.
#[derive(Clone, Copy)]
struct Timing {
    duration: f32,
    easing: Easing,
    delay: f32,
}

/// One running transition (css-transitions-1 §3).
#[derive(Clone, Debug, PartialEq)]
struct Run<T> {
    from: T,
    to: T,
    /// Logical start in nanoseconds. A negative delay may place it before clock zero.
    start: i128,
    duration: f32,
    easing: Easing,
    /// What a reversal back to it is measured against.
    reversing_from: T,
    reversing_factor: f32,
}

impl<T> Run<T> {
    fn end(&self) -> u64 {
        let end = self.start.saturating_add(i128::from(clock::span_nanos(self.duration)));
        u64::try_from(end.max(0)).unwrap_or(u64::MAX)
    }
}

impl<T: Mix> Run<T> {
    fn output(&self, now: u64) -> f32 {
        let elapsed = i128::from(now).saturating_sub(self.start);
        if elapsed < 0 {
            return 0.0;
        }
        if self.duration <= 0.0 {
            return 1.0;
        }
        let seconds = clock::seconds_of(u64::try_from(elapsed).unwrap_or(u64::MAX));
        let progress = (seconds / self.duration).clamp(0.0, 1.0);
        // The cubic solver approximates interior points; its endpoints are known.
        match progress {
            0.0 | 1.0 => progress,
            _ => self.easing.at(progress),
        }
    }

    fn value(&self, now: u64) -> T {
        match self.output(now) {
            0.0 => self.from.clone(),
            1.0 => self.to.clone(),
            t => self.from.mix(&self.to, t),
        }
    }
}

/// A transitioned property: the value it is going to, and the run there.
#[derive(Clone)]
struct Track<T> {
    target: T,
    /// Boxed: a node keeps its targets always, a run only while it eases.
    run: Option<Box<Run<T>>>,
}

impl<T: Clone> Track<T> {
    /// Its run, while one runs at `now`.
    fn live(&self, now: u64) -> Option<Run<T>> {
        self.run.as_deref().filter(|r| now < r.end()).cloned()
    }
}

/// What the frame being built still has moving.
#[derive(Default)]
struct Busy {
    /// When the last finite run ends, nanoseconds on the frame clock.
    until: Option<u64>,
    /// A loop plays.
    looping: bool,
}

impl Busy {
    fn ends_at(&mut self, end: u64) {
        self.until = Some(self.until.map_or(end, |u| u.max(end)));
    }
}

/// The value of a transitioned property this frame: `after` when it has not
/// changed or does not transition (`timing` is `None`), else eased from what
/// shows now.
fn transition<T: Mix>(track: &mut Option<Track<T>>, after: T, timing: Option<Timing>, now: u64, busy: &mut Busy) -> T {
    let Some(track) = track else {
        // A node's first values show as they are, as CSS starts no
        // transition on an element's first style.
        *track = Some(Track {
            target: after.clone(),
            run: None,
        });
        return after;
    };
    if track.run.as_ref().is_some_and(|r| now >= r.end()) {
        track.run = None;
    }
    if after != track.target {
        let current = track
            .run
            .as_ref()
            .map_or_else(|| track.target.clone(), |r| r.value(now));
        track.run = match timing.filter(|t| t.duration + t.delay > 0.0) {
            _ if current == after => None,
            None => None,
            Some(t) => {
                // Going back to where a run began: as much shorter as the
                // way back is (the spec's reversing shortening factor).
                let (factor, reversing_from) = if let Some(r) = &track.run
                    && r.reversing_from == after
                {
                    let factor = (r.output(now) * r.reversing_factor + (1.0 - r.reversing_factor))
                        .abs()
                        .clamp(0.0, 1.0);
                    (factor, r.to.clone())
                } else {
                    (1.0, current.clone())
                };
                let delay = if t.delay < 0.0 { t.delay * factor } else { t.delay };
                let offset = i128::from(clock::span_nanos(delay.abs()));
                Some(Run {
                    from: current,
                    to: after.clone(),
                    start: if delay < 0.0 {
                        i128::from(now).saturating_sub(offset)
                    } else {
                        i128::from(now).saturating_add(offset)
                    },
                    duration: t.duration * factor,
                    easing: t.easing,
                    reversing_from,
                    reversing_factor: factor,
                })
            }
        }
        .filter(|r| now < r.end())
        .map(Box::new);
        track.target = after;
    }
    match &track.run {
        Some(r) => {
            busy.ends_at(r.end());
            r.value(now)
        }
        None => track.target.clone(),
    }
}

/// An animation playing on a node since `start`.
#[derive(Clone)]
struct Playing {
    animation: Rc<Animation>,
    retained_exit: bool,
    /// When it started, nanoseconds on the frame clock; `None`: long ago
    /// (one ended as it started, or ended early).
    start: Option<u64>,
}

/// A zero-duration animation steps directly from waiting to ended.
enum Playback {
    Waiting,
    Active(f32),
    Ended,
}

impl Playing {
    /// Whether playback has ended by `now`. A retained exit still contributes its terminal pose.
    fn ended(&self, m: &MotionStyle, now: u64) -> bool {
        let (duration, _) = self.animation.timing(m);
        matches!(self.animation.phase(self.start, duration, now), Playback::Ended)
    }
}

/// Everything [`Motion`] keeps about one node.
#[derive(Clone, Default)]
struct NodeState {
    background: Option<Track<Option<Color>>>,
    border: Option<Track<Option<Color>>>,
    color: Option<Track<Color>>,
    opacity: Option<Track<f32>>,
    ring: Option<Track<Option<Ring>>>,
    shadows: Option<Track<crate::style::Shadows>>,
    translate_x: Option<Track<Calc>>,
    translate_y: Option<Track<Calc>>,
    scale: Option<Track<f32>>,
    axis_scale: [Option<Track<f32>>; 2],
    rotate: Option<Track<f32>>,
    width: Option<Track<Length>>,
    height: Option<Track<Length>>,
    margin: Option<Track<Edges<Length>>>,
    padding: Option<Track<Edges<f32>>>,
    inset: Option<Track<Edges<Length>>>,
    playing: Option<Playing>,
    /// Its height with no animation setting one, for keyframes at [`Extent::Natural`].
    natural: Option<f32>,
    /// Its box this pass is its natural height: record it.
    measure: bool,
    /// It wanted its natural height this pass and had none yet.
    wanted_natural: bool,
    /// Its [`Animation::after_mount`] animation started this pass: it stops
    /// unless its parent was shown the frame before.
    mounting: bool,
    /// What the compositor moves it by, while only its opacity and transform move.
    curves: Option<Arc<Curves>>,
    /// It moves (a transition, an animation, an exit, the compositor's
    /// curves, a height it waits for): it is sampled again next pass.
    busy: bool,
    /// Where it reports its stages, and the last it reported.
    report: Option<StageReport>,
    told: Option<Stage>,
    /// Where it was last sampled: what a subtree leaving is found by.
    path: NodePath,
}

impl NodeState {
    /// Whether a transition of something only a UI frame paints (a colour,
    /// a shadow, a size) runs at `now`.
    fn runs_paint(&self, now: u64) -> bool {
        fn on<T>(t: Option<&Track<T>>, now: u64) -> bool {
            t.is_some_and(|t| t.run.as_ref().is_some_and(|r| now < r.end()))
        }
        on(self.background.as_ref(), now)
            || on(self.border.as_ref(), now)
            || on(self.color.as_ref(), now)
            || on(self.ring.as_ref(), now)
            || on(self.shadows.as_ref(), now)
            || on(self.width.as_ref(), now)
            || on(self.height.as_ref(), now)
            || on(self.margin.as_ref(), now)
            || on(self.padding.as_ref(), now)
            || on(self.inset.as_ref(), now)
    }

    /// Whether a transition of its opacity or transform runs at `now`.
    fn runs_composited(&self, now: u64) -> bool {
        self.opacity.as_ref().is_some_and(|t| t.live(now).is_some()) || self.runs_transform(now)
    }

    fn runs_transform(&self, now: u64) -> bool {
        [&self.scale, &self.rotate]
            .into_iter()
            .chain(&self.axis_scale)
            .any(|t| t.as_ref().is_some_and(|t| t.live(now).is_some()))
            || [&self.translate_x, &self.translate_y]
                .iter()
                .any(|t| t.as_ref().is_some_and(|t| t.live(now).is_some()))
    }

    /// End its transitions and its finite animation.
    fn end_runs(&mut self) {
        fn end<T>(track: &mut Option<Track<T>>) {
            if let Some(t) = track {
                t.run = None;
            }
        }
        end(&mut self.background);
        end(&mut self.border);
        end(&mut self.color);
        end(&mut self.opacity);
        end(&mut self.ring);
        end(&mut self.shadows);
        end(&mut self.translate_x);
        end(&mut self.translate_y);
        end(&mut self.scale);
        for axis in &mut self.axis_scale {
            end(axis);
        }
        end(&mut self.rotate);
        end(&mut self.width);
        end(&mut self.height);
        end(&mut self.margin);
        end(&mut self.padding);
        end(&mut self.inset);
        if let Some(p) = self.playing.as_mut().filter(|p| p.animation.iterations.is_some()) {
            p.start = None;
        }
    }
}

/// What runs, across frames, by node; the pipeline owns one.
#[derive(Clone, Default)]
pub struct Motion {
    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    pub(crate) referee_at: Option<u64>,
    nodes: Map<NodeId, NodeState>,
    /// When the last finite motion of the last pass ends, nanoseconds on
    /// the frame clock.
    settles_at: Option<u64>,
    reduced: bool,
    instant: bool,
    hold_loops: bool,
    /// When the earliest motion the compositor runs alone ends: the UI
    /// lays out once then, to show its end and drop it (ADR-0015);
    /// nanoseconds on the frame clock.
    wake_at: Option<u64>,
    /// Nodes whose after-mount animation started this pass.
    mounting: Vec<(NodeId, NodePath)>,
    /// Stages reached this pass, told once it is laid out.
    stages: Vec<(StageReport, Stage)>,
    /// A node waited for its natural height and has it now: lay out again.
    again: bool,
    /// Bumped when what runs changes for every node at once (reduced
    /// motion, instant, held loops): layout samples each node again.
    generation: u64,
}

impl Motion {
    /// `prefers-reduced-motion: reduce`: transitions and animations take no
    /// time, loops stand still, and a node leaves at once.
    pub fn set_reduced(&mut self, reduced: bool) {
        if self.reduced != reduced {
            self.generation = self.generation.wrapping_add(1);
        }
        self.reduced = reduced;
    }

    /// End every transition, finite animation and exit as it starts, as
    /// Web Animations' `finish()` would at once, while loops play on: a
    /// scripted still of each state an input leads to. Turned on, it ends
    /// what runs now too.
    pub fn set_instant(&mut self, instant: bool) {
        if self.instant != instant {
            self.generation = self.generation.wrapping_add(1);
        }
        self.instant = instant;
        if instant {
            self.finish_all();
        }
    }

    /// End every transition, finite animation and exit running now.
    fn finish_all(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        for state in self.nodes.values_mut() {
            state.end_runs();
        }
    }

    /// Hold every loop at its first frame, as a browser's paused animation
    /// at `currentTime` 0 shows (a still of the page).
    pub fn hold_loops(&mut self, hold: bool) {
        if self.hold_loops != hold {
            self.generation = self.generation.wrapping_add(1);
        }
        self.hold_loops = hold;
    }

    /// Whether exits take time now: neither instant nor reduced (K4d, D041:
    /// a control node's row leaves with its exit only then).
    pub(crate) fn exits_play(&self) -> bool {
        !self.reduced && !self.instant
    }

    /// What changes for every node at once (reduced motion, instant, held
    /// loops) changed this many times: layout samples each node again when
    /// it differs from what it saw.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// The nodes it keeps a state for, with where each was last sampled.
    pub(crate) fn kept(&self) -> impl Iterator<Item = (NodeId, &NodePath)> {
        self.nodes.iter().map(|(id, s)| (*id, &s.path))
    }

    /// Whether node `id` moves: it is sampled again next pass.
    pub(crate) fn busy(&self, id: NodeId) -> bool {
        self.nodes.get(&id).is_some_and(|s| s.busy)
    }

    /// Node `id` went offstage (hidden, retained: ADR-0026, "As built
    /// (K4e)"). As CSS has it for `display: none` (CSS Animations 1 §3:
    /// display none terminates every running animation of the element and
    /// its descendants, and showing it again starts them from the
    /// beginning; CSS Transitions 1 §3: a running transition is cancelled
    /// when the element stops being rendered), its transitions and
    /// animations stop here, so it wakes nothing while hidden and, shown
    /// again, its animations start afresh and nothing transitions in from
    /// what it showed before. Its exit goes too (D046 §4): an exit belongs
    /// to a laid-out node, and one removed while hidden has no pixels to
    /// show it with, so it leaves at once (no frame runs, no ghost comes
    /// back); shown again, it is sampled and its exit is taken up again.
    /// What is not motion (its stage reports, its natural height) stays.
    /// Starts no exit: hiding is not leaving.
    pub(crate) fn hidden(&mut self, id: NodeId) {
        if let Some(s) = self.nodes.get_mut(&id) {
            *s = NodeState {
                natural: s.natural,
                report: s.report.take(),
                told: s.told.take(),
                path: std::mem::take(&mut s.path),
                ..NodeState::default()
            };
        }
    }

    /// Node `id`, laid out, is `height` tall: its natural height when it
    /// measures one.
    pub(crate) fn natural(&mut self, id: NodeId, height: f32) {
        if let Some(s) = self.nodes.get_mut(&id)
            && s.measure
        {
            self.again |= s.wanted_natural && s.natural.is_none();
            s.natural = Some(height);
        }
    }

    /// Release sampled state after the presence ledger removes a node. A move
    /// preserves the id and its motion. A retained exit already reported its stages.
    pub(crate) fn left(&mut self, released: &[(NodeId, NodePath)], present: &dyn Fn(NodeId) -> bool) {
        for (id, _) in released {
            if !present(*id)
                && let Some(state) = self.nodes.remove(id)
                && let Some(report) = state.report
                && state.told != Some(Stage::Exited)
            {
                if state.told != Some(Stage::Exiting) {
                    self.stages.push((report.clone(), Stage::Exiting));
                }
                self.stages.push((report, Stage::Exited));
            }
        }
    }

    /// When the last transition, finite animation or exit that ran in the
    /// last layout ends, if one runs: nanoseconds on the frame clock.
    #[must_use]
    pub fn settles_at(&self) -> Option<u64> {
        self.settles_at
    }

    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    pub(crate) fn ui_sampled(&self, id: NodeId, at: u64) -> bool {
        self.nodes.get(&id).is_some_and(|s| {
            s.runs_paint(at)
                || (s.busy
                    && s.curves.is_none()
                    && s.playing
                        .as_ref()
                        .is_some_and(|p| p.animation.lays_out() || p.animation.slides()))
        })
    }

    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    pub(crate) fn paint_changes(&self, id: NodeId, before: u64, after: u64) -> bool {
        self.nodes
            .get(&id)
            .is_some_and(|s| referee::paint_changed(s, before, after))
    }

    /// When a motion the compositor runs alone ends and the UI must lay
    /// out again, if one runs (ADR-0015: nothing else asks for UI frames):
    /// nanoseconds on the frame clock.
    #[must_use]
    pub fn wake_at(&self) -> Option<u64> {
        self.wake_at
    }

    /// Start a layout pass.
    pub(crate) fn begin(&mut self) {
        self.settles_at = None;
        self.wake_at = None;
    }

    fn wake_by(&mut self, at: u64) {
        self.wake_at = Some(self.wake_at.map_or(at, |w| w.min(at)));
    }

    /// Set what moves in `style`, the resolved style of the node at `path`,
    /// to its value this frame; whether its translation is moving (a
    /// transition or an animation set it apart from its own value), which
    /// paint then applies as a transform rather than in the node's place
    /// (ADR-0016: animated values beside layout values).
    pub(crate) fn sample(&mut self, id: NodeId, path: &NodePath, style: &mut Style, retained_exit: bool) -> Sampled {
        #[cfg(all(debug_assertions, any(test, feature = "testing")))]
        if let Some(at) = self.referee_at {
            return self
                .nodes
                .get(&id)
                .map_or_else(Sampled::default, |s| referee::ui(s, style, at, self.hold_loops));
        }
        let moves = style.motion.as_deref().is_some_and(MotionStyle::moves);
        if !moves && (self.nodes.is_empty() || !self.nodes.contains_key(&id)) {
            return Sampled::default();
        }
        let m = style.motion.take().unwrap_or_default();
        let now = clock::frame_nanos();
        let (reduced, hold) = (self.reduced, self.hold_loops);
        let finite_still = reduced || self.instant;
        let state = self.nodes.entry(id).or_default();
        // A reversed transition restarts even when both animations compare equal.
        let was_exiting = matches!(state.told, Some(Stage::Exiting | Stage::Exited));
        if m.report.is_some() && was_exiting != retained_exit {
            state.playing = None;
        }
        if state.path != *path {
            state.path = path.clone();
        }
        let mut busy = Busy::default();
        transitions(state, style, &m, finite_still, now, &mut busy);

        let natural_height = style.height == Length::Auto;
        state.measure = natural_height;
        state.wanted_natural = false;
        let playing = match &m.animation {
            Some(a) => {
                // Public fields can replace a keyframe after construction.
                // Normalize that input before comparing or recording a run.
                let normalized = a
                    .keyframes
                    .iter()
                    .any(|k| *k != Keyframe::new(k.at, k.pose))
                    .then(|| Rc::new((**a).clone().normalized()));
                let a = normalized.as_ref().unwrap_or(a);
                if state
                    .playing
                    .as_ref()
                    .is_none_or(|p| &p.animation != a || p.retained_exit != retained_exit)
                {
                    state.mounting = a.after_mount;
                    if a.after_mount {
                        self.mounting.push((id, path.clone()));
                    }
                    // One that may not run has ended as it starts, so it
                    // does not run later either (a scenario's motion played
                    // after a still).
                    let ended = finite_still && a.iterations.is_some();
                    state.playing = Some(Playing {
                        animation: a.clone(),
                        retained_exit,
                        start: if ended { None } else { Some(now) },
                    });
                }
                state.playing.clone()
            }
            None => {
                state.playing = None;
                None
            }
        };
        let still = |a: &Animation| reduced || (finite_still && a.iterations.is_some());
        let playing = playing.filter(|p| !still(&p.animation));
        state.report.clone_from(&m.report);
        if let Some(r) = &m.report {
            let (start, end) = if retained_exit {
                (Stage::Exiting, Stage::Exited)
            } else {
                (Stage::Entering, Stage::Entered)
            };
            if state.told.is_none() || was_exiting != retained_exit {
                self.stages.push((r.clone(), start));
                state.told = Some(start);
            }
            if state.told == Some(start) && playing.as_ref().is_none_or(|p| p.ended(&m, now)) {
                self.stages.push((r.clone(), end));
                state.told = Some(end);
            }
        }
        // Where the transitions go: what keyframes fill open ends with once
        // they end, and what shows when nothing runs.
        let mut own = Own::of(style);
        let target = |t: &Option<Track<f32>>, v: &mut f32| {
            if let Some(t) = t {
                *v = t.target;
            }
        };
        target(&state.opacity, &mut own.opacity);
        target(&state.scale, &mut own.scale);
        for (track, value) in state.axis_scale.iter().zip(&mut own.axis_scale) {
            target(track, value);
        }
        target(&state.rotate, &mut own.rotate);
        for (t, v) in [&state.translate_x, &state.translate_y]
            .into_iter()
            .zip(&mut own.translate)
        {
            if let Some(t) = t {
                *v = t.target;
            }
        }
        if let Some(p) = &playing {
            let set_height = animate(state, style, &m, p, hold, now, &mut busy);
            state.measure = natural_height && !set_height;
            if p.animation.blurs() && own.blur.is_none() {
                // Keep the layer during a delay, at zero, and when the
                // fill ends. A change of sigma cannot change its route.
                own.blur = Some(0.0);
                if style.effects.filters.blur().is_none() {
                    style.effects.filters.set_blur(0.0);
                }
            }
        }

        // ADR-0015: a node whose opacity, transform and background position
        // alone move is moved by the compositor at its own frame times; the
        // UI lays it out once more when it ends. Anything else that moves
        // needs a UI frame each frame. A position with pixels or characters
        // in it is not a fraction the compositor can sample.
        let main = state.runs_paint(now)
            || playing.as_ref().is_some_and(|p| {
                p.animation.lays_out()
                    || (p.animation.slides() && own.background_x.is_none() && style.effects.background_image.is_some())
            });
        let transform_space = state.runs_transform(now)
            || playing
                .as_ref()
                .is_some_and(|p| !p.ended(&m, now) && p.animation.moves_transform());
        let composited = !main && (state.runs_composited(now) || playing.as_ref().is_some_and(|p| !p.ended(&m, now)));
        let curves = composited.then(|| {
            // A retarget keeps the recording that was in flight. The sampled
            // value starts a new curve, but it is not a new raster origin.
            let flight = if let Some(old) = state
                .curves
                .as_ref()
                .filter(|c| c.track_end().is_some_and(|end| now < end))
            {
                old.flight
            } else {
                let mut from = own;
                for (t, v) in [&state.translate_x, &state.translate_y]
                    .into_iter()
                    .zip(&mut from.translate)
                {
                    if let Some(r) = t.as_ref().and_then(|t| t.run.as_deref()) {
                        *v = r.from;
                    }
                }
                if let Some(r) = state.scale.as_ref().and_then(|t| t.run.as_deref()) {
                    from.scale = r.from;
                }
                for (track, value) in state.axis_scale.iter().zip(&mut from.axis_scale) {
                    if let Some(r) = track.as_ref().and_then(|t| t.run.as_deref()) {
                        *value = r.from;
                    }
                }
                if let Some(r) = state.rotate.as_ref().and_then(|t| t.run.as_deref()) {
                    from.rotate = r.from;
                }
                from
            };
            let curves = Curves {
                flight,
                transform_space,
                own,
                opacity: state.opacity.as_ref().and_then(|t| t.live(now)),
                translate_x: state.translate_x.as_ref().and_then(|t| t.live(now)),
                translate_y: state.translate_y.as_ref().and_then(|t| t.live(now)),
                scale: state.scale.as_ref().and_then(|t| t.live(now)),
                axis_scale: state
                    .axis_scale
                    .each_ref()
                    .map(|t| t.as_ref().and_then(|t| t.live(now))),
                rotate: state.rotate.as_ref().and_then(|t| t.live(now)),
                playing: playing.as_ref().map(|p| {
                    let (duration, easing) = p.animation.timing(&m);
                    CurvePlay {
                        animation: Arc::new((*p.animation).clone()),
                        start: p.start,
                        retained_exit: p.retained_exit,
                        duration,
                        easing,
                        hold,
                    }
                }),
            };
            match &state.curves {
                Some(kept) if **kept == curves => Arc::clone(kept),
                _ => Arc::new(curves),
            }
        });
        state.curves.clone_from(&curves);

        if let Some(until) = busy.until.filter(|&u| u > now) {
            self.settles_at = Some(self.settles_at.map_or(until, |s| s.max(until)));
        }
        let moving = busy.looping || busy.until.is_some_and(|u| u > now);
        state.busy = moving || curves.is_some() || state.mounting || state.wanted_natural;
        let measures = state.measure;
        if composited {
            if let Some(until) = busy.until.filter(|&u| u > now) {
                self.wake_by(until);
            }
        } else if moving {
            clock::request_frame();
        }
        style.motion = Some(m);
        Sampled {
            translating: transform_space && curves.is_some(),
            curves,
            kept: true,
            measures,
        }
    }

    /// Schedule a second pass when an after-mount animation or a natural height requires it.
    /// `previous` is the root the last layout used to assign paths.
    pub(crate) fn finish(&mut self, previous: Option<&Element>) -> bool {
        let mut again = std::mem::take(&mut self.again);

        for (id, path) in std::mem::take(&mut self.mounting) {
            let Some(s) = self.nodes.get_mut(&id) else { continue };
            if !s.mounting {
                continue;
            }
            s.mounting = false;
            let parent = path.0.split_last().map(|(_, p)| p);
            if !parent.is_some_and(|p| previous.is_some_and(|r| holds(r, p))) {
                if let Some(p) = &mut s.playing {
                    p.start = None;
                }
                again = true;
            }
        }

        again
    }

    /// The stages reached by this completed pass, in delivery order.
    pub(crate) fn reached(&mut self) -> impl Iterator<Item = (StageReport, Stage)> {
        self.stages.drain(..)
    }
}

/// Ease each property `style`'s transition lists; when `still`, none.
fn transitions(state: &mut NodeState, style: &mut Style, m: &MotionStyle, still: bool, now: u64, busy: &mut Busy) {
    let timing = Timing {
        duration: m.duration.unwrap_or(0.15),
        easing: m.easing.unwrap_or(Easing::STANDARD),
        delay: m.delay.unwrap_or(0.0),
    };
    let listed = m.transition;
    let on = |p: Properties| (!still && listed.has(p)).then_some(timing);
    style.background = transition(
        &mut state.background,
        style.background,
        on(Properties::BACKGROUND),
        now,
        busy,
    );
    style.border_color = transition(
        &mut state.border,
        style.border_color,
        on(Properties::BORDER_COLOR),
        now,
        busy,
    );
    // A colour provided above is its provider's to ease.
    match style.content.color {
        Some(c) => style.content.color = Some(transition(&mut state.color, c, on(Properties::COLOR), now, busy)),
        None => state.color = None,
    }
    style.opacity = transition(&mut state.opacity, style.opacity, on(Properties::OPACITY), now, busy);
    style.ring = transition(&mut state.ring, style.ring, on(Properties::SHADOW), now, busy);
    style.shadows = transition(
        &mut state.shadows,
        std::mem::take(&mut style.shadows),
        on(Properties::SHADOW),
        now,
        busy,
    );
    let t = &mut style.transform;
    let [x, y] = t.translate;
    t.translate = [
        transition(&mut state.translate_x, x, on(Properties::TRANSFORM), now, busy),
        transition(&mut state.translate_y, y, on(Properties::TRANSFORM), now, busy),
    ];
    t.scale = transition(&mut state.scale, t.scale, on(Properties::TRANSFORM), now, busy);
    let [x, y] = &mut state.axis_scale;
    t.scale_x = transition(x, t.scale_x, on(Properties::TRANSFORM), now, busy);
    t.scale_y = transition(y, t.scale_y, on(Properties::TRANSFORM), now, busy);
    t.rotate = transition(&mut state.rotate, t.rotate, on(Properties::TRANSFORM), now, busy);
    style.width = transition(&mut state.width, style.width, on(Properties::WIDTH), now, busy);
    style.height = transition(&mut state.height, style.height, on(Properties::HEIGHT), now, busy);
    style.margin = transition(&mut state.margin, style.margin, on(Properties::MARGIN), now, busy);
    style.padding = transition(&mut state.padding, style.padding, on(Properties::PADDING), now, busy);
    style.inset = transition(&mut state.inset, style.inset, on(Properties::INSET), now, busy);
}

/// Set what `p` animates in `style`, moving as `m` says, to its value now;
/// returns whether it set the height.
fn animate(
    state: &mut NodeState,
    style: &mut Style,
    m: &MotionStyle,
    p: &Playing,
    hold: bool,
    now: u64,
    busy: &mut Busy,
) -> bool {
    let a = &p.animation;
    let (duration, easing) = a.timing(m);
    let Some(progress) = progress(a, p.start, duration, hold, p.retained_exit, now, Some(busy)) else {
        return false;
    };
    let frames = &a.keyframes;
    let mut own = Own::of(style);
    own.keyframed(frames, progress, easing);
    own.set(style);
    if let Some(image) = &mut style.effects.background_image {
        let [x, _] = &mut image.position;
        if let Some(v) = keyframed(frames, |k| k.background_x.map(Calc::fraction), *x, progress, easing) {
            *x = v;
        }
    }
    if !frames.iter().any(|k| k.pose.height.is_some()) {
        return false;
    }
    let natural = match style.height {
        Length::Px(h) => Some(h),
        _ => state.natural,
    };
    let Some(natural) = natural.or_else(|| (!a.reads_natural_height()).then_some(0.0)) else {
        state.wanted_natural = true;
        return false;
    };
    let px = |e: Extent| match e {
        Extent::Px(h) => h,
        Extent::Natural => natural,
    };
    match keyframed(frames, |k| k.height.map(px), natural, progress, easing) {
        Some(h) => {
            style.height = Length::Px(h);
            true
        }
        None => false,
    }
}

/// How far through its iteration animation `a`, playing since `start` for
/// `duration` seconds an iteration, is at `now`, direction applied; `None`
/// before it starts and after a finite one ends, except that a retained exit
/// holds the endpoint. What still runs is noted in `busy`.
fn progress(
    a: &Animation,
    start: Option<u64>,
    duration: f32,
    hold: bool,
    retained_exit: bool,
    now: u64,
    busy: Option<&mut Busy>,
) -> Option<f32> {
    #[cfg(test)]
    if let Some(value) = TEST_PROGRESS.with(std::cell::Cell::get) {
        return value;
    }
    let progress = match a.phase(start, duration, now) {
        Playback::Ended => {
            if !retained_exit {
                return None;
            }
            let n = a.iterations?;
            if n.fract() == 0.0 { 1.0 } else { n.fract() }
        }
        phase => {
            if let (Some(b), Some(s)) = (busy, start) {
                if let Some(end) = a.end(s, duration) {
                    b.ends_at(end);
                } else if matches!(phase, Playback::Waiting) {
                    b.ends_at(clock::shifted(s, a.delay));
                } else if !hold {
                    b.looping = true;
                }
            }
            let Playback::Active(elapsed) = phase else { return None };
            if hold && a.iterations.is_none() {
                0.0
            } else {
                (elapsed / duration).fract()
            }
        }
    };
    Some(if a.reverse { 1.0 - progress } else { progress })
}

#[cfg(test)]
crate::engine::engine_local! {
    [Fork] static TEST_PROGRESS: std::cell::Cell<Option<Option<f32>>> = const { std::cell::Cell::new(None) };
}

/// The values the compositor moves: opacity, blur and the transform's parts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Own {
    /// Its background's position, when that is a fraction of the room the
    /// tile moves in alone.
    background_x: Option<f32>,
    opacity: f32,
    blur: Option<f32>,
    translate: [Calc; 2],
    toward_anchor: f32,
    scale: f32,
    axis_scale: [f32; 2],
    rotate: f32,
}

impl Own {
    fn transform(self, base: crate::style::Transform) -> crate::style::Transform {
        crate::style::Transform {
            translate: self.translate,
            toward_anchor: self.toward_anchor,
            scale: self.scale,
            scale_x: self.axis_scale[0],
            scale_y: self.axis_scale[1],
            rotate: self.rotate,
            ..base
        }
    }

    fn of(style: &Style) -> Self {
        let t = style.transform;
        let position = style.effects.background_image.as_ref().map(|image| image.position);
        Self {
            background_x: position
                .filter(|[x, _]| *x == Calc::fraction(x.fraction))
                .map(|[x, _]| x.fraction),
            opacity: style.opacity,
            blur: style.effects.filters.blur().map(crate::style::blur_sigma),
            translate: t.translate,
            toward_anchor: t.toward_anchor,
            scale: t.scale,
            axis_scale: [t.scale_x, t.scale_y],
            rotate: t.rotate,
        }
    }

    fn set(&self, style: &mut Style) {
        style.opacity = self.opacity;
        if let Some(sigma) = self.blur {
            style.effects.filters.set_blur(sigma);
        }
        let t = &mut style.transform;
        t.translate = self.translate;
        t.toward_anchor = self.toward_anchor;
        t.scale = self.scale;
        [t.scale_x, t.scale_y] = self.axis_scale;
        t.rotate = self.rotate;
    }

    /// Set what keyframes `frames` animate at `progress`.
    fn keyframed(&mut self, frames: &[Keyframe], progress: f32, easing: Easing) {
        if let Some(own) = self.background_x
            && let Some(v) = keyframed(frames, |k| k.background_x, own, progress, easing)
        {
            self.background_x = Some(v);
        }
        if let Some(v) = keyframed(frames, |k| k.opacity, self.opacity, progress, easing) {
            self.opacity = v;
        }
        if let Some(v) = keyframed(frames, |k| k.blur, self.blur.unwrap_or(0.0), progress, easing) {
            self.blur = Some(crate::style::blur_sigma(v));
        }
        if let Some(v) = keyframed(frames, |k| k.translate_x, self.translate[0], progress, easing) {
            self.translate[0] = v;
        }
        if let Some(v) = keyframed(frames, |k| k.translate_y, self.translate[1], progress, easing) {
            self.translate[1] = v;
        }
        if let Some(v) = keyframed(frames, |k| k.toward_anchor, self.toward_anchor, progress, easing) {
            self.toward_anchor = v;
        }
        if let Some(v) = keyframed(frames, |k| k.scale, self.scale, progress, easing) {
            self.scale = v;
        }
        if let Some(v) = keyframed(frames, |k| k.rotate, self.rotate, progress, easing) {
            self.rotate = v;
        }
    }
}

/// What [`Motion::sample`] found of a node.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sampled {
    /// Its translation moves (a transition, an animation or the compositor
    /// sets it apart from its own value): paint applies it as a transform.
    pub translating: bool,
    /// Only its opacity, transform and background position move, and the
    /// compositor moves them by these at its own frame times (ADR-0015).
    pub curves: Option<Arc<Curves>>,
    /// Motion keeps a state for the node.
    pub kept: bool,
    /// Its laid-out height is its natural height ([`Motion::natural`]).
    pub measures: bool,
}

/// A node's moving opacity, transform and background position as plain data
/// the render thread samples at each frame's present time (ADR-0015), by the code the layout
/// samples them with: the values with nothing running, the transitions that
/// run and the animation that plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Curves {
    flight: Own,
    pub(crate) transform_space: bool,
    own: Own,
    opacity: Option<Run<f32>>,
    translate_x: Option<Run<Calc>>,
    translate_y: Option<Run<Calc>>,
    scale: Option<Run<f32>>,
    axis_scale: [Option<Run<f32>>; 2],
    rotate: Option<Run<f32>>,
    playing: Option<CurvePlay>,
}

/// An animation the compositor plays: as [`Playing`], its timing resolved.
#[derive(Clone, Debug, PartialEq)]
struct CurvePlay {
    animation: Arc<Animation>,
    retained_exit: bool,
    /// As [`Playing::start`].
    start: Option<u64>,
    duration: f32,
    easing: Easing,
    hold: bool,
}

#[cfg(all(debug_assertions, any(test, feature = "testing")))]
mod referee;
#[cfg(all(debug_assertions, any(test, feature = "testing")))]
pub(crate) use referee::declared;

/// A node's opacity, blur and transform at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Moment {
    /// Opacity sampled at the requested animation time.
    pub opacity: f32,
    /// Blur sampled at the same time as the opacity, when the node has blur.
    pub blur: Option<f32>,
    /// Transform sampled at the same time as the opacity.
    pub transform: crate::style::Transform,
    /// Background position sampled at the same time, a fraction of the room
    /// its tile moves in, when an animation moves it.
    pub slide: Option<f32>,
}

impl Curves {
    pub(crate) fn blurs(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.animation.blurs())
    }

    /// Whether it moves the node's background, which is then recorded at
    /// its start and drawn moved ([`crate::scene::Sliding`]).
    pub(crate) fn slides(&self) -> bool {
        self.own.background_x.is_some() && self.playing.as_ref().is_some_and(|p| p.animation.slides())
    }

    pub(crate) fn track_end(&self) -> Option<u64> {
        [
            self.translate_x.as_ref().map(Run::end),
            self.translate_y.as_ref().map(Run::end),
            self.scale.as_ref().map(Run::end),
            self.axis_scale[0].as_ref().map(Run::end),
            self.axis_scale[1].as_ref().map(Run::end),
            self.rotate.as_ref().map(Run::end),
        ]
        .into_iter()
        .flatten()
        .max()
    }

    pub(crate) fn destination_transform(&self, base: crate::style::Transform) -> crate::style::Transform {
        self.own.transform(base)
    }

    pub(crate) fn recording_transform(&self, base: crate::style::Transform) -> crate::style::Transform {
        self.flight.transform(base)
    }

    /// Whether it scales or turns the node (its matrix is drawn throughout).
    #[must_use]
    pub fn turns(&self) -> bool {
        self.scale.is_some()
            || self.axis_scale.iter().any(Option::is_some)
            || self.rotate.is_some()
            || !crate::style::paints_as_identity(
                (
                    self.own.scale * self.own.axis_scale[0],
                    self.own.scale * self.own.axis_scale[1],
                ),
                self.own.rotate,
            )
            || self.playing.as_ref().is_some_and(|p| {
                p.animation
                    .keyframes
                    .iter()
                    .any(|k| k.pose.scale.is_some() || k.pose.rotate.is_some())
            })
    }

    /// The values at `now` (nanoseconds on the frame clock), starting from the
    /// node's `transform` (its origin and what does not move).
    #[must_use]
    pub fn at(&self, now: u64, transform: crate::style::Transform) -> Moment {
        fn run<T: Mix>(r: Option<&Run<T>>, target: T, now: u64) -> T {
            match r {
                Some(r) if now < r.end() => r.value(now),
                _ => target,
            }
        }
        let o = self.own;
        let mut v = Own {
            background_x: o.background_x,
            opacity: run(self.opacity.as_ref(), o.opacity, now),
            blur: o.blur,
            translate: [
                run(self.translate_x.as_ref(), o.translate[0], now),
                run(self.translate_y.as_ref(), o.translate[1], now),
            ],
            toward_anchor: o.toward_anchor,
            scale: run(self.scale.as_ref(), o.scale, now),
            axis_scale: [
                run(self.axis_scale[0].as_ref(), o.axis_scale[0], now),
                run(self.axis_scale[1].as_ref(), o.axis_scale[1], now),
            ],
            rotate: run(self.rotate.as_ref(), o.rotate, now),
        };
        if let Some(p) = &self.playing
            && let Some(at) = progress(&p.animation, p.start, p.duration, p.hold, p.retained_exit, now, None)
        {
            v.keyframed(&p.animation.keyframes, at, p.easing);
        }
        Moment {
            opacity: v.opacity,
            blur: v.blur,
            transform: v.transform(transform),
            slide: v.background_x.filter(|_| self.slides()),
        }
    }
}

/// The value a property takes at `progress` of keyframes `frames`, each
/// segment eased by `easing`; ends no keyframe sets take `own`. `None` when
/// no keyframe sets it. Walked in place, never collected: the compositor
/// evaluates it for every moving node at every frame (ENGINE-COMMIT, a
/// steady animated frame allocates nothing).
fn keyframed<T: Mix>(
    frames: &[Keyframe],
    get: impl Fn(&Pose) -> Option<T>,
    own: T,
    progress: f32,
    easing: Easing,
) -> Option<T> {
    let set = || frames.iter().filter_map(|k| get(&k.pose).map(|v| (k.at, v)));
    let (first, last) = (set().next()?, set().last()?);
    let points = (first.0 > 0.0)
        .then(|| (0.0, own.clone()))
        .into_iter()
        .chain(set())
        .chain((last.0 < 1.0).then_some((1.0, own)));
    // The first segment whose end `progress` reaches, else the last one.
    let mut before: Option<(f32, T)> = None;
    let mut segment = None;
    for b in points {
        if let Some(a) = before.take() {
            let reached = progress <= b.0;
            segment = Some((a, b.clone()));
            if reached {
                break;
            }
        }
        before = Some(b);
    }
    let Some(((from_at, from), (to_at, to))) = segment else {
        return Some(first.1);
    };
    let span = to_at - from_at;
    let local = if span > 0.0 {
        ((progress - from_at) / span).clamp(0.0, 1.0)
    } else {
        1.0
    };
    Some(from.mix(&to, easing.at(local)))
}

/// Whether `root` has a node at `path`.
fn holds(root: &Element, path: &[PathSeg]) -> bool {
    let Some((_, rest)) = path.split_first() else {
        return false;
    };
    let mut at = root;
    for seg in rest {
        let Some(next) = kids(at).and_then(|k| k.get(index_of(k, *seg)?)) else {
            return false;
        };
        at = next;
    }
    !matches!(at, Element::Empty)
}

fn kids(el: &Element) -> Option<&[Element]> {
    match el {
        Element::Deferred(d) => kids(&d.child),
        _ => el.kids(),
    }
}

/// Which of `kids` the path segment `seg` names: the one whose own segment
/// it is ([`Element::seg`], the one rule paths are made by). An index is
/// not where a child is now: an unkeyed node beside a range is named by
/// its static place, which the range before it growing leaves as it was.
fn index_of(kids: &[Element], seg: PathSeg) -> Option<usize> {
    if let PathSeg::Index(i) = seg
        && kids.get(i).is_some_and(|c| c.seg(i) == seg)
    {
        return Some(i);
    }
    kids.iter().enumerate().position(|(j, c)| c.seg(j) == seg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_retained_exit_holds_its_last_pose_until_its_siblings_finish() {
        let mut motion = Motion::default();
        let style = || Style {
            motion: Some(Rc::new(MotionStyle {
                animation: Some(Rc::new(Animation::exit().fade(0.0))),
                ..MotionStyle::default()
            })),
            ..Style::default()
        };
        let id = NodeId::default();
        let path = NodePath::default();
        clock::begin_frame(1.0_f32);
        let curves = motion.sample(id, &path, &mut style(), true).curves.expect("composited");
        let after = clock::nanos_of(1.2);
        let composed = curves.at(after, Style::default().transform).opacity;
        clock::begin_frame(1.2_f32);
        let mut main = style();
        motion.sample(id, &path, &mut main, true);
        clock::end_frame();
        assert_eq!((composed, main.opacity), (0.0, 0.0));
    }

    #[test]
    #[cfg(debug_assertions)]
    fn motion_check_detects_terminal_pose_lost_from_a_commit() {
        use crate::prelude::*;
        for (page, ms) in [("menu", 150_u32), ("dialog", 64)] {
            for (at, injected) in [(ms, None), (ms / 3, Some(0.9)), (ms / 2, Some(0.1))] {
                for broken in [false, true] {
                    let open = crate::Signal::new(true);
                    let mut s = crate::Scenario::measuring(
                        move || {
                            crate::div().background(Color::WHITE).child(crate::component::show(
                                move || open.get(),
                                move || {
                                    crate::div()
                                        .size(16.0)
                                        .background(Color::BLACK)
                                        .duration_ms(crate::convert::u32_to_f32(ms))
                                        .ease(Easing::Linear)
                                        .exit_animation(Animation::exit().fade(0.0))
                                },
                            ))
                        },
                        32,
                        32,
                        1.0,
                    )
                    .expect("scenario");
                    s.play_motion();
                    s.settle().expect("open");
                    open.set(false);
                    s.settle().expect("close");
                    let mut check = crate::testing::MotionCheck::new(page, "close-deadline", 17);
                    let sample = u64::from(at).saturating_mul(1_000_000);
                    s.check_motion_tick(&mut check, sample.saturating_sub(16_666_667))
                        .expect("valid preceding sample");
                    // Both the UI and compositor now read the same erroneous
                    // playback sample. None is GUI-BACKDROP's old terminal rule.
                    TEST_PROGRESS.with(|slot| slot.set(broken.then_some(injected)));
                    let result = s.check_motion_tick(&mut check, sample);
                    TEST_PROGRESS.with(|slot| slot.set(None));
                    assert_eq!(result.is_err(), broken, "{page} at {at}: {result:?}");
                    if let Err(e) = result {
                        assert!(e.contains("declared-projection"), "{e}");
                    }
                }
            }
        }
    }

    #[test]
    fn same_clock_hover_reversal_settles_in_the_leave_frame() {
        use crate::prelude::*;
        let i = crate::Interaction::new();
        let mut scene = crate::app::Scenario::measuring(
            move || {
                crate::div()
                    .interaction(i)
                    .size(24.0)
                    .transition(Properties::ALL)
                    .background(move || if i.hovered() { Color::BLACK } else { Color::WHITE })
                    .into_element()
            },
            40,
            40,
            1.0,
        )
        .unwrap();
        scene.play_motion();
        scene.settle().unwrap();
        scene.hover(4.0, 4.0);
        scene.frame("enter").unwrap();
        assert!(i.hovered());
        assert!(scene.pipeline_mut().motion().settles_at().is_some());
        scene.leave();
        scene.frame("leave at the same time").unwrap();
        assert!(!i.hovered());
        assert_eq!(scene.pipeline_mut().motion().settles_at(), None);
    }

    #[test]
    fn same_clock_run_has_exact_mix_ends() {
        for easing in [Easing::Linear, Easing::STANDARD] {
            let run = Run {
                from: Some(Color::WHITE),
                to: None,
                reversing_from: Some(Color::WHITE),
                start: 0,
                duration: 1.0,
                easing,
                reversing_factor: 1.0,
            };
            assert_eq!(run.value(0), run.from);
            assert_eq!(run.value(run.end()), run.to);
        }
    }

    #[test]
    fn same_clock_repeated_transition_preserves_value_and_track() {
        let mut track = None;
        let timing = Some(Timing {
            duration: 1.0,
            easing: Easing::Linear,
            delay: 0.0,
        });
        let mut busy = Busy::default();
        transition(&mut track, Color::WHITE, timing, 0, &mut busy);
        transition(&mut track, Color::BLACK, timing, 0, &mut busy);
        let first = transition(&mut track, Color::WHITE, timing, 0, &mut busy);
        let saved = track.clone().unwrap();
        assert_eq!(first, transition(&mut track, Color::WHITE, timing, 0, &mut busy));
        let repeated = track.unwrap();
        assert_eq!(saved.run, repeated.run);
        assert_eq!(saved.target, repeated.target);
        assert_eq!(first, Color::WHITE);
    }

    #[test]
    fn css_delay_reverse_scales_the_negative_delay() {
        let now = 2_000_000_000;
        let timing = Some(Timing {
            duration: 1.0,
            delay: -0.5,
            easing: Easing::Linear,
        });
        let mut track = None;
        transition(&mut track, 20.0, timing, now, &mut Busy::default());
        assert_eq!(transition(&mut track, 100.0, timing, now, &mut Busy::default()), 60.0);
        let mut busy = Busy::default();
        assert_eq!(transition(&mut track, 20.0, timing, now, &mut busy), 40.0);
        assert_eq!(busy.until, Some(now + 250_000_000));
    }

    #[test]
    fn css_delay_zero_duration_holds_until_the_deadline() {
        let timing = Some(Timing {
            duration: 0.0,
            delay: 0.5,
            easing: Easing::Linear,
        });
        let mut track = None;
        transition(&mut track, 20.0, timing, 0, &mut Busy::default());
        for (now, expected) in [
            (0, 20.0),
            (499_999_999, 20.0),
            (500_000_000, 100.0),
            (500_000_001, 100.0),
        ] {
            let mut busy = Busy::default();
            assert_eq!(transition(&mut track, 100.0, timing, now, &mut busy), expected);
            assert_eq!(busy.until, (now < 500_000_000).then_some(500_000_000));
        }
    }

    #[test]
    fn css_delay_can_place_the_start_before_clock_zero() {
        let timing = Some(Timing {
            duration: 1.0,
            delay: -0.5,
            easing: Easing::Linear,
        });
        let mut track = None;
        transition(&mut track, 20.0, timing, 0, &mut Busy::default());
        let mut busy = Busy::default();
        assert_eq!(transition(&mut track, 100.0, timing, 0, &mut busy), 60.0);
        assert_eq!(busy.until, Some(500_000_000));
    }

    // The model uses alpha alone: transparent black and opaque black have the
    // same OKLab channels. None remains a distinct endpoint at progress 0/1.
    struct CssSegment {
        from: Option<f32>,
        to: Option<f32>,
        reverse: Option<f32>,
        factor: f32,
        start: i64,
        duration: f32,
        easing: Easing,
    }

    impl CssSegment {
        fn nanos(seconds: f32) -> i64 {
            let magnitude = std::time::Duration::from_secs_f32(seconds.abs()).as_nanos();
            let magnitude = i64::try_from(magnitude).unwrap();
            if seconds < 0.0 {
                magnitude.checked_neg().unwrap()
            } else {
                magnitude
            }
        }

        fn deadline(&self) -> i64 {
            self.start.checked_add(Self::nanos(self.duration)).unwrap()
        }

        fn sample(&self, now: i64) -> (Option<f32>, f32) {
            if now < self.start {
                return (self.from, 0.0);
            }
            if now >= self.deadline() {
                return (self.to, 1.0);
            }
            let elapsed = std::time::Duration::from_nanos(now.abs_diff(self.start));
            let fraction = elapsed.as_secs_f32() / self.duration;
            let progress = if fraction == 0.0 || fraction >= 1.0 {
                fraction.min(1.0)
            } else {
                self.easing.at(fraction)
            };
            let from = self.from.unwrap_or(0.0);
            let alpha = match progress {
                0.0 => self.from,
                1.0 => self.to,
                // An overshooting easing takes alpha past either end;
                // a colour holds it in 0..=1 (D170).
                p => Some((from + (self.to.unwrap_or(0.0) - from) * p).clamp(0.0, 1.0)),
            };
            (alpha, progress)
        }
    }

    #[test]
    fn same_clock_seeded_retargets_leave_only_future_runs() {
        crate::testing::run_seeded(32, &[], |seed| {
            let mut rng = crate::testing::Rng::new(seed);
            let mut track = None;
            let mut now = 1_000_000_000;
            let mut segment: Option<CssSegment> = None;
            let mut previous = None;
            for step in 0..64 {
                let mut timing = Timing {
                    duration: 1.0,
                    easing: Easing::Linear,
                    delay: 0.0,
                };
                let target = match step {
                    0 | 2 | 4 => None,
                    1 | 3 => Some(1.0),
                    _ => [None, Some(0.25), Some(1.0)][rng.index(3)],
                };
                if step == 4 {
                    // A quarter-complete run reverses with half its return trip elapsed.
                    now += 250_000_000;
                    timing.delay = -0.5;
                } else if step > 4 {
                    now += rng.below(3) * 125_000_000;
                    timing.duration = [0.0, 0.000_000_000_1, 0.25, 1.0][rng.index(4)];
                    timing.delay = [-0.5, -0.125, 0.0, 0.25][rng.index(4)];
                    if rng.chance(0.5) {
                        timing.easing = Easing::CubicBezier(0.3, -0.5, 0.7, 1.5);
                    }
                }
                let instant = i64::try_from(now).unwrap();
                segment = segment.filter(|s| s.deadline() > instant);
                let (current, progress) = segment.as_ref().map_or((previous, 1.0), |s| s.sample(instant));
                if target != previous {
                    let mut factor = 1.0;
                    let mut reverse = current;
                    if let Some(s) = &segment
                        && target == s.reverse
                    {
                        factor = (s.factor * progress + (1.0 - s.factor)).abs().min(1.0);
                        reverse = previous;
                    }
                    let delay = if timing.delay < 0.0 {
                        timing.delay * factor
                    } else {
                        timing.delay
                    };
                    segment = (current != target && timing.duration + timing.delay > 0.0)
                        .then(|| CssSegment {
                            from: current,
                            to: target,
                            reverse,
                            factor,
                            start: instant + CssSegment::nanos(delay),
                            duration: timing.duration * factor,
                            easing: timing.easing,
                        })
                        .filter(|s| s.deadline() > instant);
                    previous = target;
                }
                let alpha = segment.as_ref().map_or(target, |s| s.sample(instant).0);
                let deadline = segment.as_ref().map(|s| u64::try_from(s.deadline()).unwrap());
                let black = |a| Color { a, ..Color::BLACK };
                let target = target.map(black);
                let mut busy = Busy::default();
                let value = transition(&mut track, target, Some(timing), now, &mut busy);
                let saved = track.clone().unwrap();
                assert_eq!(value, alpha.map(black), "seed {seed} step {step}");
                assert_eq!(busy.until, deadline, "seed {seed} step {step}");
                let mut repeated = Busy::default();
                assert_eq!(value, transition(&mut track, target, Some(timing), now, &mut repeated));
                assert_eq!(saved.run, track.as_ref().unwrap().run);
                assert_eq!(saved.target, track.as_ref().unwrap().target);
                assert_eq!(busy.until, repeated.until);
            }
        });
    }

    #[test]
    fn a_caret_blink_ends_once_a_caret_has_blinked_long_enough() {
        // `input-otp`'s caret: the compositor runs it, so while it runs the
        // render thread draws every vblank. It stops, and with it the
        // drawing, as a text input's caret does.
        use crate::prelude::*;
        let mut s = crate::app::Scenario::measuring(
            || {
                crate::div()
                    .width(1.0)
                    .height(16.0)
                    .background(crate::Color::BLACK)
                    .animation(Animation::caret_blink())
                    .into_element()
            },
            40,
            40,
            1.0,
        )
        .expect("a scenario");
        s.play_motion();
        s.settle().unwrap();
        assert!(s.compositor().animating(1.0), "it blinks");
        let end = s.pipeline_mut().motion().settles_at();
        assert!(
            end.is_some_and(|t| (crate::clock::seconds_of(t) - crate::paint::CARET_BLINK_TIMEOUT).abs() < 0.01),
            "it ends as a text input's caret stops: {end:?}"
        );
        s.rest(std::time::Duration::from_secs(20)).unwrap();
        assert!(!s.compositor().animating(20.0), "ended: nothing to draw");
    }

    #[test]
    fn keyframes_ease_each_segment_and_fill_open_ends_with_the_own_value() {
        let pulse = Animation::pulse();
        let at = |p| keyframed(&pulse.keyframes, |k| k.opacity, 1.0, p, Easing::Linear);
        assert_eq!(at(0.0), Some(1.0));
        assert_eq!(at(0.25), Some(0.75));
        assert_eq!(at(0.5), Some(0.5));
        assert_eq!(at(1.0), Some(1.0));
        assert_eq!(keyframed(&pulse.keyframes, |k| k.scale, 1.0, 0.3, Easing::Linear), None);
    }

    #[test]
    fn a_reversed_transition_takes_as_long_as_the_way_back() {
        let (mut track, mut busy) = (None, Busy::default());
        let timing = Some(Timing {
            duration: 1.0,
            easing: Easing::Linear,
            delay: 0.0,
        });
        let ms = |n: u64| n * 1_000_000;
        transition(&mut track, 0.0_f32, timing, 0, &mut busy);
        transition(&mut track, 1.0, timing, 0, &mut busy);
        assert_eq!(transition(&mut track, 1.0, timing, ms(250), &mut busy), 0.25);
        // Back to 0 from a quarter of the way: a quarter of the time.
        let mut busy = Busy::default();
        assert_eq!(transition(&mut track, 0.0, timing, ms(250), &mut busy), 0.25);
        assert_eq!(busy.until, Some(ms(500)));
        assert_eq!(transition(&mut track, 0.0, timing, ms(500), &mut busy), 0.0);
    }

    /// A fade (a transition of opacity) and a pulse (an animation the
    /// compositor plays) sampled from 1 s of uptime and from 262,144 s
    /// (three days, where an f32 of seconds steps by 1/64 s) give the same
    /// values at every frame, to 1e-4: instants are exact nanoseconds and
    /// only spans between them are seconds ([`crate::clock::span`]).
    #[test]
    fn a_motion_is_the_same_at_any_uptime() {
        let ms = |n: u64| n * 1_000_000;
        let timing = Some(Timing {
            duration: 0.3,
            easing: Easing::Linear,
            delay: 0.0,
        });
        let samples = |base: u64| {
            let (mut track, mut busy) = (None, Busy::default());
            transition(&mut track, 1.0_f32, timing, base, &mut busy);
            transition(&mut track, 0.0, timing, base + 777, &mut busy);
            let pulse = Arc::new(Animation::pulse());
            let curves = Curves {
                transform_space: false,
                flight: Own::of(&Style::default()),
                own: Own::of(&Style::default()),
                opacity: None,
                translate_x: None,
                translate_y: None,
                scale: None,
                axis_scale: [None, None],
                rotate: None,
                playing: Some(CurvePlay {
                    animation: Arc::clone(&pulse),
                    retained_exit: false,
                    start: Some(base + 777),

                    duration: 1.0,
                    easing: Easing::Linear,
                    hold: false,
                }),
            };
            (1..40_u64)
                .map(|k| {
                    let at = base + 777 + ms(7 * k) + 1_234;
                    let fade = transition(&mut track, 0.0, timing, at, &mut busy);
                    let pulsed = curves.at(at, crate::style::Transform::default()).opacity;
                    (fade, pulsed)
                })
                .collect::<Vec<_>>()
        };
        let near = samples(1_000_000_000);
        let far = samples(262_144 * 1_000_000_000);
        assert!(near.iter().any(|&(f, _)| f > 0.1 && f < 0.9), "it fades: {near:?}");
        for (k, (a, b)) in near.iter().zip(&far).enumerate() {
            assert!(
                (a.0 - b.0).abs() <= 1e-4 && (a.1 - b.1).abs() <= 1e-4,
                "frame {k}: {a:?} at 1 s, {b:?} at 262,144 s"
            );
        }
    }
}
