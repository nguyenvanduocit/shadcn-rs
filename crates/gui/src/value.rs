//! A property's value: fixed, or bound to signals (ADR-0013, ADR-0022).
//!
//! Every [`crate::Styled`] setter takes either a value (`.padding(16.0)`)
//! or a closure that gives one (`.padding(move || if dense.get() { 8.0 } else { 16.0 })`).
//! A closure is kept on the node and run where the node's style resolves,
//! under that node's own tracker: a signal it read changing resolves that
//! node again, and the style diff (ADR-0014) then dirties only the phase the
//! property belongs to (a colour repaints, a padding lays out). The
//! instance that built the node does not render again.
//!
//! The common reads are sources rather than closures ([`source`]): a flag
//! of an [`crate::Interaction`] (`.background(i.hover(rest, lit))`), a
//! signal (`.opacity(open.map(|o| if *o { 1.0 } else { 0.0 }))`), a
//! [`Group`] of signals (shadcn's theme). A source's mount needs no
//! tracker: it registers with what it reads, which wakes it alone.
//!
//! A property has one owner: the last setter that wrote it, fixed or
//! bound. A write is known by the [`Field`]s of the [`Style`] it writes,
//! not by the setter's name: a later write of every field an earlier
//! binding wrote drops that binding (`.padding_x(move || …)` then
//! `.padding(8.0)`, or `.width(move || …)` then `.size(40.0)`); writes that
//! only overlap apply in call order, as the setters were written.
//!
//! Conversions a setter accepts beyond its own type (`f32` pixels for a
//! [`crate::style::Length`], a [`crate::style::Shadow`] for the node's
//! [`crate::style::Shadows`]) are [`Convert`] impls; a closure may return
//! any of them too.

use std::any::Any;
use std::rc::Rc;
use std::sync::Arc;

use smallvec::SmallVec;

use crate::reactive::Signal;
use crate::style::Style;

pub mod source;

#[cfg(test)]
pub(crate) mod rebind_panic_tests;

use source::{Closure, Read, Via, Wait, Watch};
pub use source::{Group, Grouped, Mapped, Toggle};

/// What a setter was given: a value, or a closure that gives one.
#[derive(Clone)]
pub enum Value<T> {
    /// Keep this value unchanged across updates.
    Fixed(T),
    /// Evaluate this getter under the consuming node's dependency tracker.
    Bound(Rc<dyn Fn() -> T>),
}

/// Anything a setter of `T` takes. `M` tells the impls apart (a value of
/// `T`, a value that converts to `T`, or a closure giving either); the
/// compiler infers it, and no caller names it.
pub trait IntoValue<T, M> {
    /// Preserve whether the input is a fixed value or a tracked getter.
    fn into_value(self) -> Value<T>;

    /// What a style setter keeps of it: the value, or the closure with the
    /// setter's `write` in one allocation, the closure's type kept until
    /// then (where it is erased, and where each node keeps what it gave:
    /// `Bound` in this module). Without `keep` (no node keeps it: a bare
    /// [`Style`], a span) a closure runs now, tracked by whatever is
    /// running, and gives its value.
    ///
    /// The impls here keep the closure's type; this default, for any
    /// other, keeps it as [`Self::into_value`] gives it, one allocation
    /// more. One trait for every setter and every reactive prop, so a prop
    /// given as `impl IntoValue` passes on to a style setter as it is.
    #[doc(hidden)]
    #[track_caller]
    fn into_setting<W>(self, write: W, keep: bool) -> Setting<T>
    where
        Self: Sized,
        T: Clone + PartialEq + 'static,
        W: Fn(&mut Style, T) + Copy + 'static,
    {
        match self.into_value() {
            Value::Fixed(v) => Setting(Given::Fixed(v)),
            Value::Bound(f) => setting(Closure(move || f()), write, keep),
        }
    }
}

/// What a setter keeps of `read`: with `keep`, a definition of it and
/// `write`; without (no node keeps it), what it gives now, tracked by
/// whatever runs.
fn setting<R, W>(read: R, write: W, keep: bool) -> Setting<R::Out>
where
    R: Read,
    R::Out: Clone + PartialEq + 'static,
    W: Fn(&mut Style, R::Out) + Copy + 'static,
{
    if keep {
        Setting(Given::Bound(Rc::new(Pair::new(read, write))))
    } else {
        Setting(Given::Fixed(read.get()))
    }
}

/// What a style setter was given, as [`IntoValue::into_setting`] keeps it.
#[doc(hidden)]
pub struct Setting<T>(Given<T>);

enum Given<T> {
    Fixed(T),
    Bound(Rc<dyn Bound>),
}

/// A source of `T` that a setter of `T` takes as well: pixels for a length,
/// one shadow for a list of them.
pub trait Convert<T> {
    /// Produce the property type expected by the receiving setter.
    fn convert(self) -> T;
}

/// The markers of [`IntoValue`]'s impls.
mod marker {
    use std::marker::PhantomData;

    /// A value of the property's own type.
    pub enum Fixed {}
    /// A closure giving the property's own type.
    pub enum Bound {}
    /// A value that [`super::Convert`]s to the property's type.
    pub struct Via<S>(PhantomData<S>);
    /// A closure giving a value that [`super::Convert`]s.
    pub struct BoundVia<S>(PhantomData<S>);
    /// A source ([`super::source`]) giving the property's own type.
    pub enum Source {}
    /// A source giving a value that [`super::Convert`]s.
    pub struct SourceVia<S>(PhantomData<S>);
}

impl<T> IntoValue<T, marker::Fixed> for T {
    fn into_value(self) -> Value<T> {
        Value::Fixed(self)
    }

    #[track_caller]
    fn into_setting<W>(self, _: W, _: bool) -> Setting<T> {
        Setting(Given::Fixed(self))
    }
}

impl<T, F: Fn() -> T + 'static> IntoValue<T, marker::Bound> for F {
    fn into_value(self) -> Value<T> {
        Value::Bound(Rc::new(self))
    }

    #[track_caller]
    fn into_setting<W>(self, write: W, keep: bool) -> Setting<T>
    where
        T: Clone + PartialEq + 'static,
        W: Fn(&mut Style, T) + Copy + 'static,
    {
        setting(Closure(self), write, keep)
    }
}

impl<T, S: Convert<T>> IntoValue<T, marker::Via<S>> for S {
    fn into_value(self) -> Value<T> {
        Value::Fixed(self.convert())
    }

    #[track_caller]
    fn into_setting<W>(self, _: W, _: bool) -> Setting<T> {
        Setting(Given::Fixed(self.convert()))
    }
}

impl<T, S: Convert<T>, F: Fn() -> S + 'static> IntoValue<T, marker::BoundVia<S>> for F {
    fn into_value(self) -> Value<T> {
        Value::Bound(Rc::new(move || self().convert()))
    }

    #[track_caller]
    fn into_setting<W>(self, write: W, keep: bool) -> Setting<T>
    where
        T: Clone + PartialEq + 'static,
        W: Fn(&mut Style, T) + Copy + 'static,
    {
        setting(Closure(move || self().convert()), write, keep)
    }
}

/// The [`IntoValue`] impls of a source, of the property's own type and of
/// one that converts to it: a setter keeps it as a source; a prop that
/// takes a value or a closure ([`IntoValue::into_value`]) reads it as a
/// closure does, tracked.
macro_rules! source_values {
    ($([$($g:tt)*] $ty:ty => $gives:ty;)*) => {
        $(
            impl<$($g)*> IntoValue<$gives, marker::Source> for $ty
            where
                $ty: Read<Out = $gives>,
            {
                fn into_value(self) -> Value<$gives> {
                    Value::Bound(Rc::new(move || self.get()))
                }

                #[track_caller]
                fn into_setting<W>(self, write: W, keep: bool) -> Setting<$gives>
                where
                    $gives: Clone + PartialEq + 'static,
                    W: Fn(&mut Style, $gives) + Copy + 'static,
                {
                    setting(self, write, keep)
                }
            }

            impl<$($g)*, Target: 'static> IntoValue<Target, marker::SourceVia<$gives>> for $ty
            where
                $ty: Read<Out = $gives>,
                $gives: Convert<Target>,
            {
                fn into_value(self) -> Value<Target> {
                    let read = Via::new(self);
                    Value::Bound(Rc::new(move || read.get()))
                }

                #[track_caller]
                fn into_setting<W>(self, write: W, keep: bool) -> Setting<Target>
                where
                    Target: Clone + PartialEq + 'static,
                    W: Fn(&mut Style, Target) + Copy + 'static,
                {
                    setting(Via::new(self), write, keep)
                }
            }
        )*
    };
}

source_values! {
    [T: Clone + 'static] Toggle<T> => T;
    [S: 'static, T: 'static, F: Fn(&S) -> T + 'static] Mapped<S, F> => T;
    [G: 'static, T: 'static, F: Fn(&G) -> T + 'static] Grouped<G, F> => T;
}

/// A signal given to a setter is read as `signal.map(T::clone)`.
impl<T: Clone + 'static> IntoValue<T, marker::Source> for Signal<T> {
    fn into_value(self) -> Value<T> {
        Value::Bound(Rc::new(move || self.get()))
    }

    #[track_caller]
    fn into_setting<W>(self, write: W, keep: bool) -> Setting<T>
    where
        T: Clone + PartialEq + 'static,
        W: Fn(&mut Style, T) + Copy + 'static,
    {
        setting(self.map(T::clone), write, keep)
    }
}

/// A value known where it is given, or a source of one: what a provider
/// returns when only some of what it gives follows a signal (a corner that
/// follows the theme's radius; a fixed one registers nowhere).
#[derive(Clone, Debug)]
pub enum FixedOr<T, S> {
    /// Use this value without registering a dependency.
    Fixed(T),
    /// Read the value from the supplied reactive source.
    Source(S),
}

impl<T, S: IntoValue<T, marker::Source>> IntoValue<T, marker::Source> for FixedOr<T, S> {
    fn into_value(self) -> Value<T> {
        match self {
            Self::Fixed(v) => Value::Fixed(v),
            Self::Source(s) => s.into_value(),
        }
    }

    #[track_caller]
    fn into_setting<W>(self, write: W, keep: bool) -> Setting<T>
    where
        T: Clone + PartialEq + 'static,
        W: Fn(&mut Style, T) + Copy + 'static,
    {
        match self {
            Self::Fixed(v) => Setting(Given::Fixed(v)),
            Self::Source(s) => s.into_setting(write, keep),
        }
    }
}

impl<T: Convert<Target>, S: IntoValue<Target, marker::SourceVia<T>>, Target> IntoValue<Target, marker::SourceVia<T>>
    for FixedOr<T, S>
{
    fn into_value(self) -> Value<Target> {
        match self {
            Self::Fixed(v) => Value::Fixed(v.convert()),
            Self::Source(s) => s.into_value(),
        }
    }

    #[track_caller]
    fn into_setting<W>(self, write: W, keep: bool) -> Setting<Target>
    where
        Target: Clone + PartialEq + 'static,
        W: Fn(&mut Style, Target) + Copy + 'static,
    {
        match self {
            Self::Fixed(v) => Setting(Given::Fixed(v.convert())),
            Self::Source(s) => s.into_setting(write, keep),
        }
    }
}

impl<S: Clone + Convert<T> + 'static, T: 'static> IntoValue<T, marker::SourceVia<S>> for Signal<S> {
    fn into_value(self) -> Value<T> {
        Value::Bound(Rc::new(move || self.get().convert()))
    }

    #[track_caller]
    fn into_setting<W>(self, write: W, keep: bool) -> Setting<T>
    where
        T: Clone + PartialEq + 'static,
        W: Fn(&mut Style, T) + Copy + 'static,
    {
        setting(Via::new(self.map(S::clone)), write, keep)
    }
}

impl<T> Convert<Option<T>> for T {
    fn convert(self) -> Option<T> {
        Some(self)
    }
}

/// A short list kept inline, so that writing it (a binding that sets a
/// node's shadows on hover) allocates nothing; a longer one is kept on the
/// heap once and shared, so that copying it (a style resolved again, the
/// node paint records from) copies a pointer. Writing a shared list copies
/// it first. Shadows, filters and grid tracks are kept so.
#[derive(Clone)]
pub struct Inline<T, const N: usize>(Items<T, N>);

/// What an [`Inline`] holds: at most `N` items in place, or more, shared.
#[derive(Clone)]
enum Items<T, const N: usize> {
    /// Never spilled: a list longer than `N` is [`Items::Shared`].
    Inline(SmallVec<[T; N]>),
    Shared(Arc<Vec<T>>),
}

impl<T, const N: usize> Inline<T, N> {
    /// The empty list.
    #[must_use]
    pub const fn new() -> Self {
        Self(Items::Inline(SmallVec::new_const()))
    }

    /// `n` copies of `item` (`repeat(3, Track::Fr(1.0))` is CSS's `repeat(3, 1fr)`).
    #[must_use]
    pub fn repeat(n: usize, item: T) -> Self
    where
        T: Clone,
    {
        Self::of(SmallVec::from_elem(item, n))
    }

    /// `items`, shared when they do not fit in place.
    fn of(items: SmallVec<[T; N]>) -> Self {
        if items.spilled() {
            Self(Items::Shared(Arc::new(items.into_vec())))
        } else {
            Self(Items::Inline(items))
        }
    }

    /// Whether it holds anything on the heap: it never does at `N` items or fewer.
    #[must_use]
    pub fn spilled(&self) -> bool {
        matches!(self.0, Items::Shared(_))
    }

    /// Append one item, spilling to shared storage when inline capacity is exceeded.
    pub fn push(&mut self, item: T)
    where
        T: Clone,
    {
        match &mut self.0 {
            Items::Inline(v) if v.len() < N => v.push(item),
            Items::Inline(v) => {
                let mut heap = Vec::with_capacity(v.len().saturating_add(1).max(N.saturating_mul(2)));
                heap.extend(v.drain(..));
                heap.push(item);
                self.0 = Items::Shared(Arc::new(heap));
            }
            Items::Shared(v) => Arc::make_mut(v).push(item),
        }
    }

    /// Remove all items from the collection.
    pub fn clear(&mut self) {
        self.0 = Items::Inline(SmallVec::new_const());
    }
}

impl<T: PartialEq, const N: usize> PartialEq for Inline<T, N> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Items::Shared(a), Items::Shared(b)) if Arc::ptr_eq(a, b) => true,
            _ => **self == **other,
        }
    }
}

impl<T, const N: usize> Default for Inline<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: std::fmt::Debug, const N: usize> std::fmt::Debug for Inline<T, N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T, const N: usize> std::ops::Deref for Inline<T, N> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        match &self.0 {
            Items::Inline(v) => v,
            Items::Shared(v) => v,
        }
    }
}

/// Writing a shared list in place copies it first, if it is shared.
impl<T: Clone, const N: usize> std::ops::DerefMut for Inline<T, N> {
    fn deref_mut(&mut self) -> &mut [T] {
        match &mut self.0 {
            Items::Inline(v) => v,
            Items::Shared(v) => Arc::make_mut(v).as_mut_slice(),
        }
    }
}

impl<T, const N: usize> FromIterator<T> for Inline<T, N> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self::of(iter.into_iter().collect())
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a Inline<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T, const N: usize, const K: usize> From<[T; K]> for Inline<T, N> {
    fn from(items: [T; K]) -> Self {
        items.into_iter().collect()
    }
}

impl<T, const N: usize> From<Vec<T>> for Inline<T, N> {
    fn from(items: Vec<T>) -> Self {
        items.into_iter().collect()
    }
}

impl<T, const N: usize> Convert<Inline<T, N>> for T {
    fn convert(self) -> Inline<T, N> {
        std::iter::once(self).collect()
    }
}

impl<T, const N: usize, const K: usize> Convert<Inline<T, N>> for [T; K] {
    fn convert(self) -> Inline<T, N> {
        self.into_iter().collect()
    }
}

impl<T: Clone, const N: usize> Convert<Inline<T, N>> for &[T] {
    fn convert(self) -> Inline<T, N> {
        self.iter().cloned().collect()
    }
}

impl<T, const N: usize> Convert<Inline<T, N>> for Vec<T> {
    fn convert(self) -> Inline<T, N> {
        self.into_iter().collect()
    }
}

/// One field of a [`Style`] a setter writes: a side of the padding, a
/// corner's radius, the text colour. A setter writes one or more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// Binding slot written by [`Styled::display`](crate::styled::Styled::display).
    Display,
    /// Binding slot written by [`Styled::inline`](crate::styled::Styled::inline).
    Inline,
    /// Binding slot written by [`Styled::invisible`](crate::styled::Styled::invisible).
    Invisible,
    /// Binding slot written by [`Styled::position`](crate::styled::Styled::position).
    Position,
    /// Insets used when a box sticks to a scrollport.
    Sticky,
    /// Binding slot written by [`Styled::top`](crate::styled::Styled::top).
    InsetTop,
    /// Binding slot written by [`Styled::right`](crate::styled::Styled::right).
    InsetRight,
    /// Binding slot written by [`Styled::bottom`](crate::styled::Styled::bottom).
    InsetBottom,
    /// Binding slot written by [`Styled::left`](crate::styled::Styled::left).
    InsetLeft,
    /// Binding slot written by [`Styled::flex_direction`](crate::styled::Styled::flex_direction).
    FlexDirection,
    /// Binding slot written by [`Styled::flex_wrap`](crate::styled::Styled::flex_wrap).
    FlexWrap,
    /// Binding slot written by [`Styled::flex_grow`](crate::styled::Styled::flex_grow).
    FlexGrow,
    /// Binding slot written by [`Styled::flex_shrink`](crate::styled::Styled::flex_shrink).
    FlexShrink,
    /// Binding slot written by [`Styled::flex_basis`](crate::styled::Styled::flex_basis).
    FlexBasis,
    /// Binding slot written by [`Styled::align_items`](crate::styled::Styled::align_items).
    AlignItems,
    /// Binding slot written by [`Styled::align_self`](crate::styled::Styled::align_self).
    AlignSelf,
    /// Binding slot written by [`Styled::justify_items`](crate::styled::Styled::justify_items).
    JustifyItems,
    /// Binding slot written by [`Styled::justify_self`](crate::styled::Styled::justify_self).
    JustifySelf,
    /// Binding slot written by [`Styled::justify_content`](crate::styled::Styled::justify_content).
    JustifyContent,
    /// Binding slot written by [`Styled::align_content`](crate::styled::Styled::align_content).
    AlignContent,
    /// Binding slot written by [`Styled::row_gap`](crate::styled::Styled::row_gap).
    RowGap,
    /// Binding slot written by [`Styled::column_gap`](crate::styled::Styled::column_gap).
    ColumnGap,
    /// Binding slot written by [`Styled::grid_columns`](crate::styled::Styled::grid_columns).
    GridColumns,
    /// Binding slot written by [`Styled::grid_rows`](crate::styled::Styled::grid_rows).
    GridRows,
    /// Binding slot written by [`Styled::grid_auto_rows`](crate::styled::Styled::grid_auto_rows).
    GridAutoRows,
    /// Binding slot written by [`Styled::grid_auto_flow`](crate::styled::Styled::grid_auto_flow).
    GridAutoFlow,
    /// Binding slot written by [`Styled::grid_column_start`](crate::styled::Styled::grid_column_start).
    GridColumnStart,
    /// Binding slot written by [`Styled::grid_column_span`](crate::styled::Styled::grid_column_span).
    GridColumnSpan,
    /// Binding slot written by [`Styled::grid_row_start`](crate::styled::Styled::grid_row_start).
    GridRowStart,
    /// Binding slot written by [`Styled::grid_row_span`](crate::styled::Styled::grid_row_span).
    GridRowSpan,
    /// Binding slot written by [`Styled::padding_top`](crate::styled::Styled::padding_top).
    PaddingTop,
    /// Binding slot written by [`Styled::padding_right`](crate::styled::Styled::padding_right).
    PaddingRight,
    /// Binding slot written by [`Styled::padding_bottom`](crate::styled::Styled::padding_bottom).
    PaddingBottom,
    /// Binding slot written by [`Styled::padding_left`](crate::styled::Styled::padding_left).
    PaddingLeft,
    /// Binding slot written by [`Styled::margin_top`](crate::styled::Styled::margin_top).
    MarginTop,
    /// Binding slot written by [`Styled::margin_right`](crate::styled::Styled::margin_right).
    MarginRight,
    /// Binding slot written by [`Styled::margin_bottom`](crate::styled::Styled::margin_bottom).
    MarginBottom,
    /// Binding slot written by [`Styled::margin_left`](crate::styled::Styled::margin_left).
    MarginLeft,
    /// Binding slot written by [`Styled::margin_start`](crate::styled::Styled::margin_start).
    MarginStart,
    /// Binding slot written by [`Styled::margin_end`](crate::styled::Styled::margin_end).
    MarginEnd,
    /// Binding slot written by [`Styled::width`](crate::styled::Styled::width).
    Width,
    /// Binding slot written by [`Styled::height`](crate::styled::Styled::height).
    Height,
    /// Binding slot written by [`Styled::min_width`](crate::styled::Styled::min_width).
    MinWidth,
    /// Binding slot written by [`Styled::min_height`](crate::styled::Styled::min_height).
    MinHeight,
    /// Binding slot written by [`Styled::max_width`](crate::styled::Styled::max_width).
    MaxWidth,
    /// Binding slot written by [`Styled::max_height`](crate::styled::Styled::max_height).
    MaxHeight,
    /// Binding slot written by [`Styled::aspect_ratio`](crate::styled::Styled::aspect_ratio).
    AspectRatio,
    /// Binding slot written by [`Styled::icon_size`](crate::styled::Styled::icon_size).
    IconSize,
    /// Binding slot written by [`Styled::overflow_x`](crate::styled::Styled::overflow_x).
    OverflowX,
    /// Binding slot written by [`Styled::overflow_y`](crate::styled::Styled::overflow_y).
    OverflowY,
    /// Binding slot written by [`Styled::scrollbar_hidden`](crate::styled::Styled::scrollbar_hidden).
    ScrollbarHidden,
    /// Binding slot written by [`Styled::background`](crate::styled::Styled::background).
    Background,
    /// Binding slot written by [`Styled::background_image`](crate::styled::Styled::background_image).
    BackgroundImage,
    /// Binding slot written by [`Styled::border_top`](crate::styled::Styled::border_top).
    BorderTop,
    /// Binding slot written by [`Styled::border_right`](crate::styled::Styled::border_right).
    BorderRight,
    /// Binding slot written by [`Styled::border_bottom`](crate::styled::Styled::border_bottom).
    BorderBottom,
    /// Binding slot written by [`Styled::border_left`](crate::styled::Styled::border_left).
    BorderLeft,
    /// Binding slot written by [`Styled::border_color`](crate::styled::Styled::border_color).
    BorderColor,
    /// Binding slot written by [`Styled::border_style`](crate::styled::Styled::border_style).
    BorderStyle,
    /// Binding slot written by [`Styled::decoration_style`](crate::styled::Styled::decoration_style).
    DecorationStyle,
    /// Binding slot written by [`Styled::decoration_color`](crate::styled::Styled::decoration_color).
    DecorationColor,
    /// Write the upper-left corner radius.
    RadiusTopLeft,
    /// The curve that a partial radius setter preserves.
    ShapeCurve,
    /// Write the upper-right corner radius.
    RadiusTopRight,
    /// Write the lower-right corner radius.
    RadiusBottomRight,
    /// Write the lower-left corner radius.
    RadiusBottomLeft,
    /// Binding slot written by [`Styled::shadow`](crate::styled::Styled::shadow).
    Shadows,
    /// Binding slot written by [`Styled::ring`](crate::styled::Styled::ring).
    Ring,
    /// Binding slot written by [`Styled::opacity`](crate::styled::Styled::opacity).
    Opacity,
    /// Binding slot written by [`Styled::rotate`](crate::styled::Styled::rotate).
    Rotate,
    /// Binding slot written by [`Styled::scale`](crate::styled::Styled::scale).
    Scale,
    /// Binding slot for the horizontal scale factor.
    ScaleX,
    /// Binding slot for the vertical scale factor.
    ScaleY,
    /// Binding slot written by [`Styled::translate_x`](crate::styled::Styled::translate_x).
    TranslateX,
    /// Binding slot written by [`Styled::translate_y`](crate::styled::Styled::translate_y).
    TranslateY,
    /// Binding slot written by [`Styled::origin`](crate::styled::Styled::origin).
    Origin,
    /// Binding slot written by [`Styled::mask`](crate::styled::Styled::mask).
    Mask,
    /// Binding slot written by [`Styled::filters`](crate::styled::Styled::filters).
    Filters,
    /// Binding slot written by [`Styled::cursor`](crate::styled::Styled::cursor).
    Cursor,
    /// Binding slot written by [`Styled::transition`](crate::styled::Styled::transition).
    Transition,
    /// Binding slot written by [`Styled::duration_ms`](crate::styled::Styled::duration_ms).
    Duration,
    /// Binding slot written by [`Styled::delay_ms`](crate::styled::Styled::delay_ms).
    Delay,
    /// Binding slot written by [`Styled::ease`](crate::styled::Styled::ease).
    Easing,
    /// Binding slot written by [`Styled::animation`](crate::styled::Styled::animation).
    Animation,
    /// Binding slot written by [`Styled::exit_animation`](crate::styled::Styled::exit_animation).
    ExitAnimation,
    /// Binding slot written by [`Styled::text_color`](crate::styled::Styled::text_color).
    TextColor,
    /// Binding slot written by [`Styled::text_size`](crate::styled::Styled::text_size).
    TextSize,
    /// Binding slot written by [`Styled::line_height`](crate::styled::Styled::line_height).
    LineHeight,
    /// Binding slot written by [`Styled::font_weight`](crate::styled::Styled::font_weight).
    FontWeight,
    /// Binding slot written by [`Styled::font_family`](crate::styled::Styled::font_family).
    FontFamily,
    /// Binding slot written by [`Styled::text_align`](crate::styled::Styled::text_align).
    TextAlign,
    /// Binding slot written by [`Styled::direction`](crate::styled::Styled::direction).
    Direction,
    /// Binding slot written by [`Styled::nowrap`](crate::styled::Styled::nowrap).
    Nowrap,
    /// Binding slot written by [`Styled::truncate`](crate::styled::Styled::truncate).
    Truncate,
    /// Binding slot written by [`Styled::line_clamp`](crate::styled::Styled::line_clamp).
    LineClamp,
    /// Binding slot written by [`Styled::text_wrap`](crate::styled::Styled::text_wrap).
    TextWrap,
    /// Binding slot written by [`Styled::italic`](crate::styled::Styled::italic).
    Italic,
    /// Binding slot written by [`Styled::underline`](crate::styled::Styled::underline).
    Underline,
    /// Binding slot written by [`Styled::underline_offset`](crate::styled::Styled::underline_offset).
    UnderlineOffset,
    /// Binding slot written by [`Styled::line_through`](crate::styled::Styled::line_through).
    LineThrough,
    /// Binding slot written by [`Styled::tracking`](crate::styled::Styled::tracking).
    Tracking,
    /// Binding slot written by [`Styled::tabular_nums`](crate::styled::Styled::tabular_nums).
    TabularNums,
    /// Binding slot written by the inherited display case setter.
    TextCase,
    /// Write the stroke thickness used when painting the node.
    StrokeWidth,
    /// Write the foreground colour of a field's placeholder.
    PlaceholderColor,
    /// Write the colour used for the text selection.
    SelectionColor,
    /// Binding slot written by [`Styled::edge_bar`](crate::styled::Styled::edge_bar).
    EdgeBar,
    /// Binding slot written by [`Styled::inset_layer`](crate::styled::Styled::inset_layer).
    InsetLayer,
    /// Binding slot written by [`Styled::overlay_border`](crate::styled::Styled::overlay_border).
    OverlayBorder,
    /// Binding slot written by [`Styled::backdrop`](crate::styled::Styled::backdrop).
    Backdrop,
    /// Binding slot written by [`Styled::hit_slop`](crate::styled::Styled::hit_slop).
    HitSlop,
    /// Binding slot written by [`Styled::background_clip`](crate::styled::Styled::background_clip).
    BackgroundClip,
}

impl Field {
    /// Its bit in [`Fields`].
    const fn bit(self) -> u128 {
        match self {
            Self::Display => 1 << 0,
            Self::Inline => 1 << 1,
            Self::Invisible => 1 << 2,
            Self::Position => 1 << 3,
            Self::Sticky => 1 << 111,
            Self::InsetTop => 1 << 4,
            Self::InsetRight => 1 << 5,
            Self::InsetBottom => 1 << 6,
            Self::InsetLeft => 1 << 7,
            Self::FlexDirection => 1 << 8,
            Self::FlexWrap => 1 << 9,
            Self::FlexGrow => 1 << 10,
            Self::FlexShrink => 1 << 11,
            Self::FlexBasis => 1 << 12,
            Self::AlignItems => 1 << 13,
            Self::AlignSelf => 1 << 14,
            Self::JustifyItems => 1 << 15,
            Self::JustifySelf => 1 << 16,
            Self::JustifyContent => 1 << 17,
            Self::AlignContent => 1 << 18,
            Self::RowGap => 1 << 19,
            Self::ColumnGap => 1 << 20,
            Self::GridColumns => 1 << 21,
            Self::GridRows => 1 << 22,
            Self::GridAutoRows => 1 << 23,
            Self::GridAutoFlow => 1 << 24,
            Self::GridColumnStart => 1 << 25,
            Self::GridColumnSpan => 1 << 26,
            Self::GridRowStart => 1 << 27,
            Self::GridRowSpan => 1 << 28,
            Self::PaddingTop => 1 << 29,
            Self::PaddingRight => 1 << 30,
            Self::PaddingBottom => 1 << 31,
            Self::PaddingLeft => 1 << 32,
            Self::MarginTop => 1 << 33,
            Self::MarginRight => 1 << 34,
            Self::MarginBottom => 1 << 35,
            Self::MarginLeft => 1 << 36,
            Self::MarginStart => 1 << 37,
            Self::MarginEnd => 1 << 38,
            Self::Width => 1 << 39,
            Self::Height => 1 << 40,
            Self::MinWidth => 1 << 41,
            Self::MinHeight => 1 << 42,
            Self::MaxWidth => 1 << 43,
            Self::MaxHeight => 1 << 44,
            Self::AspectRatio => 1 << 45,
            Self::IconSize => 1 << 46,
            Self::OverflowX => 1 << 47,
            Self::OverflowY => 1 << 48,
            Self::ScrollbarHidden => 1 << 49,
            Self::Background => 1 << 50,
            Self::BackgroundImage => 1 << 51,
            Self::BorderTop => 1 << 52,
            Self::BorderRight => 1 << 53,
            Self::BorderBottom => 1 << 54,
            Self::BorderLeft => 1 << 55,
            Self::BorderColor => 1 << 56,
            Self::BorderStyle => 1 << 108,
            Self::DecorationStyle => 1 << 109,
            Self::DecorationColor => 1 << 110,
            Self::RadiusTopLeft => 1 << 57,
            Self::RadiusTopRight => 1 << 58,
            Self::RadiusBottomRight => 1 << 59,
            Self::RadiusBottomLeft => 1 << 60,
            Self::Shadows => 1 << 61,
            Self::Ring => 1 << 62,
            Self::Opacity => 1 << 63,
            Self::Rotate => 1 << 64,
            Self::Scale => 1 << 65,
            Self::ScaleX => 1 << 106,
            Self::ScaleY => 1 << 107,
            Self::TranslateX => 1 << 66,
            Self::TranslateY => 1 << 67,
            Self::Origin => 1 << 68,
            Self::Mask => 1 << 69,
            Self::Filters => 1 << 70,
            Self::Cursor => 1 << 71,
            Self::Transition => 1 << 72,
            Self::Duration => 1 << 73,
            Self::Delay => 1 << 74,
            Self::Easing => 1 << 75,
            Self::Animation => 1 << 76,
            Self::ExitAnimation => 1 << 77,
            Self::TextColor => 1 << 78,
            Self::TextSize => 1 << 79,
            Self::LineHeight => 1 << 80,
            Self::FontWeight => 1 << 81,
            Self::FontFamily => 1 << 82,
            Self::TextAlign => 1 << 83,
            Self::Direction => 1 << 84,
            Self::Nowrap => 1 << 85,
            Self::Truncate => 1 << 86,
            Self::LineClamp => 1 << 87,
            Self::TextWrap => 1 << 88,
            Self::Italic => 1 << 89,
            Self::Underline => 1 << 90,
            Self::UnderlineOffset => 1 << 91,
            Self::LineThrough => 1 << 92,
            Self::Tracking => 1 << 93,
            Self::TabularNums => 1 << 94,
            Self::TextCase => 1 << 105,
            Self::StrokeWidth => 1 << 95,
            Self::PlaceholderColor => 1 << 96,
            Self::SelectionColor => 1 << 97,
            Self::EdgeBar => 1 << 98,
            Self::InsetLayer => 1 << 99,
            Self::OverlayBorder => 1 << 100,
            Self::Backdrop => 1 << 101,
            Self::HitSlop => 1 << 102,
            Self::BackgroundClip => 1 << 103,
            Self::ShapeCurve => 1 << 104,
        }
    }
}

/// The [`Field`]s one write sets, a bit each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fields(u128);

impl Fields {
    /// The fields in `fields`.
    #[must_use]
    pub const fn of(fields: &[Field]) -> Self {
        let (mut bits, mut rest) = (0_u128, fields);
        while let [field, tail @ ..] = rest {
            bits |= field.bit();
            rest = tail;
        }
        Self(bits)
    }

    /// Whether every field of `other` is one of these.
    #[must_use]
    pub const fn covers(self, other: Self) -> bool {
        other.0 & !self.0 == 0
    }

    /// Whether any field of `other` is one of these.
    #[must_use]
    pub const fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// The fields only paint reads: none moves a box, changes what
    /// scrolls (scrollable overflow is the layout's rectangle, not ink),
    /// or is read by a hit test or a screen reader. A node that is not
    /// painted shows nothing of them (ADR-0062): paint records nothing of
    /// an invisible node and draws its group at opacity 0 whatever its
    /// own. Transforms are not here (they move what is hit and what
    /// scrolls), nor filters, masks and backdrops: how paint makes their
    /// layers for a node it does not paint was not read (D593).
    const PAINT: Self = Self::of(&[
        Field::Background,
        Field::BackgroundImage,
        Field::BorderColor,
        Field::TextColor,
        Field::DecorationColor,
        Field::PlaceholderColor,
        Field::SelectionColor,
        Field::Opacity,
        Field::Shadows,
        Field::Ring,
    ]);
}

/// What one replayed write is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A fixed value written after a binding (kept so the order of writes
    /// holds; the fixed style has it too).
    Fixed,
    /// A bound setter.
    Bound,
    /// One subscription to a shared set of resolved writes.
    Preset,
    /// A parent's tracked restyle of a node
    /// ([`crate::Element::restyle`]): it runs after the node's own writes,
    /// so the properties it writes are the parent's. The fixed style does
    /// not have it.
    Restyle,
}

/// One write a node's resolve replays.
#[derive(Clone)]
pub(crate) struct Op {
    fields: Fields,
    kind: Kind,
    run: Run,
}

/// What a write runs.
#[derive(Clone)]
enum Run {
    /// A fixed value, or a parent's restyle: it writes as it runs.
    Write(Rc<dyn Fn(&mut Style)>),
    /// A closure: each node it is mounted on runs it on its own
    /// ([`Mounted::eval`]) and writes what it gave there where the writes
    /// replay ([`Mounted::write`]).
    Bound(Rc<dyn Bound>),
    /// An included preset keeps its own publication and admission state.
    Preset(Preset),
}

/// A bound setter, as the element keeps it: what it reads (a closure, or
/// a source: [`source`]) and the write of what that gives, one allocation
/// behind one pointer, shared by every clone of the element and every
/// node it is mounted on. It holds no state: what one mount last gave is
/// that mount's ([`Mounted`]), so a node never sees another's value and a
/// cold build (the cold check, a fork) runs it without touching a live
/// node's.
///
/// Where the types go: a setter keeps the type of what it was given and
/// the setter's write `W` up to [`IntoValue::into_setting`], which makes the
/// [`Pair`] and erases it here, once per definition. A mount
/// ([`Bound::mount`]) makes a [`Mount`] typed by the value alone, erased
/// once more behind [`Mounted`]: comparing what it gave with what that
/// mount last gave is compiled once per value type, and reading and
/// writing are one-line calls into the pair (GUI-MONO, D264 form P), with
/// no downcast but to rebind.
pub(crate) trait Bound: Any {
    /// Evaluate under a shared tracker's read and capture a fixed write.
    fn resolve(&self) -> Rc<dyn Captured>;
    /// A mount of it on one node: the typed cell of what it last gave
    /// there, empty until its first run.
    fn mount(self: Rc<Self>) -> Box<dyn Mounted>;
    /// Read and write what it gives, keeping nothing, tracked by whatever
    /// runs (a bare [`Style`], a span, a write replayed without its mount).
    fn apply(&self, style: &mut Style);
}

/// One mount of a [`Bound`] on one node: the definition and what it last
/// gave there, typed, and for a source its registration. Owned by that
/// node's binding state (`layout::binding::BoundRun`), which holds the
/// tracker a closure runs under; a source needs none.
pub(crate) trait Mounted {
    /// Whether it is a mount of `def`.
    fn is(&self, def: &Rc<dyn Bound>) -> bool;
    /// Mount `def` here in place of its own definition when the read and
    /// write types match. Clear the previous definition's value so that
    /// `def` writes nothing until it first gives a value. A source keeps
    /// its registration while it reads the same source. False when `def`
    /// is of another type.
    fn rebind(&mut self, def: &Rc<dyn Bound>) -> bool;
    /// Whether it runs under a tracker of its own (a closure, or the one
    /// mount of a signal), which says when it must run again. Another
    /// source registers with what it reads.
    fn tracked(&self) -> bool;
    /// It is about to run: a source registers with what it reads, to wake
    /// `mark` (its node's), and its wake is taken. Before [`Self::tracked`]
    /// is asked: registering decides whether a signal's mount reads it
    /// alone, tracked.
    fn prepare(&mut self, mark: &crate::reactive::Mark);
    /// A source's mount: whether it must run (it never ran, or what it
    /// reads woke it since). Never for a closure: its tracker says so.
    fn due(&self) -> bool;
    /// Read, keeping what it gave; whether that differs from what it last
    /// gave (true on the first run), once [`Self::prepare`]d. A closure
    /// runs tracked by whatever is running (its tracker), as does the one
    /// mount of a signal; another source reads untracked. Allocates
    /// nothing past what the closure does, and in steady state nothing for
    /// a source.
    ///
    /// The cutoff is `PartialEq`, as a signal's is: a value equal to the
    /// last is not written, and the node's style as last replayed stands.
    /// So a type a setter binds must hold values equal under `PartialEq`
    /// interchangeable for all a restyle or a replay may observe (an
    /// `f32` that is `-0.0` where `+0.0` stood keeps `+0.0`); a type that
    /// breaks this must not be bound.
    fn eval(&mut self) -> bool;
    /// Write what it last gave; false, writing nothing, before its first run.
    fn write(&self, style: &mut Style) -> bool;
    /// What it last gave, as a mount of its own that registers with
    /// nothing: a held write a cold build reuses in its place (ADR-0015,
    /// rule 12, a hold per setter), never running its closure.
    fn snapshot(&self) -> Box<dyn Mounted>;
}

/// What a bound setter reads, `R`, and the setter's write `W` of what it
/// gives, in one allocation (GUI-MONO, D264 form P). Its code per closure
/// and setter is the one-line methods of [`Bound`], [`BoundOf`] and
/// [`Watch`]; everything with state is its [`Mount`]'s, per value type.
struct Pair<R, W> {
    read: R,
    write: W,
}

impl<R: Read, W> Pair<R, W> {
    const fn new(read: R, write: W) -> Self {
        Self { read, write }
    }
}

impl<R, W> Bound for Pair<R, W>
where
    R: Read,
    R::Out: Clone + PartialEq + 'static,
    W: Fn(&mut Style, R::Out) + Copy + 'static,
{
    fn resolve(&self) -> Rc<dyn Captured> {
        let value = {
            let _getting = crate::reactive::BindGetting::enter();
            self.read.get()
        };
        Rc::new(CapturedValue(value, self.write))
    }

    fn mount(self: Rc<Self>) -> Box<dyn Mounted> {
        mount::<R::Out>(self)
    }

    fn apply(&self, style: &mut Style) {
        (self.write)(style, self.read.get());
    }
}

/// A bound setter's definition as its [`Mount`] sees it: generic over the
/// value it gives alone, whatever the closure and setter.
trait BoundOf<T>: Watch {
    /// [`Read::peek`].
    fn peek(&self, solo: bool) -> T;
    /// The setter's write of `value`.
    fn write(&self, style: &mut Style, value: T);
    /// `def` as a definition of this one's own type (the same closure, or
    /// source, and the same setter); `None` for any other (invariant 3:
    /// never by the value type alone).
    fn retarget(&self, def: &Rc<dyn Bound>) -> Option<Rc<dyn BoundOf<T>>>;
}

impl<R, W> Watch for Pair<R, W>
where
    R: Read,
{
    fn tracked(&self) -> bool {
        R::TRACKED
    }

    fn watch(&self, mark: &crate::reactive::Mark, wait: &mut Option<Wait>) {
        self.read.watch(mark, wait);
    }
}

impl<R, W> BoundOf<R::Out> for Pair<R, W>
where
    R: Read,
    R::Out: Clone + PartialEq + 'static,
    W: Fn(&mut Style, R::Out) + Copy + 'static,
{
    fn peek(&self, solo: bool) -> R::Out {
        self.read.peek(solo)
    }

    fn write(&self, style: &mut Style, value: R::Out) {
        (self.write)(style, value);
    }

    fn retarget(&self, def: &Rc<dyn Bound>) -> Option<Rc<dyn BoundOf<R::Out>>> {
        let any: Rc<dyn Any> = Rc::<dyn Bound>::clone(def);
        let def: Rc<dyn BoundOf<R::Out>> = any.downcast::<Self>().ok()?;
        Some(def)
    }
}

/// A new mount of `def`, empty until its first run.
fn mount<T: Clone + PartialEq + 'static>(def: Rc<dyn BoundOf<T>>) -> Box<dyn Mounted> {
    Box::new(Mount {
        def,
        last: None,
        wait: None,
    })
}

/// [`Mounted`] for a [`Pair`]: the typed comparison cell, and a source's
/// registration.
struct Mount<T> {
    def: Rc<dyn BoundOf<T>>,
    last: Option<T>,
    wait: Option<Wait>,
}

impl<T: Clone + PartialEq + 'static> Mounted for Mount<T> {
    fn is(&self, def: &Rc<dyn Bound>) -> bool {
        std::ptr::addr_eq(Rc::as_ptr(&self.def), Rc::as_ptr(def))
    }

    fn rebind(&mut self, def: &Rc<dyn Bound>) -> bool {
        match self.def.retarget(def) {
            Some(def) => {
                self.last = None;
                self.def = def;
                true
            }
            None => false,
        }
    }

    fn tracked(&self) -> bool {
        self.def.tracked() || self.wait.as_ref().is_some_and(|w| w.is_solo())
    }

    fn prepare(&mut self, mark: &crate::reactive::Mark) {
        let read: &dyn Watch = &*self.def;
        source::watch(read, mark, &mut self.wait);
    }

    fn due(&self) -> bool {
        source::due(self.tracked(), self.wait.as_ref())
    }

    fn eval(&mut self) -> bool {
        let solo = self.wait.as_ref().is_some_and(|w| w.is_solo());
        let v = self.def.peek(solo);
        if self.last.as_ref() == Some(&v) {
            return false;
        }
        self.last = Some(v);
        true
    }

    fn write(&self, style: &mut Style) -> bool {
        match &self.last {
            Some(v) => {
                self.def.write(style, v.clone());
                true
            }
            None => false,
        }
    }

    fn snapshot(&self) -> Box<dyn Mounted> {
        Box::new(Self {
            def: Rc::clone(&self.def),
            last: self.last.clone(),
            wait: None,
        })
    }
}

impl Op {
    pub(crate) fn is_preset(&self) -> bool {
        self.kind == Kind::Preset
    }

    /// Its definition, for a bound setter.
    pub(crate) fn bound(&self) -> Option<&Rc<dyn Bound>> {
        match &self.run {
            Run::Bound(b) => Some(b),
            Run::Preset(p) => Some(&p.0.bound),
            Run::Write(_) => None,
        }
    }

    /// Whether it is a parent's restyle: the one write that may read
    /// signals as it replays (a fixed write writes a value; a bound one,
    /// what its mount last gave).
    pub(crate) fn restyles(&self) -> bool {
        self.kind == Kind::Restyle
    }

    /// Whether all it writes is colour a node paints ([`Fields::PAINT`]).
    /// A restyle is not: it may write anything.
    pub(crate) fn paints_only(&self) -> bool {
        self.kind != Kind::Restyle && Fields::PAINT.covers(self.fields)
    }

    /// Run it over `style`: a bound one runs its closure.
    pub(crate) fn apply(&self, style: &mut Style) {
        match &self.run {
            Run::Write(w) => w(style),
            Run::Bound(b) => b.apply(style),
            Run::Preset(p) => p.0.bound.apply(style),
        }
    }
}

/// The bound properties of a node: the writes its style resolve replays
/// over the node's fixed style, in the order they were set. Empty, it
/// holds nothing on the heap.
#[derive(Clone, Default)]
pub struct Bindings(Option<Rc<Vec<Op>>>);

type FixedWrite = Rc<dyn Fn(&mut Style)>;

/// A setter's typed value and the write that consumes it. Each version belongs
/// to the same definition, so comparing values requires no style replay.
pub(crate) trait Captured: Any {
    fn apply(&self, style: &mut Style);
    fn same(&self, other: &dyn Captured) -> bool;
}

struct CapturedValue<T, W>(T, W);

impl<T: Clone + PartialEq + 'static, W: Fn(&mut Style, T) + 'static> Captured for CapturedValue<T, W> {
    fn apply(&self, style: &mut Style) {
        (self.1)(style, self.0.clone());
    }

    fn same(&self, other: &dyn Captured) -> bool {
        let other: &dyn Any = other;
        other.downcast_ref::<Self>().is_some_and(|other| self.0 == other.0)
    }
}

enum ResolvedWrite {
    Fixed(FixedWrite),
    Bound(Rc<dyn Captured>),
    Nested(Writes),
}

#[derive(Clone, Default)]
struct Writes(Rc<[ResolvedWrite]>);

impl PartialEq for Writes {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Writes {
    fn capture(ops: &[Op], tracked: bool) -> Self {
        Self(
            ops.iter()
                .map(|op| match &op.run {
                    Run::Write(write) => ResolvedWrite::Fixed(write.clone()),
                    Run::Bound(def) => {
                        crate::component::count_binding();
                        ResolvedWrite::Bound(def.resolve())
                    }
                    Run::Preset(p) => {
                        ResolvedWrite::Nested(if tracked { p.0.read.get() } else { p.0.read.peek(false) })
                    }
                })
                .collect(),
        )
    }

    /// Once per provider refresh. Mounts compare only the shared pointer.
    fn equivalent(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().zip(other.0.iter()).all(|(a, b)| match (a, b) {
                (ResolvedWrite::Fixed(a), ResolvedWrite::Fixed(b)) => Rc::ptr_eq(a, b),
                (ResolvedWrite::Bound(a), ResolvedWrite::Bound(b)) => a.same(&**b),
                (ResolvedWrite::Nested(a), ResolvedWrite::Nested(b)) => a == b,
                _ => false,
            })
    }

    fn apply(&self, style: &mut Style) {
        for write in self.0.iter() {
            match write {
                ResolvedWrite::Fixed(write) => write(style),
                ResolvedWrite::Bound(value) => value.apply(style),
                ResolvedWrite::Nested(writes) => writes.apply(style),
            }
        }
    }
}

/// Typed setters captured by a shared style preset.
///
/// Each setter declares the fields it owns. Raw style mutation is unavailable.
/// ```compile_fail,E0599
/// use gui::{Preset, Styled};
/// Preset::new(|mut s| { s.style_mut().opacity = 0.25; s });
/// ```
#[derive(Default)]
pub struct PresetStyle {
    bindings: Bindings,
    fixed: Vec<FixedWrite>,
}

impl PresetStyle {
    #[track_caller]
    pub(crate) fn capture<T, M, W>(&mut self, fields: Fields, value: impl IntoValue<T, M>, write: W)
    where
        T: Clone + PartialEq + 'static,
        W: Fn(&mut Style, T) + Copy + 'static,
    {
        match value.into_setting(write, true).0 {
            Given::Fixed(value) => {
                let apply: FixedWrite = Rc::new(move |s| write(s, value.clone()));
                self.fixed.push(apply.clone());
                self.bindings.push(Op {
                    fields,
                    kind: Kind::Fixed,
                    run: Run::Write(apply),
                });
            }
            Given::Bound(def) => self.bindings.bound(fields, def),
        }
    }

    /// Include another preset at this position in the setter sequence.
    #[must_use]
    pub fn preset(mut self, preset: &Preset) -> Self {
        self.fixed.extend(preset.0.fixed.iter().cloned());
        self.bindings.push(preset.op());
        self
    }
}

/// A set of style writes evaluated once for every mounted user.
#[derive(Clone)]
pub struct Preset(Rc<PresetDef>);

struct PresetDef {
    fields: Fields,
    bound: Rc<dyn Bound>,
    read: Rc<source::PresetRead>,
    fixed: Vec<FixedWrite>,
}

impl Preset {
    /// Capture the setter definitions. The first mounted user evaluates them
    /// under the shared hub, which subscribes to their inputs at that point.
    pub fn new(build: impl FnOnce(PresetStyle) -> PresetStyle) -> Self {
        let PresetStyle { bindings, fixed } = build(PresetStyle::default());
        let ops = bindings.0.unwrap_or_default();
        let fields = Fields(ops.iter().fold(0, |bits, op| bits | op.fields.0));
        let read = source::PresetRead::new(ops);
        let bound = Rc::new(Pair::new(read.clone(), |s: &mut Style, writes: Writes| writes.apply(s)));
        Self(Rc::new(PresetDef {
            fields,
            bound,
            read,
            fixed,
        }))
    }

    fn op(&self) -> Op {
        Op {
            fields: self.0.fields,
            kind: Kind::Preset,
            run: Run::Preset(self.clone()),
        }
    }

    /// Live subscriptions, for window-size and teardown checks.
    #[cfg(feature = "testing")]
    #[must_use]
    pub fn waiters(&self) -> usize {
        self.0.read.waiter_count()
    }

    pub(crate) fn install(&self, style: &mut Style, bindings: Option<&mut Bindings>) {
        if let Some(bindings) = bindings {
            for write in &self.0.fixed {
                write(style);
            }
            bindings.push(self.op());
        } else {
            self.0.bound.apply(style);
        }
    }
}

impl Bindings {
    /// The writes to replay, shared, for the resolve's memo to know them by
    /// pointer; `None` when nothing is bound.
    pub(crate) fn ops(&self) -> Option<&Rc<Vec<Op>>> {
        self.0.as_ref()
    }

    /// Whether any property is bound.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// Replay the bound properties over `style`, as the node's resolve
    /// does over its fixed style: each closure runs, tracked by whatever is
    /// running, and writes its property.
    pub fn apply_to(&self, style: &mut Style) {
        if let Some(ops) = &self.0 {
            apply(ops, style);
        }
    }

    /// `fields` were written with a fixed value. It owns what an earlier
    /// write of no more than them wrote, which goes ([`owned`]); what is
    /// left decides the rest, so the check runs after the drop: nothing
    /// bound left, nothing replays (the fixed style holds every write); a
    /// write left that touches these fields, or a restyle, and it replays
    /// after them; else the fixed style holds it as it stands under the
    /// replay. A list shared with a clone is copied only when it changes.
    fn fixed<T, W>(&mut self, fields: Fields, value: &T, write: W)
    where
        T: Clone + 'static,
        W: Fn(&mut Style, T) + 'static,
    {
        let Some(ops) = &mut self.0 else {
            return;
        };
        let left = || ops.iter().filter(|o| !owned(fields, o));
        if left().all(|o| o.kind == Kind::Fixed) {
            self.0 = None;
            return;
        }
        let replays = left().any(|o| o.kind == Kind::Restyle || o.fields.meets(fields));
        if !replays && !ops.iter().any(|o| owned(fields, o)) {
            return;
        }
        let ops = Rc::make_mut(ops);
        ops.retain(|o| !owned(fields, o));
        if replays {
            let value = value.clone();
            ops.push(Op {
                fields,
                kind: Kind::Fixed,
                run: Run::Write(Rc::new(move |s| write(s, value.clone()))),
            });
        }
    }

    /// `fields` were bound to `def`: it owns what an earlier write of no
    /// more than them wrote, and replays after what is left.
    fn bound(&mut self, fields: Fields, def: Rc<dyn Bound>) {
        self.push(Op {
            fields,
            kind: Kind::Bound,
            run: Run::Bound(def),
        });
    }

    fn push(&mut self, op: Op) {
        let ops = Rc::make_mut(self.0.get_or_insert_default());
        ops.retain(|o| !owned(op.fields, o));
        ops.push(op);
    }

    /// Replay `f` after every write the node made, as a parent's restyle
    /// of it: what `f` writes is the parent's, over a binding of the same
    /// property. A fixed node also needs replay to track the parent's reads.
    pub(crate) fn restyle(&mut self, f: Rc<dyn Fn(Style) -> Style>) -> bool {
        Rc::make_mut(self.0.get_or_insert_default()).push(Op {
            fields: Fields::of(&[]),
            kind: Kind::Restyle,
            run: Run::Write(Rc::new(move |s| *s = f(std::mem::take(s)))),
        });
        true
    }
}

/// Whether a later write of every one of `fields` owns `op`: it wrote no
/// more than them. A restyle (which writes what it writes) it never owns;
/// that stays before it.
fn owned(fields: Fields, op: &Op) -> bool {
    op.kind != Kind::Restyle && fields.covers(op.fields)
}

/// Replay `ops` over `style`.
pub(crate) fn apply(ops: &[Op], style: &mut Style) {
    for op in ops {
        op.apply(style);
    }
}

/// Write `fields` of `style` with `value`. A closure is kept in
/// `bindings` to run where the node resolves; without `bindings` (a
/// bare [`Style`], a span) it runs now, tracked by whatever is
/// running.
#[track_caller]
pub(crate) fn set<T, M, W>(
    style: &mut Style,
    bindings: Option<&mut Bindings>,
    fields: Fields,
    value: impl IntoValue<T, M>,
    write: W,
) where
    T: Clone + PartialEq + 'static,
    W: Fn(&mut Style, T) + Copy + 'static,
{
    // A shell (GUI-MONO, D264): what it was given is per caller; what is
    // done with it is per setter ([`set_given`]) and, bound, compiled once
    // ([`set_bound`]).
    let given = value.into_setting(write, bindings.is_some()).0;
    set_given(style, bindings, fields, given, write);
}

/// [`set`] of what the setter was given, per setter.
fn set_given<T, W>(style: &mut Style, bindings: Option<&mut Bindings>, fields: Fields, given: Given<T>, write: W)
where
    T: Clone + 'static,
    W: Fn(&mut Style, T) + Copy + 'static,
{
    match given {
        Given::Fixed(v) => {
            // Cloned only when a binding keeps a replay of it too (a
            // spilled list would allocate one for nothing).
            if let Some(b) = bindings {
                b.fixed(fields, &v, write);
            }
            write(style, v);
        }
        Given::Bound(def) => set_bound(style, bindings, fields, def),
    }
}

/// [`set`] of a bound setter.
fn set_bound(style: &mut Style, bindings: Option<&mut Bindings>, fields: Fields, def: Rc<dyn Bound>) {
    match bindings {
        Some(b) => b.bound(fields, def),
        // Not made: `into_setting` without `keep` gives a value.
        None => def.apply(style),
    }
}

#[cfg(test)]
mod tests {
    use super::{Bindings, Field, Fields, set};
    use crate::style::Style;

    /// Every field, checked to be every one: a field added to [`Field`]
    /// and not here does not compile.
    macro_rules! every_field {
        ($($f:ident),* $(,)?) => {
            const EVERY: &[Field] = &[$(Field::$f),*];
            #[expect(dead_code, reason = "it holds the list to every variant")]
            const fn listed(f: Field) {
                match f {
                    $(Field::$f)|* => {}
                }
            }
        };
    }

    every_field!(
        Display,
        Inline,
        Invisible,
        Position,
        Sticky,
        InsetTop,
        InsetRight,
        InsetBottom,
        InsetLeft,
        FlexDirection,
        FlexWrap,
        FlexGrow,
        FlexShrink,
        FlexBasis,
        AlignItems,
        AlignSelf,
        JustifyItems,
        JustifySelf,
        JustifyContent,
        AlignContent,
        RowGap,
        ColumnGap,
        GridColumns,
        GridRows,
        GridAutoRows,
        GridAutoFlow,
        GridColumnStart,
        GridColumnSpan,
        GridRowStart,
        GridRowSpan,
        PaddingTop,
        PaddingRight,
        PaddingBottom,
        PaddingLeft,
        MarginTop,
        MarginRight,
        MarginBottom,
        MarginLeft,
        MarginStart,
        MarginEnd,
        Width,
        Height,
        MinWidth,
        MinHeight,
        MaxWidth,
        MaxHeight,
        AspectRatio,
        IconSize,
        OverflowX,
        OverflowY,
        ScrollbarHidden,
        Background,
        BackgroundImage,
        BorderTop,
        BorderRight,
        BorderBottom,
        BorderLeft,
        BorderColor,
        BorderStyle,
        DecorationStyle,
        DecorationColor,
        RadiusTopLeft,
        ShapeCurve,
        RadiusTopRight,
        RadiusBottomRight,
        RadiusBottomLeft,
        Shadows,
        Ring,
        Opacity,
        Rotate,
        Scale,
        ScaleX,
        ScaleY,
        TranslateX,
        TranslateY,
        Origin,
        Mask,
        Filters,
        Cursor,
        Transition,
        Duration,
        Delay,
        Easing,
        Animation,
        ExitAnimation,
        TextColor,
        TextSize,
        LineHeight,
        FontWeight,
        FontFamily,
        TextAlign,
        Direction,
        Nowrap,
        Truncate,
        LineClamp,
        TextWrap,
        Italic,
        Underline,
        UnderlineOffset,
        LineThrough,
        Tracking,
        TabularNums,
        TextCase,
        StrokeWidth,
        PlaceholderColor,
        SelectionColor,
        EdgeBar,
        InsetLayer,
        OverlayBorder,
        Backdrop,
        HitSlop,
        BackgroundClip,
    );

    #[test]
    fn each_field_has_a_bit_of_its_own() {
        let mut seen = 0_u128;
        for &f in EVERY {
            let bit = f.bit();
            assert_eq!(bit.count_ones(), 1, "{f:?} has one bit");
            assert_eq!(seen & bit, 0, "{f:?} shares its bit");
            seen |= bit;
        }
    }

    #[test]
    fn a_write_covers_the_fields_it_sets() {
        let padding = Fields::of(&[
            Field::PaddingTop,
            Field::PaddingRight,
            Field::PaddingBottom,
            Field::PaddingLeft,
        ]);
        let x = Fields::of(&[Field::PaddingRight, Field::PaddingLeft]);
        assert!(padding.covers(x));
        assert!(!x.covers(padding));
        assert!(x.covers(Fields::of(&[])));
        assert!(padding.meets(x));
        assert!(!x.meets(Fields::of(&[Field::PaddingTop])));
    }

    fn opacity(s: &mut Style, v: f32) {
        s.opacity = v;
    }

    fn rotate(s: &mut Style, v: f32) {
        s.transform.rotate = v;
    }

    /// The style the node resolves to: its fixed style, the writes replayed.
    fn resolved(style: &Style, b: &Bindings) -> Style {
        let mut out = style.clone();
        b.apply_to(&mut out);
        out
    }

    #[test]
    fn a_fixed_write_of_other_fields_after_a_binding_keeps_nothing() {
        let (mut style, mut b) = (Style::default(), Bindings::default());
        set(
            &mut style,
            Some(&mut b),
            Fields::of(&[Field::Opacity]),
            || 0.5_f32,
            opacity,
        );
        set(&mut style, Some(&mut b), Fields::of(&[Field::Rotate]), 90.0_f32, rotate);
        assert_eq!(b.ops().map(|o| o.len()), Some(1), "only the binding is replayed");
        let s = resolved(&style, &b);
        assert!((s.opacity - 0.5).abs() < f32::EPSILON);
        assert!((s.transform.rotate - 90.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_fixed_write_after_a_binding_of_its_field_still_wins() {
        let (mut style, mut b) = (Style::default(), Bindings::default());
        set(
            &mut style,
            Some(&mut b),
            Fields::of(&[Field::Opacity]),
            || 0.5_f32,
            opacity,
        );
        set(
            &mut style,
            Some(&mut b),
            Fields::of(&[Field::Rotate]),
            || 45.0_f32,
            rotate,
        );
        set(&mut style, Some(&mut b), Fields::of(&[Field::Rotate]), 90.0_f32, rotate);
        let s = resolved(&style, &b);
        assert!((s.opacity - 0.5).abs() < f32::EPSILON);
        assert!(
            (s.transform.rotate - 90.0).abs() < f32::EPSILON,
            "the later fixed write owns rotate"
        );
        assert_eq!(
            b.ops().map(|o| o.len()),
            Some(1),
            "the binding it covered went, and with it what the fixed write replayed over"
        );
    }

    /// Whether a fixed write replays is decided by what is left once the
    /// bindings it covers are dropped: here the one it overlapped goes, so
    /// nothing is left that it touches and nothing of it is kept. A clone
    /// that shared the writes keeps them.
    #[test]
    fn a_fixed_write_checks_overlap_after_dropping_what_it_covers() {
        let (mut style, mut b) = (Style::default(), Bindings::default());
        let opacity_fields = Fields::of(&[Field::Opacity]);
        set(&mut style, Some(&mut b), opacity_fields, || 0.5_f32, opacity);
        set(
            &mut style,
            Some(&mut b),
            Fields::of(&[Field::Rotate]),
            || 45.0_f32,
            rotate,
        );
        let shared = b.clone();
        set(&mut style, Some(&mut b), opacity_fields, 0.9_f32, opacity);
        assert_eq!(b.ops().map(|o| o.len()), Some(1), "the rotate binding alone");
        assert_eq!(shared.ops().map(|o| o.len()), Some(2), "the clone keeps its writes");
        let s = resolved(&style, &b);
        assert!((s.opacity - 0.9).abs() < f32::EPSILON);
        assert!((s.transform.rotate - 45.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_fixed_write_after_a_restyle_replays_after_it() {
        let (mut style, mut b) = (Style::default(), Bindings::default());
        set(
            &mut style,
            Some(&mut b),
            Fields::of(&[Field::Opacity]),
            || 0.5_f32,
            opacity,
        );
        assert!(b.restyle(std::rc::Rc::new(|mut s: Style| {
            s.opacity = 0.3;
            s
        })));
        set(
            &mut style,
            Some(&mut b),
            Fields::of(&[Field::Opacity]),
            0.9_f32,
            opacity,
        );
        let s = resolved(&style, &b);
        assert!(
            (s.opacity - 0.9).abs() < f32::EPSILON,
            "written after the parent's restyle, the fixed value is the last word: {}",
            s.opacity
        );
        assert_eq!(b.ops().map(|o| o.len()), Some(2), "the restyle and the fixed write");
    }

    #[test]
    fn a_write_of_some_of_a_bindings_fields_replays_over_it() {
        use crate::styled::Styled;
        let left = std::rc::Rc::new(std::cell::Cell::new(4.0_f32));
        let l = std::rc::Rc::clone(&left);
        // Padding bound, then its sides fixed: the binding stays for the
        // top and bottom, the fixed sides replay over it.
        let mut d = crate::div().padding(move || l.get()).padding_x(10.0);
        let (style, b) = d.style_and_bindings();
        let b = b.expect("a node keeps bindings");
        assert_eq!(b.ops().map(|o| o.len()), Some(2));
        let s = resolved(style, b);
        assert!((s.padding.top - 4.0).abs() < f32::EPSILON);
        assert!((s.padding.left - 10.0).abs() < f32::EPSILON);
        assert!((s.padding.right - 10.0).abs() < f32::EPSILON);
        left.set(6.0);
        let s = resolved(style, b);
        assert!((s.padding.bottom - 6.0).abs() < f32::EPSILON, "the binding runs again");
        assert!(
            (s.padding.left - 10.0).abs() < f32::EPSILON,
            "and the fixed sides stand"
        );
    }

    #[test]
    fn shape_setters_own_the_corners_they_write() {
        use crate::shape::Shape;
        use crate::style::Corners;
        use crate::styled::Styled;
        // Two corners bound, then all four fixed: the fixed radius owns them.
        let mut d = crate::div().radius_top(move || 4.0).radius(8.0);
        let (style, b) = d.style_and_bindings();
        let b = b.expect("a node keeps bindings");
        assert!(b.is_empty(), "the binding it covered went: nothing replays");
        assert_eq!(resolved(style, b).shape, Shape::Rounded(Corners::all(8.0)));
        // The shape bound, then two corners fixed: both replay, in order.
        let mut d = crate::div()
            .shape(move || Shape::Rounded(Corners::all(2.0)))
            .radius_top(6.0);
        let (style, b) = d.style_and_bindings();
        let b = b.expect("a node keeps bindings");
        assert_eq!(b.ops().map(|o| o.len()), Some(2));
        let r = resolved(style, b).shape.radii();
        assert!((r.top_left - 6.0).abs() < f32::EPSILON && (r.top_right - 6.0).abs() < f32::EPSILON);
        assert!((r.bottom_left - 2.0).abs() < f32::EPSILON && (r.bottom_right - 2.0).abs() < f32::EPSILON);
    }
}
