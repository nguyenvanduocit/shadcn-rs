//! What a leaf of the layout tree measures: a paragraph, a text input, an
//! image (ADR-0006's measuring rules), with the [`TextSystem`] of the thread
//! that lays it out.

use std::sync::{Arc, Mutex, OnceLock};

use taffy::{AvailableSpace, Baselines, Size};

use super::engine::{InlineBox, Measure, MeasureReads, Measured, Worker};
use crate::style::{ResolvedText, TextAlign};
use crate::text::{InlineSlot, Paragraph, Run, TextMetrics, TextSystem};

/// What a leaf is measured from; equal leaves measure alike, so a leaf that
/// compares equal to last frame's keeps its cached layout. Made through
/// [`Leaf::measuring`], it holds nothing that only paints (a colour, an
/// underline, a run's background): a hover that recolours text lays out
/// nothing again.
#[derive(Clone, Debug, PartialEq)]
pub enum Leaf {
    /// Measure a paragraph using its shaped runs and inline objects.
    Text {
        /// Round an intrinsic shaped width up in logical pixels.
        width_rounds_up: bool,
        /// Shared with the frame node that shows it.
        content: std::sync::Arc<str>,
        /// Resolved font and paragraph settings used for measurement.
        text: ResolvedText,
        /// Paint taken out ([`Leaf::measuring_run`]); shared with the
        /// last leaf while they compare equal.
        runs: std::sync::Arc<[Run]>,
        /// The [`crate::text::OBJECT`]s its atomic inlines stand on, in
        /// order: one to each of the layout node's children, and one to
        /// each inline that took no space, which stays empty.
        objects: Vec<Object>,
    },
    /// Size a replaced image from its intrinsic dimensions and constrained axes.
    Image(ImageMeasure),
    /// Measure the current display text of an editable field.
    Input {
        /// What it shows, shared with its frame node
        /// ([`crate::edit::Shown`]): it measures again only when that
        /// changes, not as its caret moves.
        content: std::sync::Arc<str>,
        /// Resolved font and paragraph settings used for measurement.
        text: ResolvedText,
        /// Whether input can occupy multiple lines.
        multiline: bool,
    },
}

impl Leaf {
    /// This leaf with what only paints taken out.
    #[must_use]
    pub fn measuring(self) -> Self {
        let shape = ResolvedText::shape;
        match self {
            Self::Text {
                width_rounds_up,
                content,
                text,
                runs,
                objects,
            } => Self::Text {
                width_rounds_up,
                content,
                objects,
                text: shape(text),
                // Most come with paint already out, and stay shared.
                runs: if runs.iter().all(|r| *r == Self::measuring_run(r)) {
                    runs
                } else {
                    runs.iter().map(Self::measuring_run).collect()
                },
            },
            Self::Input {
                content,
                text,
                multiline,
            } => Self::Input {
                content,
                text: shape(text),
                multiline,
            },
            image @ Self::Image(_) => image,
        }
    }
}

impl Leaf {
    /// `a` and `b` measure alike but for their inline objects, which
    /// `lay_objects` sets once the paragraph's children are patched.
    #[must_use]
    pub fn same_but_objects(a: Option<&Self>, b: Option<&Self>) -> bool {
        match (a, b) {
            (
                Some(Self::Text {
                    width_rounds_up: w0,
                    content: c0,
                    text: t0,
                    runs: r0,
                    ..
                }),
                Some(Self::Text {
                    width_rounds_up: w1,
                    content: c1,
                    text: t1,
                    runs: r1,
                    ..
                }),
            ) => w0 == w1 && c0 == c1 && t0 == t1 && r0 == r1,
            (
                Some(Self::Input {
                    content: c0,
                    text: t0,
                    multiline: m0,
                }),
                Some(Self::Input {
                    content: c1,
                    text: t1,
                    multiline: m1,
                }),
            ) => crate::edit::same_text(c0, c1) && t0 == t1 && m0 == m1,
            (a, b) => a == b,
        }
    }

    /// `run` with what only paints taken out: its top and bottom padding
    /// too, which grow its background and not its line (CSS pads a
    /// non-replaced inline box so, CSS 2.1 §10.8.1).
    #[must_use]
    pub fn measuring_run(run: &Run) -> Run {
        Run {
            text: ResolvedText::shape(run.text.clone()),
            background: None,
            radius: 0.0,
            padding: crate::style::Edges {
                top: 0.0,
                bottom: 0.0,
                ..run.padding
            },
            range: run.range.clone(),
        }
    }
}

/// The place of an atomic inline in a paragraph's content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Object {
    /// The byte offset of its [`crate::text::OBJECT`].
    pub(crate) at: usize,
    /// It took space: it is the next of the layout node's children.
    pub(crate) laid: bool,
}

/// Names a child's box in a paragraph's lines: the child's index; an
/// inline that took no space has this bit set over its place among them.
const EMPTY_OBJECT: u64 = 1 << 62;

/// The boxes of `objects` in their paragraph, `boxes` (one to a child) the
/// children's, each named by its child's index.
pub fn slots<'a>(objects: &'a [Object], boxes: &'a [InlineBox]) -> impl Iterator<Item = InlineSlot> + 'a {
    let mut child = 0_usize;
    objects.iter().enumerate().map(move |(j, o)| {
        if o.laid {
            let b = boxes.get(child).copied().unwrap_or_default();
            let id = u64::try_from(child).unwrap_or(0);
            child = child.saturating_add(1);
            InlineSlot {
                at: o.at,
                width: b.width,
                height: b.height,
                baseline: b.baseline,
                id,
            }
        } else {
            InlineSlot {
                at: o.at,
                width: 0.0,
                height: 0.0,
                baseline: None,
                id: EMPTY_OBJECT | u64::try_from(j).unwrap_or(0),
            }
        }
    })
}

gui_api! {
    internal
    /// What an image's box is sized from: its natural size, and which of its
    /// sides its style sets.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct ImageMeasure {
        /// Intrinsic width and height used when resolving the image's aspect ratio.
        pub natural: (f32, f32),
        /// The style sets its width, height: a definite space on that axis is
        /// that side's size.
        pub sized: (bool, bool),
    }
}

impl ImageMeasure {
    /// The content size: a side its style or the layout sets, the other kept
    /// to the natural ratio, as CSS sizes a replaced element.
    fn size(&self, known: Size<Option<f32>>, available: Size<AvailableSpace>) -> (f32, f32) {
        let set = |known: Option<f32>, sized: bool, space: AvailableSpace| {
            known.or(match space {
                AvailableSpace::Definite(v) if sized => Some(v),
                _ => None,
            })
        };
        let ratio = super::engine::Ratio::natural(self.natural.0, self.natural.1);
        match (
            set(known.width, self.sized.0, available.width),
            set(known.height, self.sized.1, available.height),
        ) {
            (Some(w), Some(h)) => (w, h),
            (Some(w), None) => (w, ratio.height(w)),
            (None, Some(h)) => (ratio.width(h), h),
            (None, None) => self.natural,
        }
    }
}

/// Width of an `<input>` that sets none, in ems of its font size.
pub(crate) const INPUT_WIDTH_EMS: f32 = 166.0 / 14.0;

/// The width a text input's content is measured in: a textarea wraps to
/// nothing at its min-content width.
fn width_constraint(known: Option<f32>, available: AvailableSpace) -> Option<f32> {
    known.or(match available {
        AvailableSpace::Definite(w) => Some(w),
        AvailableSpace::MinContent => Some(0.0),
        AvailableSpace::MaxContent => None,
    })
}

/// The width text is laid out in, given its box's content width: none for
/// one unbroken left-aligned line, else the box (to wrap, cut or align in).
pub(crate) fn wrap_width(text: &ResolvedText, content_width: f32) -> Option<f32> {
    if text.nowrap && !text.truncate && text.physical_align() == TextAlign::Left {
        None
    } else {
        Some(content_width)
    }
}

impl Measure for Leaf {
    type Cx = TextSystem;

    fn reads(&self) -> MeasureReads {
        match self {
            // Lines break in the width given; the height is what they take.
            // A known width and a definite available one are the same
            // width to it, and it reads no height (`measure` below).
            Self::Text { .. } | Self::Input { multiline: true, .. } => MeasureReads::TEXT,
            // Its one line is centred ([`super::input_text`]).
            Self::Input { multiline: false, .. } => MeasureReads {
                baseline_reads_height: true,
                centred: true,
                ..MeasureReads::TEXT
            },
            // A definite height sizes an image whose style sets its height,
            // and its width follows from its height by its ratio.
            Self::Image(image) => MeasureReads {
                available_height: image.sized.1,
                width_reads_height: true,
                baseline_reads_height: false,
                centred: false,
                width_alone: false,
            },
        }
    }

    fn replaced(&self) -> bool {
        matches!(self, Self::Image(_))
    }

    /// Not a multi-line field: it is sized by its text, and Chrome does not
    /// compress a `field-sizing: content` textarea.
    fn percent_width_compresses(&self) -> bool {
        matches!(self, Self::Input { multiline: false, .. })
    }

    fn reads_known_width(&self) -> bool {
        matches!(
            self,
            Self::Text {
                width_rounds_up: true,
                ..
            }
        )
    }

    fn place_inline(&self, text: &mut TextSystem, width: f32, boxes: &[InlineBox]) -> Vec<(taffy::Point<f32>, bool)> {
        self.placed(text, width, boxes)
    }

    fn measure(&self, text: &mut TextSystem, known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Measured {
        self.measure_inline(text, known, available, &[])
    }

    /// A text leaf's max-content and min-content answers from one
    /// paragraph: the wrapped min-content answer needs the unwrapped
    /// width, which is the max-content answer's own.
    fn measure_pair(
        &self,
        text: &mut TextSystem,
        known: Size<Option<f32>>,
        max: Size<AvailableSpace>,
        min: Size<AvailableSpace>,
    ) -> ([Measured; 2], u64) {
        let twice = |text: &mut TextSystem| ([self.measure(text, known, max), self.measure(text, known, min)], 2);
        let Self::Text {
            content,
            text: t,
            runs,
            objects,
            width_rounds_up,
        } = self
        else {
            return twice(text);
        };
        if known.width.is_some() || max.width != AvailableSpace::MaxContent || min.width != AvailableSpace::MinContent {
            return twice(text);
        }
        let boxes: Vec<InlineSlot> = slots(objects, &[]).collect();
        let p = Paragraph {
            content,
            runs,
            boxes: &boxes,
        };
        // As `measure_inline` with no width: one line, as wide as it is.
        let free = text.metrics(p, t, None);
        let intrinsic = |width: f32| if *width_rounds_up { width.ceil() } else { width };
        let at_max = measured(intrinsic(free.width), free.height, free);
        // As `measure_inline` at the min-content width.
        let given = text.min_content(p, t);
        let m = text.metrics(p, t, wrap_width(t, given));
        let w = if m.height > t.line_height && !t.nowrap && free.width > given {
            given
        } else {
            intrinsic(m.width)
        };
        ([at_max, measured(w, m.height, m)], 1)
    }

    fn measure_inline(
        &self,
        text: &mut TextSystem,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
        boxes: &[InlineBox],
    ) -> Measured {
        match self {
            Self::Text {
                content,
                text: t,
                runs,
                objects,
                width_rounds_up,
            } => {
                let boxes: Vec<InlineSlot> = slots(objects, boxes).collect();
                let p = Paragraph {
                    content,
                    runs,
                    boxes: &boxes,
                };
                // The min-content width is the widest piece no line breaks.
                let width = match (known.width, available.width) {
                    (Some(w), _) | (None, AvailableSpace::Definite(w)) => Some(w),
                    (None, AvailableSpace::MinContent) => Some(text.min_content(p, t)),
                    (None, AvailableSpace::MaxContent) => None,
                };
                let m = text.metrics(p, t, width.and_then(|w| wrap_width(t, w)));
                let intrinsic = if *width_rounds_up && known.width.is_none() {
                    m.width.ceil()
                } else {
                    m.width
                };
                // Text wrapped because it did not fit takes all the width it
                // was given, as a CSS block does, not just its longest line.
                let w = match width {
                    Some(given) if m.height > t.line_height && !t.nowrap => {
                        let (free, _) = text.measure(p, t, None);
                        if free > given { given } else { intrinsic }
                    }
                    _ => intrinsic,
                };
                measured(w, m.height, m)
            }
            Self::Image(image) => {
                let (width, height) = image.size(known, available);
                Measured::size(Size { width, height })
            }
            Self::Input {
                content,
                text: t,
                multiline,
            } => {
                if *multiline {
                    let content: &str = content;
                    let m = text.metrics(content, t, width_constraint(known.width, available.width));
                    // An empty field still has a line, and its baseline.
                    let lines = if content.is_empty() {
                        text.metrics(" ", t, None)
                    } else {
                        m
                    };
                    measured(m.width, m.height.max(t.line_height), lines)
                } else {
                    // A browser `<input>` is `size=20` wide: 171px of content
                    // for Inter at 14px, measured in Chrome (NumberFieldDemo: 168 = 166 + border).
                    // Its one line has its primary font's baseline whatever
                    // it holds.
                    let t = &text.sized_input_line(t);
                    let m = text.metrics(" ", t, None);
                    let one = TextMetrics {
                        last_baseline: m.first_baseline,
                        ..m
                    };
                    measured(t.size * INPUT_WIDTH_EMS, t.line_height, one)
                }
            }
        }
    }
}

impl Leaf {
    /// Where a paragraph's children sit in a content box `width` wide, and
    /// whether each shows (a clamp or a cut hides it).
    fn placed(&self, text: &mut TextSystem, width: f32, boxes: &[InlineBox]) -> Vec<(taffy::Point<f32>, bool)> {
        let mut at = vec![(taffy::Point::ZERO, true); boxes.len()];
        let Self::Text {
            content,
            text: t,
            runs,
            objects,
            ..
        } = self
        else {
            return at;
        };
        let slots: Vec<InlineSlot> = slots(objects, boxes).collect();
        let p = Paragraph {
            content,
            runs,
            boxes: &slots,
        };
        for b in text.placed_inline_boxes(p, t, wrap_width(t, width)) {
            if let Some(place) = usize::try_from(b.id).ok().and_then(|i| at.get_mut(i)) {
                *place = (
                    taffy::Point {
                        x: b.bounds.x,
                        y: b.bounds.y,
                    },
                    b.shown,
                );
            }
        }
        at
    }
}

/// A text leaf's answer: its size, and the baselines of its lines.
fn measured(width: f32, height: f32, lines: TextMetrics) -> Measured {
    Measured {
        size: Size { width, height },
        baselines: Baselines {
            first: lines.first_baseline,
            last: lines.last_baseline,
        },
    }
}

/// End a layout pass that `text` paints: the pool threads hand what they
/// shaped to it (D491), so paint draws each piece as layout measured it
/// and shapes none again, and the pool holds none past the pass while it
/// idles. Each pass that handed the pool jobs clears after them itself,
/// whatever another thread's pass (the pool is shared) did meanwhile: no
/// flag passes share decides it. A pass that handed it none (one that
/// changed only what paints) touches nothing. A pass that failed hands
/// them over too: a piece is what its text and style shape, whatever the
/// pass that asked for it did.
pub(crate) fn end_pass(text: &mut TextSystem) {
    if super::engine::take_dispatched()
        && let Some(workers) = WARM.get()
    {
        for worker in workers {
            let mut idle = worker.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            idle.generation = idle.generation.wrapping_add(1);
            let handed = idle.text.as_deref_mut().map(TextSystem::hand_over);
            drop(idle);
            if let Some((shaped, retired)) = handed {
                text.adopt(shaped);
                drop(retired);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn dispatched_cache_cleanup_allocates_nothing_on_the_ui_thread() {
    // The pool is the process's: a test running beside this one may leave
    // its threads pieces this pass then adopts, which is the one thing the
    // UI thread allocates for (D491). An attempt that adopted some is tried
    // again.
    let attempt = || {
        let mut chunks = [(); 4];
        super::engine::plan_parallel(&mut chunks, |_| {});
        let mut text = TextSystem::new();
        let ((), allocations) = crate::heap::allocations(|| end_pass(&mut text));
        (text.footprint(), allocations)
    };
    let tries: Vec<_> = (0..8).map(|_| attempt()).collect();
    assert!(
        tries
            .iter()
            .any(|&(adopted, allocations)| adopted == 0 && allocations == 0)
            && tries
                .iter()
                .all(|&(adopted, allocations)| adopted > 0 || allocations == 0),
        "the pool owns the cleanup storage; (adopted, allocations): {tries:?}"
    );
}

/// Pieces of text the pool threads' idle text systems hold shaped.
#[cfg(test)]
pub(crate) fn idle_footprint() -> usize {
    super::engine::pool()
        .broadcast(|_| IDLE.with(|slot| slot.lock().text.as_ref().map_or(0, |t| t.footprint())))
        .into_iter()
        .sum()
}

#[derive(Default)]
struct Idle {
    text: Option<Box<TextSystem>>,
    // A pass cleared the slot while another window's job was using it.
    generation: u64,
}

#[derive(Default)]
struct WorkerSlot(Arc<Mutex<Idle>>);

impl crate::engine::FreshValue for WorkerSlot {}

impl WorkerSlot {
    fn lock(&self) -> std::sync::MutexGuard<'_, Idle> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

crate::engine::engine_local! {
    [Fresh] static IDLE: WorkerSlot = WorkerSlot::default();
}

/// Registered once when the layout pool is created.
/// A pass can release idle shapes without allocating a broadcast and its
/// blocking latch on the UI thread.
static WARM: OnceLock<Vec<Arc<Mutex<Idle>>>> = OnceLock::new();

/// Give each pool thread its text system up front, so the pool's memory is
/// what it is from the first parallel pass, not grown as threads join in.
pub(super) fn register_workers(pool: &rayon::ThreadPool) {
    WARM.get_or_init(|| {
        let parallel = pool.current_num_threads() > 1;
        pool.broadcast(|_| {
            IDLE.with(|slot| {
                let mut idle = slot.lock();
                if parallel {
                    idle.text.get_or_insert_with(Box::default);
                }
                Arc::clone(&slot.0)
            })
        })
    });
}

impl Worker for TextSystem {
    fn take_work(&mut self) -> u64 {
        self.take_shaped()
    }

    fn with_worker<R>(f: impl FnOnce(&mut Self) -> R) -> R {
        let (mut text, generation) = take_worker_text();
        let out = f(&mut text);
        return_worker_text(text, generation);
        out
    }
}

fn take_worker_text() -> (Box<TextSystem>, u64) {
    let (text, generation) = IDLE.with(|slot| {
        let mut idle = slot.lock();
        (idle.text.take(), idle.generation)
    });
    (text.unwrap_or_default(), generation)
}

fn return_worker_text(mut text: Box<TextSystem>, generation: u64) {
    IDLE.with(|slot| {
        // Keep one context per thread even if a nested job borrowed a second.
        let mut idle = slot.lock();
        if idle.text.is_none() {
            let retired = (idle.generation != generation).then(|| text.forget_shaped());
            idle.text = Some(text);
            drop(idle);
            drop(retired);
        }
    });
}
