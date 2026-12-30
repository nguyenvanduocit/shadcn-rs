//! Text (ADR-0019): shaped and broken into lines by Parley, fonts found and
//! fallen back between by fontique, glyphs rasterized by `gui` itself
//! (`fonts`, `raster`) with Chrome's parameters for the OS ([`gamma`],
//! [`settings`]). Inter (sans, variable in `opsz` and `wght`) and Geist Mono
//! are embedded so text looks the same on every machine.
//!
//! A [`Paragraph`] is one string laid out as a whole; its [`Run`]s give byte
//! ranges of it a style of their own (CSS inline elements: a link, a `<code>`,
//! a highlighted token), shaped together so they wrap as one paragraph
//! (ADR-0001). The text is split at hard line breaks into pieces, each
//! shaped once and cached by its content and resolved styles, never by the
//! width it is broken at: a new width only breaks lines again, and a
//! keystroke in a long text reshapes the one piece it changed.

mod access;
pub(crate) mod band;
mod case;
use case::DisplayText;
pub(crate) mod cells;
mod color_glyph;
mod colors;
mod fonts;
pub mod gamma;
pub(crate) mod handle;
mod handover;
mod ink;
mod ranges;
mod raster;
pub mod settings;
pub(crate) mod unit;

use crate::hash::Map;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

use parley::{
    Affinity, Alignment, AlignmentOptions, BaseDirection, BoundingBox, BreakLines, BreakReason, BreakerState,
    Cursor as ParleyCursor, FontFamily as ParleyFamily, FontFeature, FontStyle, FontVariation, FontWeight, InlineBox,
    InlineBoxKind, Layout, LineHeight, LineMetrics, OverflowWrap, PositionedLayoutItem, Selection, StyleProperty,
    VerticalAlign, YieldData,
};

pub use self::access::TextRun;
pub(crate) use self::access::{MarkedRun, mark_runs, mark_style};
pub(crate) use self::colors::Shades;
pub use self::colors::{ColorRun, LineColors};
pub(crate) use self::fonts::CURVE_EM;
pub use self::fonts::GlyphKey;
pub use self::fonts::{Coverage, FontError, GlyphContent, Glyphs, register_fallback_font, register_font};
use self::fonts::{Fonts, InkKey};
pub(crate) use self::fonts::{MONO, SANS};
use self::gamma::{GammaParams, MaskGamma};
pub use self::ranges::TextRef;
pub use self::ranges::{LineBox, RangeRect};
pub(crate) use self::ranges::{MarkAttribute, MarkFragment, PlacedMarks, RangeGeometry, TextMount};
#[cfg(test)]
pub(crate) use self::ranges::{range_rects_agree_with_text_runs, take_mark_boxes};
use self::settings::TextSettings;
use self::unit::Place;
use crate::color::Color;
use crate::convert::{f32_to_i32, f32_to_u32, i32_to_f32};
use crate::geometry::Bounds;
use crate::scene::Item;
use crate::style::{
    ContentStyle, DecorationStyle, Direction, Edges, FontFamily, GenericFamily, ResolvedText, TextAlign,
    TextDecoration, TextDecorations, WrapStyle,
};

/// Subdivisions of a pixel lengths are kept in (Blink's `LayoutUnit`).
pub(crate) const LAYOUT_UNITS: f32 = 64.0;

/// What CSS draws where text overflows its line (`text-overflow: ellipsis`).
const ELLIPSIS: &str = "\u{2026}";

/// What is shaped to read a font's metrics.
const PROBE: &str = "x";

/// How far past its box, in ems, the prefix a truncated line shapes reaches
/// ([`TextSystem::truncated_prefix`]): many characters beyond any glyph a
/// kept one shapes with.
const PREFIX_REACH_EM: f32 = 16.0;

/// The shortest prefix a truncated line shapes, in bytes; longer ones are
/// this doubled ([`TextSystem::truncated_prefix`]).
const PREFIX_MIN: usize = 256;

/// Whether laying a paragraph out shapes what a truncation hides
/// ([`TextSystem::lay_out_into`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hidden {
    /// Only what shows, and enough past it to shape it as the whole does.
    Unshaped,
    /// All of it.
    Shaped,
}

/// U+FFFC OBJECT REPLACEMENT CHARACTER: the text an inline box stands on.
pub const OBJECT: char = '\u{FFFC}';

gui_api! {
    internal
    /// Bytes of a paragraph in an inline style of their own (`<a>`, `<code>`,
    /// `<strong>`, a Shiki token).
    #[derive(Clone, Debug, PartialEq)]
    pub struct Run {
        /// The bytes of the paragraph's content this run covers.
        pub range: Range<usize>,
        /// The paragraph's text style with the run's own applied on top
        /// ([`Run::style_in`]). Its line height is not used: a run takes the
        /// paragraph's lines. Its `underline` and `line_through` are only what
        /// the run itself declares: the paragraph's are drawn under every run
        /// anyway (CSS's propagation, which a run cannot undo).
        pub text: ResolvedText,
        /// Painted behind the run's glyphs, over the font's height.
        pub background: Option<Color>,
        /// Corner radius of that background.
        pub radius: f32,
        /// Left and right add space in the line before and after the run; top
        /// and bottom only grow its background, as CSS pads an inline box.
        pub padding: Edges<f32>,
    }
}

impl Run {
    /// The style of a run whose own content style is `own` in a paragraph
    /// styled `paragraph`: the paragraph's with what `own` sets in place,
    /// but with only the decorations `own` declares. CSS draws a
    /// decoration for the box that declares it, over everything inside
    /// it, by that box's font and colour (Blink's decorating box):
    /// [`TextSystem::draw`] draws the paragraph's under every run, so a
    /// run's `underline(false)` leaves it, and a run that declares one
    /// draws its own besides, by its own font, over itself.
    #[must_use]
    pub fn style_in(paragraph: &ResolvedText, own: &ContentStyle) -> ResolvedText {
        // Provided to it without the paragraph's boxes, its chain is its
        // own box alone: found while the run holds it, never the
        // paragraph's chain with its box on top, made and let go.
        paragraph.clone().undecorated().provide(own)
    }
}

gui_api! {
    internal
    /// Where an inline box ([`InlineSlot`]) sits, relative to the text box,
    /// and whether it shows: a line clamp or an ellipsis can hide it.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct PlacedBox {
        /// Identity supplied in the matching inline slot.
        pub id: u64,
        /// Positioned rectangle relative to the text box.
        pub bounds: Bounds,
        /// Whether the box remains visible after wrapping, ellipsis and clamping.
        pub shown: bool,
    }
}

gui_api! {
    internal
    /// A box laid out in a line as a glyph is (an icon, a chip, a button): it
    /// takes its width in the line, wraps with the words around it, and sits
    /// on the baseline by its own (CSS `vertical-align: baseline` of an atomic
    /// inline), the line growing to hold it.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct InlineSlot {
        /// The byte offset in the content of the [`OBJECT`] character it
        /// stands on (one box to each); a box anywhere else is not placed.
        pub at: usize,
        /// Advance occupied by this atomic inline in the line.
        pub width: f32,
        /// Vertical extent contributed by this inline.
        pub height: f32,
        /// Its baseline below its top; none puts its bottom edge on the line's
        /// baseline (an `inline-block` with no line box in it).
        pub baseline: Option<f32>,
        /// Names it in [`TextSystem::placed_inline_boxes`].
        pub id: u64,
    }
}

/// `content` as a reader or a copy has it: without the [`OBJECT`]s its
/// atomic inlines stand on (each is a node of its own).
#[must_use]
pub fn readable(content: &str) -> std::borrow::Cow<'_, str> {
    if content.contains(OBJECT) {
        std::borrow::Cow::Owned(content.replace(OBJECT, ""))
    } else {
        std::borrow::Cow::Borrowed(content)
    }
}

gui_api! {
    internal
    /// What text shapes and draws: `content`, with `runs` (sorted, not
    /// overlapping, on char boundaries) styled on their own, and `boxes` (sorted
    /// by offset) placed in its lines; the rest takes the paragraph's style.
    #[derive(Clone, Copy, Debug)]
    pub struct Paragraph<'a> {
        /// UTF-8 text to shape as a paragraph.
        pub content: &'a str,
        /// Style runs over byte ranges of the paragraph.
        pub runs: &'a [Run],
        /// Atomic inlines placed at object replacement characters.
        pub boxes: &'a [InlineSlot],
    }
}

impl<'a> Paragraph<'a> {
    /// Describe a paragraph with styled runs and no atomic inlines.
    #[must_use]
    pub fn new(content: &'a str, runs: &'a [Run]) -> Self {
        Self {
            content,
            runs,
            boxes: &[],
        }
    }
}

impl<'a> From<&'a str> for Paragraph<'a> {
    fn from(content: &'a str) -> Self {
        Self::new(content, &[])
    }
}

impl<'a> From<&'a String> for Paragraph<'a> {
    fn from(content: &'a String) -> Self {
        Self::from(content.as_str())
    }
}

gui_api! {
    internal
    /// Where a caret sits: its top-left and height, relative to the text box.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Caret {
        /// Horizontal caret position relative to the text box.
        pub x: f32,
        /// Top of the caret relative to the text box.
        pub y: f32,
        /// Vertical extent of the caret in logical pixels.
        pub height: f32,
    }
}

impl Caret {
    /// Whether `(x, y)`, which it is the nearest caret to, is on a letter
    /// beside it, not in the room past a line's end or between lines.
    pub(crate) fn is_beside(&self, x: f32, y: f32) -> bool {
        (self.y..=self.y + self.height).contains(&y) && (x - self.x).abs() <= self.height
    }
}

/// A move of a caret through text, as the keys of a text field make it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// One grapheme cluster left or right on screen (the arrow keys), across
    /// a change of direction as the eye reads it.
    Left,
    /// Move one visual grapheme cluster to the right.
    Right,
    /// To the start of the word left of the caret, or past the end of the
    /// word right of it (Alt or Ctrl with an arrow).
    WordLeft,
    /// Move past the word to the right.
    WordRight,
    /// To the start or end of the caret's line as it wraps (Home, End,
    /// Cmd with an arrow on macOS).
    LineStart,
    /// Move to the end of the current wrapped line.
    LineEnd,
    /// A line up or down, keeping the caret's horizontal position.
    Up,
    /// Move down a line while preserving horizontal caret position.
    Down,
    /// Where Backspace deletes back to: the character before the caret, or
    /// the whole cluster for an emoji or a line break (as `PlainEditor`).
    DeleteBack,
    /// Where Delete deletes to: the whole cluster after the caret.
    DeleteForward,
    /// The start of the word before the caret (Alt/Ctrl + Backspace).
    DeleteWordBack,
    /// The end of the word after the caret (Alt/Ctrl + Delete).
    DeleteWordForward,
}

/// What of a text style changes how it is shaped (not its colour, its
/// decorations, its alignment or how it wraps).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct StyleKey {
    size: u32,
    line_height: u32,
    weight: u16,
    family: FontFamily,
    italic: bool,
    tracking: u32,
    tabular_nums: bool,
    /// The scale an input's line is sized at ([`crate::style::InputLine`]).
    input_scale: Option<u32>,
}

impl StyleKey {
    fn of(t: &ResolvedText, line_height: f32) -> Self {
        Self {
            size: t.size.to_bits(),
            line_height: line_height.to_bits(),
            weight: t.weight,
            family: t.family,
            italic: t.italic,
            tracking: t.tracking.to_bits(),
            tabular_nums: t.tabular_nums,
            input_scale: t.input_line.map(|l| l.scale.to_bits()),
        }
    }
}

/// A run within one piece of a paragraph: its bytes from the piece's start,
/// its style, its padding, and its index in the paragraph's runs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PieceRun {
    range: (usize, usize),
    style: StyleKey,
    padding: (u32, u32),
    /// Pads its start (left) or end (right) here: the run starts or ends in this piece.
    starts: bool,
    ends: bool,
    index: u32,
}

/// Everything but the content a piece is shaped from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ShapeKey {
    base: StyleKey,
    runs: Vec<PieceRun>,
    /// Each inline box: its offset, width, height, baseline (`u32::MAX`
    /// for none, which no finite baseline's bits are) and id.
    boxes: Vec<(usize, u32, u32, u32, u64)>,
    /// Bytes put before the text: a U+FFFC for a leading run's padding.
    lead: usize,
    rtl: bool,
    /// Shaped apart from the same text in a paragraph ([`Apart`]).
    apart: Apart,
}

/// Why a piece is shaped apart from the same text in its paragraph, to be
/// broken otherwise: each its own cache entry, so none breaks another's
/// lines again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Apart {
    /// Not: the paragraph's own piece.
    No,
    /// A clamped line, broken where its ellipsis leaves room, to find its
    /// last soft wrap opportunity that does (css-overflow-4 block-ellipsis).
    /// One text clamped at a few widths keeps each breaking ([`Broken`]).
    Probe,
    /// What a clamped line keeps, laid out as a line of its own (its
    /// bidi resolved, its runs' padding added, as if it were all there is).
    Kept,
}

/// The most pieces shaped apart ([`Apart`]) a [`TextSystem`] keeps.
const APART_MAX: usize = 512;

/// The most texts whose hidden lines a [`TextSystem`] keeps cut
/// ([`TextSystem::bound_hidden`]), unless its working set reads more.
const HIDDEN_MAX: usize = 16;

/// How a piece's lines are broken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Breaking {
    /// The width lines break at; none for one unbroken line per piece.
    width: Option<u32>,
    nowrap: bool,
    wrap_style: WrapStyle,
    align: TextAlign,
    /// The most lines broken (a clamp's, less those before the piece):
    /// what follows them is never broken, however many lines it would
    /// wrap into ([`TextSystem::lay_out_into`]). None: all of them.
    lines: Option<u32>,
}

impl Breaking {
    fn of(t: &ResolvedText, width: Option<f32>) -> Self {
        Self {
            width: width.map(f32::to_bits),
            nowrap: t.nowrap || t.truncate,
            wrap_style: t.wrap_style,
            align: t.physical_align(),
            lines: None,
        }
    }

    fn width(&self) -> Option<f32> {
        self.width.map(f32::from_bits)
    }

    /// One unbroken line, as an ellipsis is laid out whatever the
    /// paragraph it ends breaks by: one breaking for every paragraph, so
    /// paragraphs that break differently never break it again.
    const ONE_LINE: Self = Self {
        width: None,
        nowrap: true,
        wrap_style: WrapStyle::Auto,
        align: TextAlign::Left,
        lines: None,
    };
}

/// One shaped piece, kept across frames.
struct Shaped {
    content: String,
    key: ShapeKey,
    layout: Arc<Layout<u32>>,
    graphemes: std::sync::OnceLock<Arc<ranges::GraphemeCheckpoints>>,
    /// How its lines are broken now, and how far right they then sit.
    broken: Option<Breaking>,
    /// Its lines' boxes as so broken, by Blink's rules ([`rows`]).
    rows: Arc<Vec<Row>>,
    shift: f32,
    /// Where `pretty` and `balance` settled its lines, by how they were asked.
    settled: Vec<(Breaking, Fit)>,
    /// Each line's size and baseline under the last few breakings, so
    /// layout's probes at alternating widths measure without breaking
    /// the lines again.
    lines: Vec<(Breaking, Vec<LineSize>)>,
    /// Its min-content width.
    min: Option<f32>,
    used: u64,
    /// Where each of its inline boxes stands in its text, by id: a box is
    /// found at once, however many there are ([`box_range`]).
    boxes: Map<u64, usize>,
    /// Its lines as broken the last time or two before ([`Broken`]): a
    /// text drawn at a few widths (labels of one text in boxes of their
    /// own) swaps between them rather than breaking again.
    spare: Vec<Broken>,
    /// Where a truncation cut its line, by how it was asked
    /// ([`TextSystem::cut`]), with the padding it dropped ([`trim_of`]):
    /// measuring and drawing a truncated line walk its units once, not on
    /// every measure and every draw, whatever its length.
    cuts: Vec<KeptCut>,
}

/// A cut kept: how it was asked, the cut, and the padding it dropped.
type KeptCut = (CutKey, Option<Cut>, Vec<(usize, f32)>);

/// What a truncation's cut of a piece's line depends on besides the piece
/// (its text and style, so its ellipsis's style too): how its lines are
/// broken, which line, the box's width, the alignment, and whether text
/// follows the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CutKey {
    how: Breaking,
    piece: usize,
    line: usize,
    width: u32,
    align: TextAlign,
    more: bool,
}

/// A piece's lines as broken once, kept aside: its layout, rows and shift.
struct Broken {
    how: Breaking,
    layout: Arc<Layout<u32>>,
    rows: Arc<Vec<Row>>,
    shift: f32,
}

impl Broken {
    /// Swap with what `s` has now, broken as `s.broken` says.
    fn swap(&mut self, s: &mut Shaped) {
        std::mem::swap(&mut self.layout, &mut s.layout);
        std::mem::swap(&mut self.rows, &mut s.rows);
        std::mem::swap(&mut self.shift, &mut s.shift);
        let how = s.broken.replace(self.how);
        if let Some(how) = how {
            self.how = how;
        }
    }
}

/// How many breakings a piece keeps aside besides its own ([`Broken`]).
const SPARE: usize = 2;

/// One line of a piece as layout measures it: its width, its height, and
/// its baseline below its top.
#[derive(Clone, Copy, Debug)]
struct LineSize {
    width: f32,
    height: f32,
    baseline: f32,
}

/// The first and last of a paragraph's baselines seen so far.
#[derive(Clone, Copy, Debug, Default)]
struct Lines {
    first: Option<f32>,
    last: Option<f32>,
}

impl Lines {
    fn add(&mut self, baseline: f32) {
        self.first.get_or_insert(baseline);
        self.last = Some(baseline);
    }
}

gui_api! {
    internal
    /// What a paragraph takes ([`TextSystem::metrics`]): its width and height,
    /// and its first and last baselines below its top; none when it has no
    /// line box (no text and no inline box).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct TextMetrics {
        /// Width of the measured text in logical pixels.
        pub width: f32,
        /// Height occupied by the measured lines.
        pub height: f32,
        /// First baseline below the top of the text box, if present.
        pub first_baseline: Option<f32>,
        /// Last baseline below the top of the text box, if present.
        pub last_baseline: Option<f32>,
    }
}

impl TextMetrics {
    /// Its widest line (rounded up to a LayoutUnit), its lines' height (at
    /// least one line's), and its baselines.
    fn of(widest: f32, height: f32, t: &ResolvedText, baselines: Lines) -> Self {
        Self {
            width: (widest * LAYOUT_UNITS).ceil() / LAYOUT_UNITS,
            height: height.max(t.line_height),
            first_baseline: baselines.first,
            last_baseline: baselines.last,
        }
    }
}

/// A piece of a paragraph: bytes `start..end` of its content, its cache entry.
#[derive(Clone, Copy, Debug)]
struct Piece {
    start: usize,
    end: usize,
    hash: u64,
}

/// Fonts, shaped text and how glyphs are rasterized, kept across frames.
pub struct TextSystem {
    cases: case::CaseCache,
    fonts: Fonts,
    shaped: Map<u64, Shaped>,
    frame: u64,
    /// Pieces shaped since last asked ([`TextSystem::take_shaped`]).
    shapes: u64,
    settings: TextSettings,
    gamma: GammaParams,
    table: std::sync::Arc<MaskGamma>,
    /// Bumped whenever the settings change how glyphs rasterize.
    generation: u64,
    /// The generation the renderer's [`Glyphs`] was last sent.
    sent_generation: Option<u64>,
    /// The pieces drawn since last taken ([`TextSystem::take_drawn`]).
    drawn: Scratch<u64>,
    /// Scratch: the runs and inline boxes of the key a piece is looked up by.
    key_runs: Vec<PieceRun>,
    key_boxes: Vec<(usize, u32, u32, u32, u64)>,
    /// Parley resolves a family list as it is pushed into the builder.
    family_names: Scratch<parley::style::FontFamilyName<'static>>,
    /// Scratch [`TextSystem::draw`] works in.
    scratch: DrawScratch,
    /// Pieces kept shaped while a retained paint chunk shows them (ADR-0016),
    /// however long since a frame drew them; by how many chunks.
    pinned: Map<u64, u32>,
    /// Glyph origins round to whole pixels at 1x (ADR-0020: Chrome on
    /// Linux), the ellipsis's as the text's.
    whole_origins: bool,
    /// Scratch: a cut line's units ([`Units`]).
    units: Units,
    /// The padding of runs the last cut dropped that kept units hold, by
    /// the byte where each holding unit ends, sorted ([`trim_of`]): as
    /// many as there are, in room kept from cut to cut.
    trims: Vec<(usize, f32)>,
    /// Where clamps keep their last lines to, by line, room and end
    /// ([`TextSystem::kept_fit`]), and the frame each was last asked.
    fits: Map<u64, (usize, u64)>,
    /// Scratch: a clamped line's word boundaries, and the prefixes a clamp
    /// may keep of it ([`TextSystem::kept_fit`]).
    ends: Vec<usize>,
    prefixes: Vec<Prefix>,
    /// Lines broken, ever: a clamp breaks only those it shows.
    lines_broken: u64,
    /// Truncated or clamped lines cut by walking their units, ever: a
    /// truncated line measured and drawn again is cut once ([`Shaped::cuts`]).
    cuts_made: u64,
    /// Line starts `text-wrap: pretty` scored a line end against, ever
    /// ([`best_breaks`]): bounded by its window, whatever the text. A
    /// count only, kept across cold frames.
    scores_visited: u64,
    /// The lines clamps hide, never laid out, as a screen reader reads
    /// them ([`TextSystem::text_runs`]), by text: cut into characters and
    /// words once per text, whatever width it is laid out at; as many
    /// texts as the working set reads ([`TextSystem::bound_hidden`]).
    hidden_lines: Map<u64, access::HiddenLines>,
    /// Hidden lines cut into characters, ever.
    hidden_segmented: u64,
    /// Scratch: hidden lines' texts by which go first ([`TextSystem::bound_hidden`]).
    hidden_order: Vec<(u64, u64)>,
    /// Scratch: pieces shaped apart by which go first ([`TextSystem::bound_apart`]).
    apart_order: Vec<(u64, u64)>,
}

impl Default for TextSystem {
    fn default() -> Self {
        Self::new()
    }
}

/// A text system's caches, counts and scratch, set aside while a cold
/// frame lays text out with fresh ones ([`TextSystem::enter_cold`]): it
/// reads no cache and warms none for the live frames. The faces and
/// coordinate sets interned before it are shared (their ids name them
/// alike in both scenes); those it interns first are its own and go with
/// it, so it shifts no id live text gets ([`fonts::Fonts::forget_since`]).
#[cfg(debug_assertions)]
pub(crate) struct LiveCaches {
    cases: case::CaseCache,
    shaped: Map<u64, Shaped>,
    shapes: u64,
    drawn: Scratch<u64>,
    key_runs: Vec<PieceRun>,
    key_boxes: Vec<(usize, u32, u32, u32, u64)>,
    family_names: Scratch<parley::style::FontFamilyName<'static>>,
    scratch: DrawScratch,
    pinned: Map<u64, u32>,
    units: Units,
    trims: Vec<(usize, f32)>,
    fits: Map<u64, (usize, u64)>,
    ends: Vec<usize>,
    prefixes: Vec<Prefix>,
    lines_broken: u64,
    cuts_made: u64,
    hidden_lines: Map<u64, access::HiddenLines>,
    hidden_segmented: u64,
    hidden_order: Vec<(u64, u64)>,
    apart_order: Vec<(u64, u64)>,
    ink: fonts::InkCache,
    interned: fonts::Interned,
}

#[cfg(debug_assertions)]
impl TextSystem {
    /// Lay text out from fresh caches until [`Self::exit_cold`]: the
    /// live ones, set aside.
    pub(crate) fn enter_cold(&mut self) -> LiveCaches {
        LiveCaches {
            cases: std::mem::take(&mut self.cases),
            shaped: std::mem::take(&mut self.shaped),
            shapes: std::mem::take(&mut self.shapes),
            drawn: std::mem::take(&mut self.drawn),
            key_runs: std::mem::take(&mut self.key_runs),
            key_boxes: std::mem::take(&mut self.key_boxes),
            family_names: std::mem::take(&mut self.family_names),
            scratch: std::mem::take(&mut self.scratch),
            pinned: std::mem::take(&mut self.pinned),
            units: std::mem::take(&mut self.units),
            trims: std::mem::take(&mut self.trims),
            fits: std::mem::take(&mut self.fits),
            ends: std::mem::take(&mut self.ends),
            prefixes: std::mem::take(&mut self.prefixes),
            lines_broken: std::mem::take(&mut self.lines_broken),
            cuts_made: std::mem::take(&mut self.cuts_made),
            hidden_lines: std::mem::take(&mut self.hidden_lines),
            hidden_segmented: std::mem::take(&mut self.hidden_segmented),
            hidden_order: std::mem::take(&mut self.hidden_order),
            apart_order: std::mem::take(&mut self.apart_order),
            ink: self.fonts.swap_ink(fonts::InkCache::default()),
            interned: self.fonts.interned(),
        }
    }

    /// The live caches back, the cold frame's dropped.
    pub(crate) fn exit_cold(&mut self, live: LiveCaches) {
        let LiveCaches {
            cases,
            shaped,
            shapes,
            drawn,
            key_runs,
            key_boxes,
            family_names,
            scratch,
            pinned,
            units,
            trims,
            fits,
            ends,
            prefixes,
            lines_broken,
            cuts_made,
            hidden_lines,
            hidden_segmented,
            hidden_order,
            apart_order,
            ink,
            interned,
        } = live;
        self.cases = cases;
        self.shaped = shaped;
        self.shapes = shapes;
        self.drawn = drawn;
        self.key_runs = key_runs;
        self.key_boxes = key_boxes;
        self.family_names = family_names;
        self.scratch = scratch;
        self.pinned = pinned;
        self.units = units;
        self.trims = trims;
        self.fits = fits;
        self.ends = ends;
        self.prefixes = prefixes;
        self.lines_broken = lines_broken;
        self.cuts_made = cuts_made;
        self.hidden_lines = hidden_lines;
        self.hidden_segmented = hidden_segmented;
        self.hidden_order = hidden_order;
        self.apart_order = apart_order;
        drop(self.fonts.swap_ink(ink));
        self.fonts.forget_since(interned);
    }
}

/// The gamma parameters Chrome uses on this OS, with the user's own where
/// the OS has them (Windows' ClearType tuner).
pub(crate) fn gamma_for(settings: &TextSettings) -> GammaParams {
    let mut params = if cfg!(target_os = "macos") {
        GammaParams::macos()
    } else if cfg!(windows) {
        GammaParams::windows()
    } else {
        GammaParams::linux()
    };
    if let Some(c) = settings.contrast {
        params.contrast = c;
    }
    if let Some(g) = settings.gamma {
        params.gamma = gamma::Gamma::Power(g);
    }
    params
}

/// Where the piece of `content` starting at `start` ends: its next `\n`, or
/// the content's end.
fn piece_end(content: &str, start: usize) -> usize {
    content
        .get(start..)
        .and_then(|s| s.find('\n'))
        .map_or(content.len(), |i| start.saturating_add(i))
}

/// How many lines a paragraph in style `t` shows: one when truncated, its
/// line clamp's, or all (none).
fn shown_lines(t: &ResolvedText) -> Option<usize> {
    if t.truncate {
        Some(1)
    } else {
        t.line_clamp.map(usize::from)
    }
}

fn hash_of(content: &str, key: &ShapeKey) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    content.hash(&mut h);
    key.hash(&mut h);
    h.finish()
}

/// The font stack of `family`: its named fonts, then its generic family as
/// Chrome resolves it, as CSS's `"Inter", sans-serif` and `"Geist Mono",
/// monospace` do; what none has falls back per script, then to the symbol
/// fonts (`fonts::SYMBOLS`). Chrome's `monospace` on macOS is Menlo (its default fixed font), where
/// fontique's is Courier, which lacks the symbols code shows (✓, ✗).
fn family<'a>(
    family: FontFamily,
    scratch: &'a mut Scratch<parley::style::FontFamilyName<'static>>,
) -> ParleyFamily<'a> {
    use parley::style::{FontFamilyName, GenericFamily as Generic};
    use std::borrow::Cow;
    let stack = scratch.reuse();
    stack.extend(family.names.iter().map(|n| FontFamilyName::Named(Cow::Borrowed(*n))));
    let generic = match family.generic {
        GenericFamily::SansSerif => Generic::SansSerif,
        GenericFamily::Serif => Generic::Serif,
        GenericFamily::Monospace => {
            if cfg!(target_os = "macos") {
                stack.push(FontFamilyName::Named(Cow::Borrowed("Menlo")));
            }
            Generic::Monospace
        }
        GenericFamily::SystemUi => Generic::SystemUi,
    };
    stack.push(FontFamilyName::Generic(generic));
    ParleyFamily::List(stack.as_slice().into())
}

/// Parley properties for a style: the font, its size (also its `opsz`, as
/// Chrome's `font-optical-sizing: auto` sets it), weight, slant, tracking,
/// `tnum`, the line height, and overflow wrapping (`break-word`).
fn properties(
    b: &mut parley::RangedBuilder<'_, u32>,
    stack: &mut Scratch<parley::style::FontFamilyName<'static>>,
    s: &StyleKey,
    brush: u32,
    range: Option<Range<usize>>,
) {
    let size = f32::from_bits(s.size);
    let variations = [FontVariation::new(parley::setting::Tag::new(b"opsz"), size)];
    let features = [FontFeature::new(parley::setting::Tag::new(b"tnum"), 1)];
    let mut push = |prop| match &range {
        Some(range) => b.push(prop, range.clone()),
        None => b.push_default(prop),
    };
    for prop in [
        StyleProperty::FontFamily(family(s.family, stack)),
        StyleProperty::FontSize(size),
        StyleProperty::FontWeight(FontWeight::new(f32::from(s.weight))),
        StyleProperty::FontStyle(if s.italic { FontStyle::Italic } else { FontStyle::Normal }),
        StyleProperty::LetterSpacing(f32::from_bits(s.tracking) * size),
        StyleProperty::LineHeight(LineHeight::Absolute(f32::from_bits(s.line_height))),
        StyleProperty::OverflowWrap(OverflowWrap::BreakWord),
        StyleProperty::FontVariations(parley::FontVariations::List(variations.as_slice().into())),
        StyleProperty::Brush(brush),
    ] {
        push(prop);
    }
    if s.tabular_nums {
        push(StyleProperty::FontFeatures(parley::FontFeatures::List(
            features.as_slice().into(),
        )));
    }
}

/// The inline box id of the padding at the start of run `index`.
fn padding_id(index: u32) -> u64 {
    u64::from(index) | 1 << 63
}

/// The run an inline box id names, when it is a run's padding.
fn padding_of(id: u64) -> Option<u32> {
    (id & 1 << 63 != 0).then(|| u32::try_from(id & !(1 << 63)).unwrap_or(0))
}

impl TextSystem {
    /// Create a text system with its own shaping and layout caches.
    #[must_use]
    pub fn new() -> Self {
        let settings = settings::read_with_override();
        let gamma = gamma_for(&settings);
        Self {
            fonts: Fonts::new(),
            shaped: Map::default(),
            cases: case::CaseCache::default(),
            frame: 0,
            shapes: 0,
            table: std::sync::Arc::new(MaskGamma::new(&gamma)),
            gamma,
            settings,
            generation: 0,
            sent_generation: None,
            drawn: Scratch::default(),
            key_runs: Vec::new(),
            key_boxes: Vec::new(),
            family_names: Scratch::default(),
            scratch: DrawScratch::default(),
            pinned: Map::default(),
            whole_origins: cfg!(all(unix, not(any(target_os = "macos", target_os = "ios")))),
            units: Units::default(),
            trims: Vec::new(),
            apart_order: Vec::new(),
            fits: Map::default(),
            ends: Vec::new(),
            prefixes: Vec::new(),
            lines_broken: 0,
            cuts_made: 0,
            scores_visited: 0,
            hidden_lines: Map::default(),
            hidden_segmented: 0,
            hidden_order: Vec::new(),
        }
    }

    /// Read the user's text settings again (the window regained focus); a
    /// change empties what renderers rasterized ([`Self::generation`]).
    pub fn reload_settings(&mut self) {
        self.apply_settings(settings::read_with_override());
    }

    pub(crate) fn apply_settings(&mut self, settings: TextSettings) {
        if settings != self.settings {
            self.gamma = gamma_for(&settings);
            self.table = std::sync::Arc::new(MaskGamma::new(&self.gamma));
            self.settings = settings;
            self.generation = self.generation.saturating_add(1);
        }
    }

    /// The settings glyphs rasterize with.
    #[must_use]
    pub fn settings(&self) -> &TextSettings {
        &self.settings
    }

    /// Changes each time the settings change how glyphs look.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The pieces of `p` (split after each `\n`) in style `t`, each shaped.
    fn pieces(&mut self, p: Paragraph<'_>, t: &ResolvedText) -> Vec<Piece> {
        let content = p.content;
        let mut pieces = Vec::new();
        let mut start = 0;
        loop {
            let end = piece_end(content, start);
            let hash = self.piece(p, t, start, end);
            pieces.push(Piece { start, end, hash });
            if end >= content.len() {
                break;
            }
            start = end.saturating_add(1);
        }
        pieces
    }

    /// Shape bytes `start..end` of `p` (no line break among them), or find
    /// them shaped: found, nothing is allocated (the key is built in
    /// scratch and compared in place).
    fn piece(&mut self, p: Paragraph<'_>, t: &ResolvedText, start: usize, end: usize) -> u64 {
        self.piece_as(p, t, start, end, Apart::No)
    }

    /// [`Self::piece`], or shaped `apart` from it ([`ShapeKey::apart`]).
    fn piece_as(&mut self, p: Paragraph<'_>, t: &ResolvedText, start: usize, end: usize, apart: Apart) -> u64 {
        let text = p.content.get(start..end).unwrap_or("");
        let base = StyleKey::of(t, t.line_height);
        let mut runs = std::mem::take(&mut self.key_runs);
        runs.clear();
        runs.extend(
            p.runs
                .iter()
                .enumerate()
                .filter(|(_, r)| {
                    r.range.start < end && r.range.end > start || (r.range.is_empty() && r.range.start == start)
                })
                .map(|(i, r)| PieceRun {
                    range: (
                        r.range.start.max(start).saturating_sub(start),
                        r.range.end.min(end).saturating_sub(start),
                    ),
                    style: StyleKey::of(&r.text, r.text.line_height),
                    padding: (r.padding.left.to_bits(), r.padding.right.to_bits()),
                    starts: r.range.start >= start,
                    ends: r.range.end <= end,
                    index: u32::try_from(i).unwrap_or(u32::MAX),
                }),
        );
        // An in-flow inline box sits on the U+FFFC its caller put in the
        // text for it (Parley's contract); one elsewhere is left out.
        let mut boxes = std::mem::take(&mut self.key_boxes);
        boxes.clear();
        boxes.extend(
            p.boxes
                .iter()
                .filter(|b| b.at >= start && b.at < end && p.content.get(b.at..).is_some_and(|r| r.starts_with(OBJECT)))
                .map(|b| {
                    (
                        b.at.saturating_sub(start),
                        b.width.to_bits(),
                        b.height.to_bits(),
                        b.baseline.map_or(u32::MAX, f32::to_bits),
                        b.id,
                    )
                }),
        );
        let lead = if runs
            .iter()
            .any(|r| r.starts && r.range.0 == 0 && f32::from_bits(r.padding.0) > 0.0)
        {
            OBJECT.len_utf8()
        } else {
            0
        };
        let key = ShapeKey {
            base,
            runs,
            boxes,
            lead,
            rtl: t.direction == Direction::Rtl,
            apart,
        };
        let hash = hash_of(text, &key);
        let unchanged = crate::layout::engine::attr::shape(hash);
        let frame = self.frame;
        let found = self
            .shaped
            .get_mut(&hash)
            .filter(|s| s.content.get(lead..) == Some(text) && s.key == key);
        if let Some(s) = found {
            s.used = frame;
            (self.key_runs, self.key_boxes) = (key.runs, key.boxes);
            return hash;
        }
        // Kept with the shaped piece at the size it is; the scratch stays.
        let kept = key.clone();
        (self.key_runs, self.key_boxes) = (key.runs, key.boxes);
        let key = kept;
        let mut content = String::with_capacity(text.len().saturating_add(lead));
        if lead > 0 {
            content.push(OBJECT);
        }
        content.push_str(text);
        // The op (ADR-0051 §3.3), charged where the layout or paint op
        // that asked for it runs: unchanged when it shapes what was let go.
        let mut op = crate::layout::engine::attr::open_here(crate::profile::Op::Shape);
        op.unchanged(unchanged);
        let layout = self.shape(&content, &key);
        drop(op);
        let boxes = layout.inline_boxes().map(|b| (b.id, b.index)).collect();
        self.shapes = self.shapes.saturating_add(1);
        self.shaped.insert(
            hash,
            Shaped {
                content,
                key,
                layout: Arc::new(layout),
                graphemes: std::sync::OnceLock::new(),
                broken: None,
                rows: Arc::new(Vec::new()),
                shift: 0.0,
                settled: Vec::new(),
                lines: Vec::new(),
                min: None,
                used: frame,
                boxes,
                spare: Vec::new(),
                cuts: Vec::new(),
            },
        );
        hash
    }

    /// Shape `text` (one piece, after its lead) with Parley.
    fn shape(&mut self, text: &str, key: &ShapeKey) -> Layout<u32> {
        // A check's layout shapes from fresh caches: a cancellation point
        // per piece shaped bounds how long input waits for it (ADR-0028).
        crate::engine::cancel_point();
        let lead = key.lead;
        let fonts = &mut self.fonts;
        let mut b = fonts.lcx.ranged_builder(&mut fonts.fcx, text, 1.0, false);
        // Lines break where Chrome breaks them (D185): after every run of
        // spaces, even before ":" or ")" (UAX #14 LB13 forbids that), and by
        // Blink's ASCII pair table elsewhere, so "src/payment" never breaks
        // after its "/". Every judgement of where a line may break (lines,
        // min-content, pretty, balance, clamp) reads this one analysis.
        b.set_line_break_override(Some(parley::CHROMIUM_LINE_BREAK_OVERRIDE));
        properties(&mut b, &mut self.family_names, &key.base, 0, None);
        for run in &key.runs {
            let range = run.range.0.saturating_add(lead)..run.range.1.saturating_add(lead);
            if range.is_empty() {
                continue;
            }
            properties(
                &mut b,
                &mut self.family_names,
                &run.style,
                run.index.saturating_add(1),
                Some(range),
            );
        }
        // A run's horizontal padding takes room in the line as more letter
        // spacing after the character before it and after its own last
        // one, so no break opportunity comes between a padding and its
        // text (an inline box would bring one each side, as CSS's atomic
        // inlines have).
        let mut extra: Vec<(usize, f32)> = Vec::new();
        for run in &key.runs {
            let (left, right) = (f32::from_bits(run.padding.0), f32::from_bits(run.padding.1));
            if left > 0.0 && run.starts && run.range.0 > 0 {
                extra.push((run.range.0, left));
            }
            if right > 0.0 && run.ends && run.range.1 > run.range.0 {
                extra.push((run.range.1, right));
            }
        }
        extra.sort_by_key(|e| e.0);
        let mut at = 0;
        while let Some(&(end, _)) = extra.get(at) {
            let mut add = 0.0;
            while let Some(&(e, w)) = extra.get(at)
                && e == end
            {
                add += w;
                at = at.saturating_add(1);
            }
            // The character that ends at `end`, and the style it is in.
            let Some((start, _)) = text
                .get(lead..end.saturating_add(lead))
                .and_then(|s| s.char_indices().next_back())
            else {
                continue;
            };
            let style = key
                .runs
                .iter()
                .rev()
                .find(|r| r.range.0 <= start && start < r.range.1)
                .map_or(&key.base, |r| &r.style);
            let tracking = f32::from_bits(style.tracking) * f32::from_bits(style.size);
            b.push(
                StyleProperty::LetterSpacing(tracking + add),
                start.saturating_add(lead)..end.saturating_add(lead),
            );
        }
        let mut boxes: Vec<InlineBox> = key
            .boxes
            .iter()
            .map(|&(at, w, h, baseline, id)| InlineBox {
                id,
                kind: InlineBoxKind::InFlow,
                index: at.saturating_add(lead),
                width: f32::from_bits(w),
                height: f32::from_bits(h),
                baseline: (baseline != u32::MAX).then(|| f32::from_bits(baseline)),
                vertical_align: VerticalAlign::BASELINE,
            })
            .collect();
        if lead > 0
            && let Some(run) = key
                .runs
                .iter()
                .find(|r| r.starts && r.range.0 == 0 && f32::from_bits(r.padding.0) > 0.0)
        {
            boxes.insert(
                0,
                InlineBox {
                    id: padding_id(run.index),
                    kind: InlineBoxKind::InFlow,
                    index: 0,
                    width: f32::from_bits(run.padding.0),
                    height: 0.0,
                    baseline: None,
                    vertical_align: VerticalAlign::BASELINE,
                },
            );
        }
        for ib in boxes {
            b.push_inline_box(ib);
        }
        b.set_base_direction(if key.rtl {
            BaseDirection::Rtl
        } else {
            BaseDirection::Ltr
        });
        b.build(text)
    }

    /// Break the lines of piece `hash` as `how` asks, unless they already are.
    fn break_piece(&mut self, hash: u64, how: Breaking) {
        let Some(s) = self.shaped.get_mut(&hash) else { return };
        if s.broken == Some(how) {
            return;
        }
        // Broken so before: swapped back (and what it had kept aside in
        // its place), allocating nothing.
        let mut spare = std::mem::take(&mut s.spare);
        let found = spare.iter().position(|b| b.how == how);
        if let Some(i) = found
            && let Some(b) = spare.get_mut(i)
        {
            b.swap(s);
            // Most recently used last.
            if let Some(after) = spare.get_mut(i..) {
                after.rotate_left(1);
            }
            s.spare = spare;
            return;
        }
        // Else what it has now is kept aside (the least recently used
        // aside giving way) and broken again.
        if let Some(prev) = s.broken {
            if spare.len() < SPARE {
                spare.push(Broken {
                    how: prev,
                    layout: s.layout.clone(),
                    rows: s.rows.clone(),
                    shift: s.shift,
                });
            } else if let Some(b) = spare.first_mut() {
                b.swap(s);
                spare.rotate_left(1);
            }
        }
        s.spare = spare;
        let align = match how.align {
            TextAlign::Center => Alignment::Center,
            TextAlign::Right => Alignment::Right,
            TextAlign::Left | TextAlign::Start | TextAlign::End => Alignment::Left,
        };
        let factor = match how.align {
            TextAlign::Center => 0.5,
            TextAlign::Right => 1.0,
            TextAlign::Left | TextAlign::Start | TextAlign::End => 0.0,
        };
        let layout = Arc::make_mut(&mut s.layout);
        layout.set_alignment(align, AlignmentOptions::default());
        let width = how.width();
        s.shift = 0.0;
        if how.nowrap || width.is_none() {
            layout.break_all_lines(None);
            if let Some(w) = width {
                // CSS Text §7.1: a line too long for its box is start
                // aligned, overflowing its end edge (the left in RTL).
                let room = w - layout.width();
                s.shift = if room >= 0.0 {
                    room * factor
                } else if s.key.rtl {
                    room
                } else {
                    0.0
                };
            }
        } else if let Some(w) = width {
            // Up to the most lines it asks for (Parley breaks line by
            // line): a clamped document's first line wrapping into
            // thousands breaks only the lines shown. Every line is aligned
            // in the box, narrowed ones too: no shift. Each way of
            // settling leaves the lines broken as it settled them.
            let most = how
                .lines
                .map_or(usize::MAX, |m| usize::try_from(m).unwrap_or(usize::MAX));
            if let Some((_, fit)) = s.settled.iter().find(|(b, _)| *b == how) {
                break_fit(layout, w, fit, most);
            } else {
                let size = f32::from_bits(s.key.base.size);
                let fit = match how.wrap_style {
                    WrapStyle::Auto => {
                        let whole = Fit::default();
                        break_fit(layout, w, &whole, most);
                        whole
                    }
                    WrapStyle::Pretty => {
                        let work = Work {
                            lines: &mut self.lines_broken,
                            visits: &mut self.scores_visited,
                        };
                        pretty(layout, w, size, most, work)
                    }
                    WrapStyle::Balance => balance(layout, w, most, &mut self.lines_broken),
                };
                if s.settled.len() >= 8 {
                    s.settled.clear();
                }
                s.settled.push((how, fit));
            }
        }
        rows(layout, &s.key, Arc::make_mut(&mut s.rows));
        s.broken = Some(how);
        self.lines_broken = self
            .lines_broken
            .saturating_add(u64::try_from(s.layout.len()).unwrap_or(u64::MAX));
    }

    /// The pieces of `p`, shaped and broken for `width`, with the top of each.
    fn laid_out(&mut self, p: Paragraph<'_>, t: &ResolvedText, width: Option<f32>) -> Vec<(Piece, f32)> {
        let mut out = Vec::new();
        self.lay_out_into(p, t, width, &mut out);
        out
    }

    /// [`Self::laid_out`] written over `out`: the pieces of `p` (split
    /// after each `\n`), each shaped and broken for `width`, with its top.
    /// Cut short (a line clamp, a truncation), only the pieces up to the
    /// last line shown: what the clamp hides past them is never shaped,
    /// so a one-line preview of a long document holds one piece, and a
    /// long truncated line in a box only a prefix of its piece
    /// ([`Self::truncated_prefix`]).
    fn lay_out_into(&mut self, p: Paragraph<'_>, t: &ResolvedText, width: Option<f32>, out: &mut Vec<(Piece, f32)>) {
        self.lay_out_shaping(p, t, width, out, Hidden::Unshaped);
    }

    /// [`Self::laid_out`] with a truncated line's piece shaped whole, for
    /// what walks the text a truncation hides (a caret stepping through it).
    fn laid_out_whole(&mut self, p: Paragraph<'_>, t: &ResolvedText, width: Option<f32>) -> Vec<(Piece, f32)> {
        let mut out = Vec::new();
        self.lay_out_shaping(p, t, width, &mut out, Hidden::Shaped);
        out
    }

    /// [`Self::lay_out_into`], shaping what a truncation hides or not.
    fn lay_out_shaping(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: Option<f32>,
        out: &mut Vec<(Piece, f32)>,
        hidden: Hidden,
    ) {
        out.clear();
        let mut how = Breaking::of(t, width);
        let clamp = shown_lines(t);
        let wraps = !how.nowrap && how.width.is_some();
        let content = p.content;
        let mut start = 0;
        let mut y = 0.0;
        let mut lines = 0_usize;
        loop {
            let end = piece_end(content, start);
            let prefix = match hidden {
                Hidden::Unshaped => self.truncated_prefix(p, t, how, start, end),
                Hidden::Shaped => None,
            };
            let hash = match prefix {
                Some(prefix) => prefix,
                None => self.piece(p, t, start, end),
            };
            if wraps {
                how.lines = clamp.map(|c| u32::try_from(c.saturating_sub(lines)).unwrap_or(u32::MAX));
            }
            self.break_piece(hash, how);
            out.push((Piece { start, end, hash }, y));
            let s = self.shaped.get(&hash);
            y += s.map_or(t.line_height, |s| height(s, t));
            lines = lines.saturating_add(s.map_or(1, |s| s.layout.len().max(1)));
            if end >= content.len() || clamp.is_some_and(|c| lines >= c) {
                break;
            }
            start = end.saturating_add(1);
        }
    }

    /// Where the lines of `piece` as broken end, in the paragraph: its end,
    /// or short of it when a clamp stopped breaking them
    /// ([`Breaking::lines`]): what follows was never broken.
    fn laid_end(&self, piece: &Piece) -> usize {
        let Some(s) = self.shaped.get(&piece.hash) else {
            return piece.end;
        };
        // A truncation's prefix ([`Self::truncated_prefix`]): its one line
        // ends where the prefix does.
        let shaped = piece.start.saturating_add(s.content.len().saturating_sub(s.key.lead));
        if shaped < piece.end {
            return shaped;
        }
        if s.broken.is_none_or(|b| b.lines.is_none()) {
            return piece.end;
        }
        let Some(last) = s.layout.len().checked_sub(1).and_then(|l| s.layout.get(l)) else {
            return piece.end;
        };
        let end = last.text_range().end.saturating_sub(s.key.lead);
        piece.start.saturating_add(end).min(piece.end)
    }

    /// A truncated line laid out in a box (`how` has a width) shapes only a
    /// prefix of its piece `start..end` that reaches [`PREFIX_REACH_EM`]
    /// past the box: what the ellipsis hides further on is never shaped, so
    /// a long command line in a narrow cell costs what shows, not its
    /// length. Its hash, or none to shape the whole piece.
    ///
    /// What shows is what the whole line shows: the kept glyphs and their
    /// neighbours shape alike (kerning and contextual forms reach a few
    /// characters, far short of the reach), the line's height and
    /// baseline come from the same fonts (ASCII only, one style, so a
    /// fallback font or a bigger run hidden further on cannot change them),
    /// and its order is the text's (left to right, no inline box). The
    /// prefix is checked to reach past the box once shaped; one that does
    /// not doubles, up to the whole piece. Its length is a power of two of
    /// [`PREFIX_MIN`], so the widths layout probes share one prefix.
    /// Laid out with no width (a max-content size), the whole piece is.
    fn truncated_prefix(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        how: Breaking,
        start: usize,
        end: usize,
    ) -> Option<u64> {
        #[cfg(test)]
        if tests::WHOLE_TRUNCATION.with(std::cell::Cell::get) {
            return None;
        }
        let width = how.width()?;
        if !t.truncate || start != 0 || t.direction != Direction::Ltr || !p.runs.is_empty() || !p.boxes.is_empty() {
            return None;
        }
        let text = p.content.get(start..end)?;
        if !text.is_ascii() {
            return None;
        }
        let reach = width + PREFIX_REACH_EM * t.size;
        let mut n = PREFIX_MIN;
        while n < text.len() {
            let known = self.shaped.len();
            let hash = self.piece(p, t, start, start.saturating_add(n));
            let fresh = self.shaped.len() > known;
            self.break_piece(hash, how);
            if self.shaped.get(&hash).is_some_and(|s| s.layout.width() >= reach) {
                return Some(hash);
            }
            if fresh {
                self.shaped.remove(&hash);
            }
            n = n.saturating_mul(2);
        }
        None
    }

    /// The last shown line of `p` (laid out as `laid`), when it is cut
    /// short with an ellipsis: [`Cut`].
    /// What a truncation drops of the padding kept units hold is left in
    /// [`TextSystem::trims`] (none for a clamp), until the next cut.
    fn cut(&mut self, p: Paragraph<'_>, laid: &[(Piece, f32)], t: &ResolvedText, width: Option<f32>) -> Option<Cut> {
        self.trims.clear();
        let width = width?;
        let clamp = shown_lines(t)?;
        // The last line shown, and whether more follow it: lines of its
        // piece, or pieces after it (laid out or not: [`Self::lay_out_into`]
        // stops at the last line shown).
        let mut seen = 0_usize;
        let mut last = None;
        let mut more = false;
        for (i, (piece, _)) in laid.iter().enumerate() {
            let lines = self.shaped.get(&piece.hash).map_or(1, |s| s.layout.len().max(1));
            if seen.saturating_add(lines) >= clamp {
                let line = clamp.saturating_sub(seen).saturating_sub(1);
                last = Some((i, line));
                more = line.saturating_add(1) < lines || self.laid_end(piece) < p.content.len();
                break;
            }
            seen = seen.saturating_add(lines);
        }
        let (pi, line) = last?;
        let &(piece, _) = laid.get(pi)?;
        // A truncation's cut, found where the line was cut as asked before.
        // A clamp's is not kept: it shapes pieces apart ([`Apart`]) that
        // live only while it draws.
        let key = self
            .shaped
            .get(&piece.hash)
            .and_then(|s| s.broken)
            .filter(|_| t.truncate)
            .map(|how| CutKey {
                how,
                piece: pi,
                line,
                width: width.to_bits(),
                align: t.physical_align(),
                more,
            });
        if let Some(k) = key
            && let Some((_, c, trims)) = self
                .shaped
                .get(&piece.hash)
                .and_then(|s| s.cuts.iter().find(|(x, ..)| *x == k))
        {
            self.trims.extend_from_slice(trims);
            return *c;
        }
        let c = self.cut_line(p, t, width, pi, piece, line, more);
        if let Some(k) = key
            && let Some(s) = self.shaped.get_mut(&piece.hash)
        {
            if s.cuts.len() >= 4 {
                s.cuts.remove(0);
            }
            s.cuts.push((k, c, self.trims.clone()));
        }
        self.cuts_made = self.cuts_made.saturating_add(1);
        c
    }

    /// [`Self::cut`] of line `line` of piece `piece` (the `pi`th laid out),
    /// the last shown, with `more` text after it: worked out by walking the
    /// line's units.
    #[expect(clippy::too_many_arguments, reason = "the cut's inputs, found by its caller")]
    fn cut_line(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: f32,
        pi: usize,
        piece: Piece,
        line: usize,
        more: bool,
    ) -> Option<Cut> {
        let s = self.shaped.get(&piece.hash)?;
        let l = s.layout.get(line)?;
        let rtl = s.key.rtl;
        // The line by its units (whole grapheme clusters, a ligature's
        // together, inline boxes), in visual order: its edges, and its
        // content's extent (without the whitespace that hangs at its end).
        let (left, right, from_content, to_content) = extent(s, &l);
        let overflows = to_content - from_content > width + noise(width);
        if !more && !overflows {
            return None;
        }
        let ellipsis = self.ellipsis_width(t);
        let room = width - ellipsis;
        // The kept text's width and left edge (where it starts, closed up
        // or laid out alone), what is kept, and the pieces shaped apart.
        let (keep, kept, kept_left, probe, prefix) = if t.truncate {
            // css-overflow-3 §5.1: what is hidden is what is visually at
            // the line's end edge (the right in LTR, the left in RTL),
            // whole units, leaving the ellipsis room, and the whitespace
            // before the ellipsis.
            let (from, to, trimmed) = self.visual_keep(piece.hash, line, room, left, right)?;
            (Keep::Visual { from, to }, to - from - trimmed, left, None, None)
        } else {
            // css-overflow-4 block-ellipsis: a logical prefix of the line,
            // laid out as a line of its own: shaped apart from the
            // paragraph, its bidi resolved as if it were all the line holds
            // and its runs' padding only theirs (none for a run it drops).
            let (end, probe, soft) = self.block_ellipsis(p, t, piece, line, room);
            let s = self.shaped.get(&piece.hash)?;
            let start = s.layout.get(line)?.text_range().start;
            let lead = s.key.lead;
            let at = |i: usize| piece.start.saturating_add(i.saturating_sub(lead));
            let from = at(start);
            // Shaped alone, what is kept can be wider than in the line
            // (Arabic's last letter kept turns final): the longest prefix
            // that, shaped alone, leaves the ellipsis room.
            let to = self.kept_fit(p, t, &piece, line, soft.then_some(end), room);
            let hash = self.piece_as(p, t, from, to, Apart::Kept);
            self.break_piece(hash, Breaking::ONE_LINE);
            let (k_left, k_width) = self.alone_extent(hash);
            let end = to.saturating_sub(piece.start).saturating_add(lead);
            (
                Keep::Logical { end },
                k_width,
                k_left,
                probe,
                Some(Piece {
                    start: from,
                    end: to,
                    hash,
                }),
            )
        };
        // css-overflow-4 block-ellipsis: the kept text and the ellipsis
        // are aligned as one in the box, start aligned when they overflow
        // it (the ellipsis alone wider than the box).
        let total = kept + ellipsis;
        let factor = match t.physical_align() {
            TextAlign::Center => 0.5,
            TextAlign::Right => 1.0,
            TextAlign::Left => 0.0,
            _ if rtl => 1.0,
            _ => 0.0,
        };
        let start = if total <= width + noise(width) {
            (width - total).max(0.0) * factor
        } else if rtl {
            width - total
        } else {
            0.0
        };
        let (dx, ellipsis_at) = if rtl {
            (start + ellipsis - kept_left, start)
        } else {
            (start - kept_left, start + kept)
        };
        Some(Cut {
            piece: pi,
            line,
            keep,
            kept,
            dx,
            ellipsis_at,
            ellipsis,
            probe,
            prefix,
        })
    }

    /// css-overflow-4 block-ellipsis: where line `line` of `piece`, the
    /// last a clamp shows, keeps its content to (a byte of its layout's
    /// text), content displaced from its end as if it wrapped at `room`:
    /// to the last soft wrap opportunity that leaves the ellipsis room
    /// (not one `overflow-wrap` adds, none under `nowrap`), its whitespace
    /// at the end dropped; all of it when there is none. With the line
    /// shaped apart and broken at `room` to find it. Whether it found one
    /// (else what fits of the line as laid out, by whole units, and
    /// [`TextSystem::kept_fit`] looks over the whole line).
    fn block_ellipsis(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        piece: Piece,
        line: usize,
        room: f32,
    ) -> (usize, Option<u64>, bool) {
        let Some(s) = self.shaped.get(&piece.hash) else {
            return (0, None, false);
        };
        let Some(range) = s.layout.get(line).map(|l| l.text_range()) else {
            return (0, None, false);
        };
        let lead = s.key.lead;
        if t.nowrap || room <= 0.0 {
            return (self.logical_prefix(piece.hash, line, room), None, false);
        }
        // The line's bytes in the paragraph (a lead is not content).
        let at = |i: usize| piece.start.saturating_add(i.saturating_sub(lead));
        let (from, to) = (at(range.start), at(range.end));
        let apart = self.piece_as(p, t, from, to, Apart::Probe);
        self.break_piece(
            apart,
            Breaking {
                width: Some(room.to_bits()),
                nowrap: false,
                wrap_style: WrapStyle::Auto,
                align: TextAlign::Left,
                lines: Some(1),
            },
        );
        // Where its first line ends (its whitespace at the end dropped),
        // unless it was broken where `overflow-wrap` allows alone, or is
        // wider than the room: then no soft wrap opportunity leaves the
        // ellipsis room.
        let wrapped = self.shaped.get(&apart).and_then(|a| {
            let first = a.layout.get(0)?;
            let (_, _, content_from, content_to) = extent(a, &first);
            if first.break_reason() == parley::BreakReason::Emergency || content_to - content_from > room + noise(room)
            {
                return None;
            }
            let end = first.text_range().end;
            Some(
                a.content
                    .get(..end)
                    .map_or(end, |c| c.trim_end().len())
                    .max(a.key.lead)
                    .saturating_sub(a.key.lead),
            )
        });
        let Some(kept) = wrapped else {
            return (self.logical_prefix(piece.hash, line, room), Some(apart), false);
        };
        // Back in the piece's layout's bytes.
        let end = at(range.start).saturating_add(kept);
        (
            end.saturating_sub(piece.start).saturating_add(lead).min(range.end),
            Some(apart),
            true,
        )
    }

    /// Where line `line` of piece `hash` keeps its content to when no soft
    /// wrap opportunity leaves its ellipsis room (`nowrap`, one long
    /// word): the longest logical prefix of whole units (grapheme
    /// clusters, a ligature's together, inline boxes) that fits `room`,
    /// its whitespace at the end dropped, so as much of it as fits shows
    /// before the ellipsis rather than the ellipsis alone. Its units are
    /// put in logical order in a buffer the system keeps: allocates
    /// nothing once warm.
    /// A unit's padding for the run after it is that run's: it counts
    /// toward what fits only once that run's first unit is kept.
    fn logical_prefix(&mut self, hash: u64, line: usize, room: f32) -> usize {
        let mut buf = std::mem::take(&mut self.units);
        let mut end = 0;
        if let Some(s) = self.shaped.get(&hash)
            && let Some(l) = s.layout.get(line)
        {
            end = l.text_range().start;
            buf.fill(s, &l);
            let mut sum = 0.0;
            for &(_, i) in &buf.order {
                let Some(u) = buf.units.get(i) else { continue };
                sum += u.advance;
                if sum - u.pad > room + noise(room) {
                    break;
                }
                if !u.space {
                    end = u.range.1;
                }
            }
        }
        self.units = buf;
        end
    }

    /// css-overflow-3 §5.1, `text-overflow`: what line `line` of piece
    /// `hash` (edges `left`, `right`) keeps visually from its start edge in
    /// `room`, whole units: x from and to (the whitespace before the
    /// ellipsis left out), and the padding of the runs it drops that kept
    /// units hold ([`Trims`]), wherever bidi puts them. A unit's padding
    /// for the run after it counts toward what fits only once that run's
    /// first unit is kept. Its units are kept in a buffer the system
    /// keeps: allocates nothing once warm.
    fn visual_keep(&mut self, hash: u64, line: usize, room: f32, left: f32, right: f32) -> Option<(f32, f32, f32)> {
        let mut buf = std::mem::take(&mut self.units);
        let mut trims = std::mem::take(&mut self.trims);
        trims.clear();
        let out = self.shaped.get(&hash).and_then(|s| {
            let l = s.layout.get(line)?;
            buf.fill(s, &l);
            let n = buf.units.len();
            let rtl = s.key.rtl;
            // The kth unit from the start edge (the left in LTR, the right
            // in RTL), and whether unit i comes before it.
            let at = |k: usize| if rtl { n.saturating_sub(k).saturating_sub(1) } else { k };
            let before = |i: usize, k: usize| if rtl { i > at(k) } else { i < at(k) };
            let (mut sum, mut pending) = (0.0_f32, 0.0_f32);
            // How many units from the start edge are kept: to the last
            // that fits and is not whitespace.
            let mut content = 0;
            for k in 0..n {
                let Some(u) = buf.units.get(at(k)).copied() else { break };
                sum += u.advance;
                if u.pad > 0.0 && u.next.is_none_or(|j| !before(j, k)) {
                    pending += u.pad;
                }
                if let Some(o) = u.owner.filter(|&i| before(i, k)).and_then(|i| buf.units.get(i)) {
                    pending -= o.pad;
                }
                if sum - pending > room + noise(room) {
                    break;
                }
                if !u.space {
                    content = k.saturating_add(1);
                }
            }
            let kept = |i: usize| {
                if rtl {
                    i >= n.saturating_sub(content)
                } else {
                    i < content
                }
            };
            let (from, to) = match content.checked_sub(1).and_then(|k| buf.units.get(at(k))) {
                None if rtl => (right, right),
                None => (left, left),
                Some(u) if rtl => (u.x, right),
                Some(u) => (left, u.x + u.advance),
            };
            let mut trimmed = 0.0;
            for (i, u) in buf.units.iter().enumerate() {
                if kept(i) && u.pad > 0.0 && u.next.is_none_or(|j| !kept(j)) {
                    trims.push((u.range.1, u.pad));
                    trimmed += u.pad;
                }
            }
            trims.sort_unstable_by_key(|t| t.0);
            Some((from, to, trimmed))
        });
        self.units = buf;
        self.trims = trims;
        out
    }

    /// The left edge and content width of the one line of piece `hash`.
    fn alone_extent(&self, hash: u64) -> (f32, f32) {
        self.shaped
            .get(&hash)
            .and_then(|k| {
                let l = k.layout.get(0)?;
                let (left, _, content_from, content_to) = extent(k, &l);
                Some((left, content_to - content_from))
            })
            .unwrap_or((0.0, 0.0))
    }

    /// Where (a byte of the paragraph) a clamp keeps line `line` of
    /// `piece` to: to the soft wrap opportunity `soft` (a byte of its
    /// layout's text) when that, shaped alone, fits `room`; else the longest
    /// prefix of the line (short of `soft`, when given), at whole units,
    /// that fits it by the line's own advances, walked once ([`word_fit`]):
    /// shaped alone again at most once, where it cuts a word. The prefix
    /// shaped alone that fits is kept (it is the one shown); the answer is kept by the piece, line,
    /// room and limit, from the piece's start (a line shared by paragraphs
    /// that start it at other bytes finds it too), so a steady frame shapes
    /// none and allocates nothing.
    fn kept_fit(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        piece: &Piece,
        line: usize,
        soft: Option<usize>,
        room: f32,
    ) -> usize {
        let Some(s) = self.shaped.get(&piece.hash) else {
            return piece.start;
        };
        let Some(l) = s.layout.get(line) else {
            return piece.start;
        };
        let lead = s.key.lead;
        let at = |i: usize| piece.start.saturating_add(i.saturating_sub(lead));
        let from = at(l.text_range().start);
        let line_end = l.text_range().end;
        let key = {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (piece.hash, line, soft, room.to_bits()).hash(&mut h);
            h.finish()
        };
        let frame = self.frame;
        if let Some(found) = self.fits.get_mut(&key) {
            found.1 = frame;
            return piece.start.saturating_add(found.0);
        }
        // The prefix to `to` shaped alone: its width. One shaped only for
        // this is let go, but one that fits: it is the one shown.
        let alone = |ts: &mut Self, to: usize| {
            let known = ts.shaped.len();
            let hash = ts.piece_as(p, t, from, to, Apart::Kept);
            let fresh = ts.shaped.len() > known;
            ts.break_piece(hash, Breaking::ONE_LINE);
            let width = ts.alone_extent(hash).1;
            if fresh && width > room + noise(room) {
                ts.shaped.remove(&hash);
            }
            width
        };
        let to = match soft {
            Some(end) if alone(self, at(end)) <= room + noise(room) => at(end),
            _ => {
                // The prefixes (each unit's end that is not whitespace, in
                // the text's order, short of the limit): their widths in
                // the line, walked once (a unit's padding for the run
                // after it counting once that run's first unit is in),
                // kept monotone, and whether each ends a word, by the
                // word boundaries Parley's analysis gave the line's
                // clusters (dictionary-aware, as hidden text's are).
                let limit = soft.unwrap_or(line_end.saturating_add(1));
                let mut buf = std::mem::take(&mut self.units);
                let mut prefixes = std::mem::take(&mut self.prefixes);
                let mut bounds = std::mem::take(&mut self.ends);
                prefixes.clear();
                bounds.clear();
                let text_end = at(line_end);
                if let Some(s) = self.shaped.get(&piece.hash)
                    && let Some(l) = s.layout.get(line)
                {
                    let mut clusters = None;
                    for item in l.items() {
                        if let PositionedLayoutItem::GlyphRun(run) = item {
                            for c in run_clusters(&mut clusters, &run, || run.run().visual_clusters()) {
                                if c.is_word_boundary() {
                                    bounds.push(at(c.text_range().start));
                                }
                            }
                        }
                    }
                    bounds.push(text_end);
                    bounds.sort_unstable();
                    buf.fill(s, &l);
                    let (mut sum, mut widest) = (0.0_f32, 0.0_f32);
                    // The prefixes come in the text's order, each past the
                    // last: one pointer over the sorted boundaries meets
                    // each's end, never stepping back.
                    let mut next = 0_usize;
                    for &(_, i) in &buf.order {
                        let Some(u) = buf.units.get(i) else { continue };
                        sum += u.advance;
                        widest = widest.max(sum - u.pad);
                        if u.space || u.range.1 >= limit || u.range.1 <= lead {
                            continue;
                        }
                        let e = at(u.range.1);
                        if prefixes.last().is_none_or(|q: &Prefix| q.end < e) {
                            while bounds.get(next).is_some_and(|&b| {
                                #[cfg(test)]
                                tests::BOUND_LOOKS.with(|n| n.set(n.get().saturating_add(1)));
                                b < e
                            }) {
                                next = next.saturating_add(1);
                            }
                            prefixes.push(Prefix {
                                end: e,
                                inline: widest,
                                closes: bounds.get(next) == Some(&e),
                            });
                        }
                    }
                }
                self.units = buf;
                self.ends = bounds;
                let k = word_fit(&prefixes, room, |k| {
                    let to = k.checked_sub(1).and_then(|i| prefixes.get(i)).map_or(from, |q| q.end);
                    alone(self, to)
                });
                let to = k.checked_sub(1).and_then(|i| prefixes.get(i)).map_or(from, |q| q.end);
                self.prefixes = prefixes;
                to
            }
        };
        self.fits.insert(key, (to.saturating_sub(piece.start), frame));
        to
    }

    fn ellipsis_width(&mut self, t: &ResolvedText) -> f32 {
        let hash = self.piece(Paragraph::from(ELLIPSIS), t, 0, ELLIPSIS.len());
        self.break_piece(hash, Breaking::ONE_LINE);
        self.shaped.get(&hash).map_or(0.0, |s| s.layout.width())
    }

    /// `t` with the line height its one line has in an input
    /// ([`crate::style::InputLine`]): its style's, or its font's own,
    /// Blink's `normal`, each metric of it a whole number of device pixels.
    pub(crate) fn sized_input_line(&mut self, t: &ResolvedText) -> ResolvedText {
        let Some(line) = t.input_line.filter(|l| l.normal) else {
            return t.clone();
        };
        let probe = self.piece(Paragraph::from(PROBE), t, 0, PROBE.len());
        self.break_piece(probe, Breaking::ONE_LINE);
        let height = self.shaped.get(&probe).and_then(|s| {
            let m = s.layout.root_span_metrics()?;
            let device = |v: f32| (v * line.scale).round();
            let gap = line_gap(&s.layout, t.size);
            Some((device(m.ascent) + device(m.descent) + device(gap)) / line.scale)
        });
        ResolvedText {
            line_height: height.unwrap_or(t.line_height),
            ..t.clone()
        }
    }

    /// The size `p` takes in style `t`, wrapped to `width` when given: its
    /// widest line (the text, not where alignment put it) and its lines'
    /// height, up to a line clamp.
    pub fn measure<'p>(&mut self, p: impl Into<Paragraph<'p>>, t: &ResolvedText, width: Option<f32>) -> (f32, f32) {
        let m = self.metrics(p, t, width);
        (m.width, m.height)
    }

    /// [`Self::measure`] with the paragraph's first and last baselines, as
    /// [`Self::draw`] places them (Blink's rounding, ADR-0005), for layout
    /// to align it by.
    pub fn metrics<'p>(&mut self, p: impl Into<Paragraph<'p>>, t: &ResolvedText, width: Option<f32>) -> TextMetrics {
        let p = p.into();
        let display = self.cases.get(p, t.case, self.frame);
        let p = display.as_deref().map_or(p, DisplayText::paragraph);
        if t.truncate || t.line_clamp.is_some() {
            return self.measure_cut(p, t, width);
        }
        let how = Breaking::of(t, width);
        let empty = p.content.is_empty() && p.boxes.is_empty();
        let pieces = self.pieces(p, t);
        let several = pieces.len() > 1;
        let mut widest = 0.0_f32;
        let mut height = 0.0;
        let mut baselines = Lines::default();
        for piece in pieces {
            let cached = self
                .shaped
                .get(&piece.hash)
                .is_some_and(|s| s.lines.iter().any(|(b, _)| *b == how));
            if !cached {
                self.break_piece(piece.hash, how);
                if let Some(s) = self.shaped.get_mut(&piece.hash) {
                    let lines = s
                        .layout
                        .lines()
                        .zip(s.rows.iter())
                        .map(|(l, r)| {
                            let m = l.metrics();
                            LineSize {
                                width: m.advance - m.hanging_advance,
                                height: r.height,
                                baseline: r.baseline,
                            }
                        })
                        .collect();
                    if s.lines.len() >= 4 {
                        s.lines.remove(0);
                    }
                    s.lines.push((how, lines));
                }
            }
            let Some(s) = self.shaped.get(&piece.hash) else {
                continue;
            };
            let Some((_, lines)) = s.lines.iter().find(|(b, _)| *b == how) else {
                continue;
            };
            if lines.is_empty() {
                // An empty line between forced breaks still has a baseline;
                // an empty paragraph has none.
                if several {
                    baselines.add(height + empty_baseline(&s.layout, t));
                }
                height += t.line_height;
            }
            for l in lines {
                widest = widest.max(l.width);
                baselines.add(height + l.baseline);
                height += l.height;
            }
        }
        TextMetrics::of(widest, height, t, if empty { Lines::default() } else { baselines })
    }

    /// [`Self::metrics`] for a paragraph cut at a line clamp, or truncated.
    fn measure_cut(&mut self, p: Paragraph<'_>, t: &ResolvedText, width: Option<f32>) -> TextMetrics {
        let empty = p.content.is_empty() && p.boxes.is_empty();
        let laid = self.laid_out(p, t, width);
        let cut = self.cut(p, &laid, t, width);
        let clamp = if t.truncate {
            Some(1)
        } else {
            t.line_clamp.map(usize::from)
        };
        let several = laid.len() > 1;
        let mut widest = 0.0_f32;
        let mut height = 0.0;
        let mut lines = 0_usize;
        let mut baselines = Lines::default();
        'pieces: for (i, (piece, _)) in laid.iter().enumerate() {
            let Some(s) = self.shaped.get(&piece.hash) else {
                continue;
            };
            if s.layout.is_empty() {
                lines = lines.saturating_add(1);
                if several {
                    baselines.add(height + empty_baseline(&s.layout, t));
                }
                height += t.line_height;
                if clamp.is_some_and(|c| lines >= c) {
                    break;
                }
                continue;
            }
            for (j, (line, r)) in s.layout.lines().zip(s.rows.iter()).enumerate() {
                let m = line.metrics();
                let w = match cut {
                    Some(c) if c.piece == i && c.line == j => c.kept + c.ellipsis,
                    _ => m.advance - m.hanging_advance,
                };
                widest = widest.max(w);
                baselines.add(height + r.baseline);
                height += r.height;
                lines = lines.saturating_add(1);
                if clamp.is_some_and(|c| lines >= c) {
                    break 'pieces;
                }
            }
        }
        TextMetrics::of(widest, height, t, if empty { Lines::default() } else { baselines })
    }

    /// The min-content width of `p` in style `t`: its widest word, or all of
    /// it when it does not wrap. Breaking inside a word
    /// (`overflow-wrap: break-word`) does not narrow it, as in CSS.
    pub fn min_content<'p>(&mut self, p: impl Into<Paragraph<'p>>, t: &ResolvedText) -> f32 {
        let p = p.into();
        if t.nowrap || t.truncate {
            return self.measure(p, t, None).0;
        }
        let display = self.cases.get(p, t.case, self.frame);
        let p = display.as_deref().map_or(p, DisplayText::paragraph);
        let pieces = self.pieces(p, t);
        let mut min = 0.0_f32;
        for piece in &pieces {
            if let Some(s) = self.shaped.get_mut(&piece.hash) {
                let m = *s.min.get_or_insert_with(|| s.layout.calculate_content_widths().min);
                min = min.max(m);
            }
        }
        (min * LAYOUT_UNITS).ceil() / LAYOUT_UNITS
    }

    /// The byte offset in `content` nearest to `(x, y)`, relative to the text box.
    /// On a line cut short, what it shows is hit (never an offset in the
    /// text it hides); over its ellipsis, past it, or below the line, the
    /// text's end, the hidden text included: the ellipsis stands for what
    /// it hides, as Chrome selects to the end on a drag past it. A screen
    /// reader's point query agrees: what is hidden is read zero wide at the
    /// ellipsis's start ([`TextSystem::text_runs`]), so a point over the
    /// ellipsis is past the end of the last run.
    pub fn hit(&mut self, content: &str, t: &ResolvedText, width: Option<f32>, x: f32, y: f32) -> usize {
        self.hit_paragraph(content.into(), t, width, x, y)
    }

    /// [`Self::hit`] in a paragraph with styled runs and inline boxes.
    pub(crate) fn hit_paragraph(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: Option<f32>,
        x: f32,
        y: f32,
    ) -> usize {
        if let Some(display) = self.cases.get(p, t.case, self.frame) {
            let at = self.hit_display(display.paragraph(), t, width, x, y);
            let before = display.source(at, false);
            let after = display.source(at, true);
            if before != after {
                let distance =
                    |caret: Caret| (caret.x - x).hypot((caret.y - y).max(0.0).max(y - caret.y - caret.height));
                let left = self.caret_display(display.paragraph(), t, width, display.display(before));
                let right = self.caret_display(display.paragraph(), t, width, display.display(after));
                if distance(right) < distance(left) {
                    return after;
                }
            }
            return before;
        }
        self.hit_display(p, t, width, x, y)
    }

    fn hit_display(&mut self, p: Paragraph<'_>, t: &ResolvedText, width: Option<f32>, x: f32, y: f32) -> usize {
        let content = p.content;
        let laid = self.laid_out(p, t, width);
        let cut = self.cut(p, &laid, t, width);
        let index = laid.iter().rposition(|(_, top)| *top <= y).unwrap_or(0);
        if cut.is_some_and(|c| index > c.piece) {
            return content.len();
        }
        let Some((piece, top)) = laid.get(index) else {
            return content.len();
        };
        let Some(s) = self.shaped.get(&piece.hash) else {
            return piece.start;
        };
        let local = y - top;
        let line = s.rows.iter().rposition(|r| r.top <= local).unwrap_or(0);
        if let Some(c) = cut.filter(|c| c.piece == index && line >= c.line) {
            let below = s.rows.get(c.line).is_none_or(|r| local >= r.top + r.height);
            if line > c.line || below {
                return content.len();
            }
            return self.hit_cut(&laid, c, x, content.len());
        }
        let local = s.rows.get(line).map_or(local, |r| r.parley(local));
        let cursor = ParleyCursor::from_point(&s.layout, x - s.shift, local);
        piece.start.saturating_add(cursor.index()).min(piece.end)
    }

    /// Where `(x, y)` is in a paragraph, relative to the text box: the caret
    /// nearest to it ([`Self::hit_paragraph`]) and the character it is on.
    pub(crate) fn place_in(&mut self, p: Paragraph<'_>, t: &ResolvedText, width: Option<f32>, x: f32, y: f32) -> Place {
        let caret = self.hit_paragraph(p, t, width, x, y);
        let display = self.cases.get(p, t.case, self.frame);
        let under = self
            .under_display(display.as_ref().map_or(p, |d| d.paragraph()), t, width, x, y)
            .map(|r| match &display {
                Some(d) => d.source(r.start, false)..d.source(r.end, true),
                None => r,
            })
            .filter(|r| (r.start..=r.end).contains(&caret));
        // Over what a line cut short hides, the last character it hides.
        let on = under.map_or_else(
            || {
                let before = p.content.get(..caret).and_then(|b| b.char_indices().next_back());
                before.map_or(caret, |(i, _)| i)
            },
            |r| r.start,
        );
        Place { caret, on }
    }

    /// The bytes of the cluster of `p`, as shown, that `(x, y)` is on or
    /// nearest to; `None` in a paragraph's empty line.
    fn under_display(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: Option<f32>,
        x: f32,
        y: f32,
    ) -> Option<Range<usize>> {
        let laid = self.laid_out_whole(p, t, width);
        let index = laid.iter().rposition(|(_, top)| *top <= y).unwrap_or(0);
        let (piece, top) = laid.get(index)?;
        let s = self.shaped.get(&piece.hash)?;
        let local = y - top;
        let line = s.rows.iter().rposition(|r| r.top <= local).unwrap_or(0);
        let local = s.rows.get(line).map_or(local, |r| r.parley(local));
        let (cluster, _) = parley::Cluster::from_point(&s.layout, x - s.shift, local)?;
        let r = cluster.text_range();
        let within = |at: usize| piece.start.saturating_add(at).min(piece.end);
        Some(within(r.start)..within(r.end))
    }

    /// The byte range of the word at `(x, y)`, relative to the text box;
    /// `None` away from any word.
    pub(crate) fn word_at(
        &mut self,
        content: &str,
        t: &ResolvedText,
        width: Option<f32>,
        x: f32,
        y: f32,
    ) -> Option<(usize, usize)> {
        self.word_in_paragraph(content.into(), t, width, x, y)
    }

    /// [`Self::word_at`] in a paragraph with styled runs and inline boxes.
    pub(crate) fn word_in_paragraph(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: Option<f32>,
        x: f32,
        y: f32,
    ) -> Option<(usize, usize)> {
        let display = self.cases.get(p, t.case, self.frame);
        let p = display.as_ref().map_or(p, |d| d.paragraph());
        let shown = p.content;
        let laid = self.laid_out_whole(p, t, width);
        let index = laid.iter().rposition(|(_, top)| *top <= y).unwrap_or(0);
        let (piece, top) = laid.get(index)?;
        let s = self.shaped.get(&piece.hash)?;
        let local = y - top;
        let row = s
            .rows
            .iter()
            .rposition(|r| r.top <= local)
            .or(Some(0))
            .and_then(|i| s.rows.get(i))?;
        let word = Selection::word_from_point(&s.layout, x - s.shift, row.parley(local));
        // Parley gives the nearest word for a point beside or below the text.
        // A finger may miss a short word by half a line, not by more.
        let miss = t.line_height / 2.0;
        let near = |b: &BoundingBox| {
            let (x0, x1) = (crate::convert::f64_to_f32(b.x0), crate::convert::f64_to_f32(b.x1));
            (x0 - miss..=x1 + miss).contains(&(x - s.shift))
        };
        let on_row = (row.top - miss..=row.top + row.height + miss).contains(&local);
        if !on_row || !word.geometry(&s.layout).iter().any(|(b, _)| near(b)) {
            return None;
        }
        let range = word.text_range();
        let from = piece.start.saturating_add(range.start).min(piece.end);
        let to = piece.start.saturating_add(range.end).min(piece.end);
        if shown.get(from..to).is_none_or(|w| w.trim().is_empty()) {
            return None;
        }
        Some(
            display
                .as_ref()
                .map_or((from, to), |d| (d.source(from, false), d.source(to, true))),
        )
    }

    /// [`Self::hit`] on line cut short `c` at `x`: in the kept prefix a
    /// clamp lays out alone, or among the units a truncation keeps, as
    /// they are drawn; past the ellipsis, `len`, the text's end.
    fn hit_cut(&self, laid: &[(Piece, f32)], c: Cut, x: f32, len: usize) -> usize {
        let Some((piece, _)) = laid.get(c.piece) else { return 0 };
        let Some(s) = self.shaped.get(&piece.hash) else {
            return piece.start;
        };
        // Over the ellipsis or past it (its side: the right in LTR, the
        // left in RTL): the text's end.
        let past = if s.key.rtl {
            x < c.ellipsis_at + c.ellipsis
        } else {
            x >= c.ellipsis_at
        };
        if past {
            return len;
        }
        let lead = s.key.lead;
        let back = |i: usize| piece.start.saturating_add(i.saturating_sub(lead)).min(piece.end);
        if let Some(k) = c.prefix {
            let Some(ks) = self.shaped.get(&k.hash) else {
                return k.end;
            };
            let y = ks.rows.first().map_or(0.0, |r| r.parley_baseline);
            let cursor = ParleyCursor::from_point(&ks.layout, x - c.dx, y);
            let i = hit_edge(ks, cursor.index(), x - c.dx).saturating_sub(ks.key.lead);
            return k.start.saturating_add(i).min(k.end);
        }
        // The kept unit nearest `x`, and where in it (Parley's x).
        let mut best: Option<(f32, f32, (usize, usize))> = None;
        placed_units(s, c, &self.trims, |bx, shown, px, _, range| {
            let into = (x - bx).clamp(0.0, shown.max(0.0));
            let off = (x - bx - into).abs();
            if best.is_none_or(|b| off < b.0) {
                best = Some((off, px + into.min(shown * 0.999), range));
            }
        });
        let Some((_, px, range)) = best else {
            return back(s.layout.get(c.line).map_or(lead, |l| l.text_range().start));
        };
        let y = s.rows.get(c.line).map_or(0.0, |r| r.parley_baseline);
        let i = ParleyCursor::from_point(&s.layout, px, y).index();
        back(hit_edge(s, i.clamp(range.0, range.1), px))
    }

    /// Where the caret for byte offset `at` sits, relative to the text box.
    /// On a line cut short it sits where what it shows is drawn; at an
    /// offset in the text the cut hides (or below it), at the kept text's
    /// end, by the ellipsis.
    pub fn caret(&mut self, content: &str, t: &ResolvedText, width: Option<f32>, at: usize) -> Caret {
        self.caret_in_paragraph(content.into(), t, width, at)
    }

    /// [`Self::caret`] in a paragraph with its own runs and boxes.
    pub(crate) fn caret_in_paragraph(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: Option<f32>,
        at: usize,
    ) -> Caret {
        let display = self.cases.get(p, t.case, self.frame);
        let (p, at) = display.as_ref().map_or((p, at), |d| (d.paragraph(), d.display(at)));
        self.caret_display(p, t, width, at)
    }

    fn caret_display(&mut self, p: Paragraph<'_>, t: &ResolvedText, width: Option<f32>, at: usize) -> Caret {
        let laid = self.laid_out(p, t, width);
        let cut = self.cut(p, &laid, t, width);
        let index = laid
            .iter()
            .position(|(p, _)| at <= p.end)
            .unwrap_or(laid.len().saturating_sub(1));
        let Some((piece, top)) = laid.get(index) else {
            return Caret {
                x: 0.0,
                y: 0.0,
                height: t.line_height,
            };
        };
        let Some(s) = self.shaped.get(&piece.hash) else {
            return Caret {
                x: 0.0,
                y: *top,
                height: t.line_height,
            };
        };
        if let Some(c) = cut {
            let local = at.saturating_sub(piece.start).saturating_add(s.key.lead);
            let line = s
                .layout
                .lines()
                .position(|l| local < l.text_range().end)
                .unwrap_or(s.layout.len());
            if index > c.piece || (index == c.piece && line >= c.line) {
                return self.caret_cut(&laid, c, at, t);
            }
        }
        let local = at.saturating_sub(piece.start).min(s.content.len());
        let cursor = ParleyCursor::from_byte_index(&s.layout, local, Affinity::Downstream);
        let g = cursor.geometry(&s.layout, 1.0);
        let (y, height) = if s.layout.is_empty() {
            (0.0, t.line_height)
        } else {
            let (y0, y1) = (crate::convert::f64_to_f32(g.y0), crate::convert::f64_to_f32(g.y1));
            match row_at(&s.rows, y0) {
                Some(r) if (y0 - r.parley_top).abs() < 0.01 && (y1 - y0 - r.parley_height).abs() < 0.01 => {
                    (r.top, r.height)
                }
                Some(r) => (r.place(y0), y1 - y0),
                None => (y0, y1 - y0),
            }
        };
        Caret {
            x: crate::convert::f64_to_f32(g.x0) + s.shift,
            y: top + y,
            height,
        }
    }

    /// [`Self::caret`] on line cut short `c`, for byte `at`.
    fn caret_cut(&self, laid: &[(Piece, f32)], c: Cut, at: usize, t: &ResolvedText) -> Caret {
        let Some((piece, top)) = laid.get(c.piece) else {
            return Caret {
                x: 0.0,
                y: 0.0,
                height: t.line_height,
            };
        };
        let Some(s) = self.shaped.get(&piece.hash) else {
            return Caret {
                x: 0.0,
                y: *top,
                height: t.line_height,
            };
        };
        let (y, height) = s.rows.get(c.line).map_or((0.0, t.line_height), |r| (r.top, r.height));
        // A byte inside a grapheme stands at its start ([`exposed_edge`]),
        // whether the cut keeps it or not.
        let lead = s.key.lead;
        let at = if (piece.start..=piece.end).contains(&at) {
            let local = at.saturating_sub(piece.start).saturating_add(lead);
            piece
                .start
                .saturating_add(exposed_edge(s, local, false).saturating_sub(lead))
        } else {
            at
        };
        let rtl = s.key.rtl;
        // By the ellipsis: where the kept text ends.
        let edge = if rtl { c.ellipsis_at + c.ellipsis } else { c.ellipsis_at };
        let caret = |x: f32| Caret { x, y: top + y, height };
        if let Some(k) = c.prefix {
            let Some(ks) = self.shaped.get(&k.hash) else {
                return caret(edge);
            };
            if at > k.end {
                return caret(edge);
            }
            let local = at.saturating_sub(k.start).saturating_add(ks.key.lead);
            let g = ParleyCursor::from_byte_index(&ks.layout, local, Affinity::Downstream).geometry(&ks.layout, 1.0);
            return caret(crate::convert::f64_to_f32(g.x0) + c.dx);
        }
        let local = at.saturating_sub(piece.start).saturating_add(lead);
        let g = ParleyCursor::from_byte_index(&s.layout, local, Affinity::Downstream).geometry(&s.layout, 1.0);
        let px = crate::convert::f64_to_f32(g.x0);
        // The kept unit the caret stands at an edge of, at Parley's x.
        let mut found: Option<(f32, f32)> = None;
        placed_units(s, c, &self.trims, |bx, shown, x, advance, range| {
            let edge_of = range.0 == local || range.1 == local || (range.0 < local && local < range.1);
            if edge_of {
                let on = px >= x - noise(x) && px <= x + advance + noise(x + advance);
                let off = if on {
                    0.0
                } else {
                    (px - x).abs().min((px - x - advance).abs())
                };
                if found.is_none_or(|f| off < f.0) {
                    found = Some((off, bx + (px - x).clamp(0.0, shown.max(0.0))));
                }
            }
        });
        caret(found.map_or(edge, |f| f.1))
    }

    /// The boxes covering bytes `from..to`, relative to the text box.
    /// On a line cut short, what it shows covers them as it is drawn; the
    /// text it hides, and what is below it, has none.
    pub fn selection<'p>(
        &mut self,
        p: impl Into<Paragraph<'p>>,
        t: &ResolvedText,
        width: Option<f32>,
        from: usize,
        to: usize,
    ) -> Vec<Bounds> {
        self.selecting(p.into(), t, width)(from..to)
    }

    /// Find several ranges in one laid-out paragraph.
    pub(crate) fn selecting<'s>(
        &'s mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: Option<f32>,
    ) -> impl Fn(Range<usize>) -> Vec<Bounds> + use<'s> {
        let display = self.cases.get(p, t.case, self.frame);
        let p = display.as_ref().map_or(p, |d| d.paragraph());
        let laid = self.laid_out(p, t, width);
        let cut = self.cut(p, &laid, t, width);
        let line_height = t.line_height;
        move |range| {
            let (from, to) = display.as_ref().map_or((range.start, range.end), |d| {
                (d.display(range.start), d.display(range.end))
            });
            self.selection_boxes(&laid, cut, line_height, from, to)
        }
    }

    fn selection_boxes(
        &self,
        laid: &[(Piece, f32)],
        cut: Option<Cut>,
        line_height: f32,
        from: usize,
        to: usize,
    ) -> Vec<Bounds> {
        let mut boxes = Vec::new();
        let first = laid.partition_point(|(piece, _)| piece.end < from);
        for (pi, (piece, top)) in laid.iter().enumerate().skip(first) {
            if cut.is_some_and(|c| pi > c.piece) || to < piece.start {
                break;
            }
            if from == to && from != piece.start {
                continue;
            }
            let Some(s) = self.shaped.get(&piece.hash) else {
                continue;
            };
            // A paragraph cut short selects whole graphemes ([`exposed_edge`]):
            // its ends inside one go to its start, and to its end for a
            // range's end; a caret's range stays one.
            let (from, to) = if cut.is_some() {
                let lead = s.key.lead;
                let snap = |at: usize, forward: bool| {
                    if (piece.start..=piece.end).contains(&at) {
                        let local = at.saturating_sub(piece.start).saturating_add(lead);
                        piece
                            .start
                            .saturating_add(exposed_edge(s, local, forward).saturating_sub(lead))
                    } else {
                        at
                    }
                };
                let start = snap(from, false);
                (start, if to == from { start } else { snap(to, true) })
            } else {
                (from, to)
            };
            let cut_line = cut.filter(|c| c.piece == pi).map(|c| c.line);
            let a = from
                .max(piece.start)
                .saturating_sub(piece.start)
                .saturating_add(s.key.lead);
            let b = to.min(piece.end).saturating_sub(piece.start).saturating_add(s.key.lead);
            if s.layout.is_empty() || a == b {
                // An empty line inside the selection shows a sliver; one it
                // ends before, past a line break, none.
                if from <= piece.start && to > piece.end {
                    boxes.push(Bounds {
                        x: s.shift,
                        y: *top,
                        width: 1.0,
                        height: line_height,
                    });
                }
                continue;
            }
            let start = ranges::selection_line(&s.layout, a);
            let end = ranges::selection_line(&s.layout, b.saturating_sub(1)).saturating_add(1);
            for i in start..end.min(cut_line.unwrap_or(s.rows.len())) {
                let Some(row) = s.rows.get(i) else { continue };
                selection_line_boxes(&mut boxes, &s.layout, i, a..b, (s.shift, top + row.top, row.height));
            }
            if let Some(c) = cut.filter(|c| c.piece == pi) {
                self.select_cut(s, c, *top, (a, b), (from, to), &mut boxes);
            }
        }
        boxes
    }

    /// The boxes [`Self::selection`] gives line cut short `c` of `s` (its
    /// top `top`), for its layout's bytes `local` (the paragraph's
    /// `bytes`): over the kept prefix a clamp lays out alone, or each kept
    /// unit a truncation shows, as drawn.
    fn select_cut(
        &self,
        s: &Shaped,
        c: Cut,
        top: f32,
        local: (usize, usize),
        bytes: (usize, usize),
        boxes: &mut Vec<Bounds>,
    ) {
        let Some(r) = s.rows.get(c.line) else { return };
        let (y, height) = (top + r.top, r.height);
        if let Some(k) = c.prefix {
            let Some(ks) = self.shaped.get(&k.hash) else { return };
            let (a, b) = (bytes.0.max(k.start), bytes.1.min(k.end));
            if a >= b {
                return;
            }
            let at = |i: usize| i.saturating_sub(k.start).saturating_add(ks.key.lead);
            selection_line_boxes(boxes, &ks.layout, 0, at(a)..at(b), (c.dx, y, height));
            return;
        }
        let first = boxes.len();
        placed_units(s, c, &self.trims, |bx, shown, px, advance, range| {
            let Some((from, to)) = unit_selection(&s.layout, local, range, (px, advance, shown)) else {
                return;
            };
            let (x0, x1) = (bx + from, bx + to);
            // Next to the last box: one box.
            if boxes.len() > first
                && let Some(last) = boxes.last_mut()
                && (last.x + last.width - x0).abs() < 0.5
            {
                last.width = x1 - last.x;
                return;
            }
            boxes.push(Bounds {
                x: x0,
                y,
                width: (x1 - x0).max(1.0),
                height,
            });
        });
    }

    /// Where `p`'s inline boxes (`Paragraph::boxes`) sit, relative to
    /// the text box, and whether each shows: one on a line a clamp hides,
    /// or that a cut drops on the last line (its place taken by the
    /// ellipsis, or past it), does not (css-overflow-3 §5.1 hides what the
    /// ellipsis replaces, atomic inlines too); one a cut keeps sits where
    /// the kept text closes up.
    pub fn placed_inline_boxes<'p>(
        &mut self,
        p: impl Into<Paragraph<'p>>,
        t: &ResolvedText,
        width: Option<f32>,
    ) -> Vec<PlacedBox> {
        let p = p.into();
        let display = self.cases.get(p, t.case, self.frame);
        let p = display.as_deref().map_or(p, DisplayText::paragraph);
        let laid = self.laid_out(p, t, width);
        let cut = self.cut(p, &laid, t, width);
        let clamp = if t.truncate {
            Some(1)
        } else {
            t.line_clamp.map(usize::from)
        };
        let mut out = Vec::new();
        let mut lines = 0_usize;
        for (pi, (piece, top)) in laid.iter().enumerate() {
            let Some(s) = self.shaped.get(&piece.hash) else {
                continue;
            };
            if s.layout.is_empty() {
                lines = lines.saturating_add(1);
                continue;
            }
            for (li, (line, row)) in s.layout.lines().zip(s.rows.iter()).enumerate() {
                let line_shown = clamp.is_none_or(|c| lines < c);
                lines = lines.saturating_add(1);
                let cut_line = cut.filter(|c| c.piece == pi && c.line == li);
                let dx = cut_line.map_or(s.shift, |c| c.dx);
                // A clamp's line: its kept piece's boxes show where that
                // lays them out (against the line's baseline); the line's
                // others do not.
                if let Some(c) = cut_line
                    && let Some(k) = c.prefix.and_then(|k| self.shaped.get(&k.hash))
                {
                    if let (Some(kl), Some(kr)) = (k.layout.get(0), k.rows.first()) {
                        let r = Row {
                            parley_top: kr.parley_top,
                            parley_baseline: kr.parley_baseline,
                            parley_height: kr.parley_height,
                            ..*row
                        };
                        for item in kl.items() {
                            if let PositionedLayoutItem::InlineBox(b) = item
                                && padding_of(b.id).is_none()
                            {
                                out.push(PlacedBox {
                                    id: b.id,
                                    bounds: Bounds {
                                        x: b.x + dx,
                                        y: top + r.place(b.y),
                                        width: b.width,
                                        height: b.height,
                                    },
                                    shown: line_shown,
                                });
                            }
                        }
                    }
                    for item in line.items() {
                        if let PositionedLayoutItem::InlineBox(b) = item
                            && padding_of(b.id).is_none()
                            && !c.keeps(b.x, b.width, box_range(s, b.id))
                        {
                            out.push(PlacedBox {
                                id: b.id,
                                bounds: Bounds {
                                    x: b.x + dx,
                                    y: top + row.place(b.y),
                                    width: b.width,
                                    height: b.height,
                                },
                                shown: false,
                            });
                        }
                    }
                    continue;
                }
                let mut kept_units = Vec::new();
                if cut_line.is_some() {
                    cut_units(s, &line, &mut kept_units);
                }
                let mut packer = Packer::new(cut_line, &self.trims, &kept_units);
                let mut clusters = None;
                for item in line.items() {
                    match item {
                        PositionedLayoutItem::GlyphRun(run) if cut_line.is_some() => {
                            let mut cx = run.offset();
                            for c in run_clusters(&mut clusters, &run, || run.run().visual_clusters()) {
                                let r = c.text_range();
                                packer.place(cx, c.advance(), (r.start, r.end));
                                cx += c.advance();
                            }
                        }
                        PositionedLayoutItem::GlyphRun(_) => {}
                        PositionedLayoutItem::InlineBox(b) => {
                            let removed = packer.removed;
                            let placed = packer.place(b.x, b.width, box_range(s, b.id));
                            if padding_of(b.id).is_none() {
                                out.push(PlacedBox {
                                    id: b.id,
                                    bounds: Bounds {
                                        x: placed.unwrap_or(b.x - removed) + dx,
                                        y: top + row.place(b.y),
                                        width: b.width,
                                        height: b.height,
                                    },
                                    shown: line_shown && placed.is_some(),
                                });
                            }
                        }
                    }
                }
            }
        }
        // The boxes on lines the clamp hides, never laid out or broken
        // ([`Self::lay_out_into`]): hidden, below what shows.
        if let Some((last, top)) = laid.last() {
            let below = top + self.shaped.get(&last.hash).map_or(t.line_height, |s| height(s, t));
            let from = self.laid_end(last);
            out.extend(
                p.boxes
                    .iter()
                    .filter(|b| b.at >= from && p.content.get(b.at..).is_some_and(|r| r.starts_with(OBJECT)))
                    .map(|b| PlacedBox {
                        id: b.id,
                        bounds: Bounds {
                            x: 0.0,
                            y: below,
                            width: b.width,
                            height: b.height,
                        },
                        shown: false,
                    }),
            );
        }
        out
    }

    /// Where the caret at byte `at` goes by `step` (in a field of `width`),
    /// by the grapheme clusters, words and lines of the laid out text.
    pub fn step(&mut self, content: &str, t: &ResolvedText, width: Option<f32>, at: usize, step: Step) -> usize {
        self.step_in(content.into(), t, width, at, step)
    }

    /// [`Self::step`] in a paragraph with styled runs and inline boxes.
    pub(crate) fn step_in(
        &mut self,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: Option<f32>,
        at: usize,
        step: Step,
    ) -> usize {
        if let Some(display) = self.cases.get(p, t.case, self.frame) {
            let start = display.display(at);
            let end = self.step_display(display.paragraph(), t, width, start, step);
            // Backspace removes one scalar of an ordinary combining sequence;
            // Parley already groups emoji and hard breaks for this operation.
            if step == Step::DeleteBack {
                return display.source_scalar(end, false);
            }
            return display.source(end, end > start);
        }
        self.step_display(p, t, width, at, step)
    }

    /// [`Self::step_once`]; on macOS and iOS a step by the word goes on over
    /// what is between two words, to the next one's end.
    fn step_display(&mut self, p: Paragraph<'_>, t: &ResolvedText, width: Option<f32>, at: usize, step: Step) -> usize {
        let by_word = matches!(
            step,
            Step::WordLeft | Step::WordRight | Step::DeleteWordBack | Step::DeleteWordForward
        );
        let mut from = at;
        loop {
            let to = self.step_once(p, t, width, from, step);
            let crossed = p.content.get(from.min(to)..from.max(to)).unwrap_or_default();
            if to == from || !(by_word && crate::edit::APPLE) || crossed.chars().any(char::is_alphanumeric) {
                return to;
            }
            from = to;
        }
    }

    fn step_once(&mut self, p: Paragraph<'_>, t: &ResolvedText, width: Option<f32>, at: usize, step: Step) -> usize {
        let content = p.content;
        let laid = self.laid_out_whole(p, t, width);
        let Some(pi) = laid.iter().position(|(p, _)| at <= p.end).or(laid.len().checked_sub(1)) else {
            return at;
        };
        let Some((piece, top)) = laid.get(pi).copied() else {
            return at;
        };
        let Some(s) = self.shaped.get(&piece.hash) else {
            return at;
        };
        let layout = &s.layout;
        let local = at.saturating_sub(piece.start).min(s.content.len());
        let here = Selection::from_byte_index(layout, local, Affinity::Downstream);
        let len = s.content.len();
        let rtl = layout.is_rtl();
        let prev_piece = || pi.checked_sub(1).and_then(|i| laid.get(i)).map(|(p, _)| p.end);
        let next_piece = || laid.get(pi.saturating_add(1)).map(|(p, _)| p.start);
        let moved = |sel: Selection| piece.start.saturating_add(sel.focus().index());
        // Past a piece's first or last byte, a step lands in the one beside it.
        let back = |to: usize| if to == at { prev_piece().unwrap_or(at) } else { to };
        let forward = |to: usize| if to == at { next_piece().unwrap_or(at) } else { to };
        match step {
            Step::Left if rtl => forward(moved(here.previous_visual(layout, false))),
            Step::Right if rtl => back(moved(here.next_visual(layout, false))),
            Step::Left => back(moved(here.previous_visual(layout, false))),
            Step::Right => forward(moved(here.next_visual(layout, false))),
            Step::WordLeft => back(moved(here.previous_visual_word(layout, false))),
            Step::WordRight => forward(moved(here.next_visual_word(layout, false))),
            Step::LineStart => moved(here.line_start(layout, false)),
            Step::LineEnd => moved(here.line_end(layout, false)),
            Step::Up | Step::Down => {
                let up = step == Step::Up;
                let moved_in = moved(here.move_lines(layout, if up { -1 } else { 1 }, false));
                let line = ParleyCursor::from_byte_index(layout, local, Affinity::Downstream).geometry(layout, 1.0);
                let first = layout
                    .get(0)
                    .is_none_or(|l| (crate::convert::f64_to_f32(line.y0) - l.metrics().block_min_coord).abs() < 0.5);
                let last = layout
                    .lines()
                    .next_back()
                    .is_none_or(|l| (crate::convert::f64_to_f32(line.y1) - l.metrics().block_max_coord).abs() < 0.5);
                let leaves = if up { first } else { last };
                if !leaves {
                    return moved_in;
                }
                // Into the piece above or below, at the same x.
                let x = crate::convert::f64_to_f32(line.x0) + s.shift;
                let y = if up { top - 0.5 } else { top + height(s, t) + 0.5 };
                if (up && pi == 0) || (!up && pi.saturating_add(1) >= laid.len()) {
                    return if up { 0 } else { content.len() };
                }
                self.hit_display(p, t, width, x, y)
            }
            Step::DeleteBack => {
                if local == 0 {
                    return prev_piece().unwrap_or(0);
                }
                let [before, _] = here.focus().logical_clusters(layout);
                match before {
                    Some(c) if c.is_emoji() || c.is_hard_line_break() => {
                        piece.start.saturating_add(c.text_range().start)
                    }
                    _ => s
                        .content
                        .get(..local)
                        .and_then(|b| b.char_indices().next_back())
                        .map_or(at, |(i, _)| piece.start.saturating_add(i)),
                }
            }
            Step::DeleteForward => {
                if local >= len {
                    return next_piece().unwrap_or(at);
                }
                let [_, after] = here.focus().logical_clusters(layout);
                after.map_or(at, |c| piece.start.saturating_add(c.text_range().end))
            }
            Step::DeleteWordBack => {
                if local == 0 {
                    return prev_piece().unwrap_or(0);
                }
                piece
                    .start
                    .saturating_add(here.focus().previous_logical_word(layout).index())
            }
            Step::DeleteWordForward => {
                if local >= len {
                    return next_piece().unwrap_or(at);
                }
                piece
                    .start
                    .saturating_add(here.focus().next_logical_word(layout).index())
            }
        }
    }

    /// Keep `p` shaped as [`TextSystem::draw`] would at `width`, drawing
    /// nothing: a paragraph laid out just outside its clip (a virtual list's
    /// prefetched rows) is in use, so it is not shaped again when it
    /// scrolls in (ADR-0008's two-frame rule, ADR-0014).
    pub fn keep<'p>(&mut self, p: impl Into<Paragraph<'p>>, t: &ResolvedText, width: Option<f32>) {
        let p = p.into();
        let display = self.cases.get(p, t.case, self.frame);
        let p = display.as_deref().map_or(p, DisplayText::paragraph);
        let mut laid = std::mem::take(&mut self.scratch.laid);
        self.lay_out_into(p, t, width, laid.reuse());
        self.scratch.laid = laid;
    }

    /// Draw `p` in style `t` with its box's top-left at `origin` (logical
    /// pixels), every colour's alpha times `opacity`.
    ///
    /// Drawn again (a hover, a scroll) it allocates nothing once warm: the
    /// glyphs go straight into the target's items, and what it works in
    /// (the pieces, a line's runs, the glyphs an underline skips, the
    /// gaps, the lines and backgrounds held until the glyphs are down) is
    /// scratch the system keeps (`DrawScratch`).
    pub fn draw<'p>(
        &mut self,
        target: &mut Target<'_>,
        p: impl Into<Paragraph<'p>>,
        t: &ResolvedText,
        width: Option<f32>,
        origin: (f32, f32),
        opacity: f32,
    ) {
        self.draw_with_marks(target, p.into(), t, width, origin, opacity, (&[], 0.0, None), None);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "draw's inputs and the cached annotation fragments"
    )]
    pub(crate) fn draw_with_marks(
        &mut self,
        target: &mut Target<'_>,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: Option<f32>,
        origin: (f32, f32),
        opacity: f32,
        mut marks: (&[MarkFragment], f32, Option<&mut Vec<Item>>),
        shades: Option<Shades<'_>>,
    ) {
        let mut sc = std::mem::take(&mut self.scratch);
        let display = self.cases.get(p, t.case, self.frame);
        // Another case's text has offsets of its own.
        let shades = shades.filter(|_| display.is_none());
        let p = display.as_deref().map_or(p, DisplayText::paragraph);
        self.lay_out_into(p, t, width, sc.laid.reuse());
        let laid = &sc.laid.buf;
        let cut = self.cut(p, laid, t, width);
        let trims = std::mem::take(&mut self.trims);
        let ellipsis = cut.map(|_| self.piece(Paragraph::from(ELLIPSIS), t, 0, ELLIPSIS.len()));
        self.drawn.buf.extend(
            laid.iter()
                .map(|(piece, _)| piece.hash)
                .chain(ellipsis)
                .chain(cut.and_then(|c| c.probe))
                .chain(cut.and_then(|c| c.prefix.map(|k| k.hash))),
        );
        if let Some(e) = ellipsis {
            self.break_piece(e, Breaking::ONE_LINE);
        }
        let runs = p.runs;
        let style_of = |brush: u32| brush.checked_sub(1).and_then(|i| runs.get(usize::try_from(i).ok()?));
        let scale = target.scale;
        // Hinted below 2x, as Chrome's FreeType and DirectWrite text is;
        // on macOS Chrome's CoreText text is not hinted, and so not ours.
        let hinted = scale < 2.0 && !cfg!(target_os = "macos");
        // ADR-0020: on Linux at 1× glyph origins round to whole pixels, as Chrome does there.
        let whole = self.whole_origins && (scale - 1.0).abs() < f32::EPSILON;
        // Where a glyph's origin goes, device x: a whole pixel and the
        // quarter past it, the ellipsis's as the text's.
        let snap = |x: f32| if whole { (x.round(), 0) } else { quarter(x) };
        let visible = target.cull;
        let clamp = if t.truncate {
            Some(1)
        } else {
            t.line_clamp.map(usize::from)
        };
        // Whether any line has a background or a decoration to find.
        let styled = !t.decorations.is_empty()
            || runs
                .iter()
                .any(|r| r.background.is_some() || !r.text.decorations.is_empty());
        // The ascent of each paragraph decorating box's primary font, where
        // it is not the paragraph's own (a struck serif heading around a
        // monospace paragraph): where its line-through sits (Blink's
        // decorating box), read from a probe shaped in that font.
        let boxes = sc.boxes.reuse();
        t.decorations.collect(boxes);
        let paragraph_underline = boxes.iter().any(|d| d.lines.underline());
        let mut box_dashes = false;
        let through_ascents = sc.ascents.reuse();
        for d in boxes.iter() {
            box_dashes |= is_dash(d.style);
            let mut ascent = None;
            let own_font = (d.size, d.family, d.weight, d.italic) == (t.size, t.family, t.weight, t.italic);
            if d.lines.line_through() && !own_font {
                let font = d.font_in(t);
                let probe = self.piece(Paragraph::from(PROBE), &font, 0, PROBE.len());
                self.break_piece(probe, Breaking::ONE_LINE);
                self.drawn.buf.push(probe);
                ascent = self
                    .shaped
                    .get(&probe)
                    .and_then(|s| s.layout.root_span_metrics())
                    .map(|m| m.ascent);
            }
            through_ascents.push(ascent);
        }
        let mut shown = 0_usize;
        'pieces: for (pi, (piece, top)) in laid.iter().enumerate() {
            let Some(s) = self.shaped.get(&piece.hash) else {
                continue;
            };
            let layout = &s.layout;
            if layout.is_empty() {
                shown = shown.saturating_add(1);
                continue;
            }
            // Each piece of a paragraph is one of its hard lines.
            let shades = shades
                .as_ref()
                .and_then(|s| s.line(pi, piece.start, piece.end, laid.len()));
            for (li, (line, row)) in layout.lines().zip(s.rows.iter()).enumerate() {
                if clamp.is_some_and(|c| shown >= c) {
                    break 'pieces;
                }
                shown = shown.saturating_add(1);
                let cut_line = cut.filter(|c| c.piece == pi && c.line == li);
                // A clamp's line is drawn from what it keeps, laid out as a
                // line of its own ([`Apart::Kept`]), on the line's baseline;
                // a truncated line is closed up as it is cut ([`Packer`]).
                let kept = cut_line.and_then(|c| c.prefix).and_then(|k| {
                    let ks = self.shaped.get(&k.hash)?;
                    Some((ks, ks.layout.get(0)?, k))
                });
                let (s, line, piece, pack) = match kept {
                    Some((ks, kl, k)) => (ks, kl, k, None),
                    None => (s, line, *piece, cut_line),
                };
                // A truncated line's units: its clusters go as they do.
                let cut_line_units = sc.units.reuse();
                if pack.is_some() {
                    cut_units(s, &line, cut_line_units);
                }
                let m = line.metrics();
                let line_top = top + row.top;
                // A long text in a scroll container: only the lines in view
                // cost anything; a line's ink may reach past its box, so it
                // counts as shown a line's height either side.
                if let Some(v) = visible {
                    let above = origin.1 + line_top - m.line_height;
                    let below = origin.1 + line_top + m.line_height * 2.0;
                    if below < v.y || above > v.bottom() {
                        continue;
                    }
                }
                // Blink lays decorations out on the unrounded baseline.
                let line_base = origin.1 + line_top + row.baseline;
                let device = if t.input_line.is_some() {
                    input_baseline(line_base, scale)
                } else {
                    baseline(line_base, scale)
                };
                let base = device / scale;
                // A cut line is placed with its ellipsis (css-overflow-4).
                let x0 = origin.0 + cut_line.map_or(s.shift, |c| c.dx);
                let index = u32::try_from(shown.saturating_sub(1)).unwrap_or(u32::MAX);
                let at = marks.0.partition_point(|m| m.rect.line < index);
                let mark_line = marks.0.get(at..).unwrap_or_default();
                let mark_line = mark_line
                    .get(..mark_line.partition_point(|m| m.rect.line == index))
                    .unwrap_or_default();
                let mark_underlines = mark_line.iter().any(|m| m.line.is_some_and(|d| d.lines.underline()));
                let decorates = styled || mark_line.iter().any(|m| m.line.is_some());
                // Chrome paints a line's run backgrounds, then its
                // underlines, under its glyphs, and its line-throughs over
                // them: the backgrounds and lines are found first, from the
                // glyphs' places, and put down before any glyph, which so
                // go into the target once and are never moved.
                if decorates {
                    let groups = sc.groups.reuse();
                    // The glyphs an underline skips the ink of, by their group
                    // (in the order of the groups).
                    let inked = sc.inked.reuse();
                    // Whether the next run's stretch may join the one
                    // before: not across an atomic inline, which CSS
                    // decorates no line through.
                    let mut joins = true;
                    let mut clusters = None;
                    let mut packer = Packer::new(pack, &trims, &sc.units.buf);
                    for item in line.items() {
                        match item {
                            PositionedLayoutItem::GlyphRun(run) => {
                                let brush = run.style().brush;
                                let own = style_of(brush);
                                let face = self.fonts.face(run.run().font());
                                let axes = self
                                    .fonts
                                    .axes(run.run().normalized_coords().iter().map(|c| c.to_bits()));
                                let mut end = run.offset() - packer.removed;
                                let mut whole_run = true;
                                // Under a line: the paragraph's (which no run
                                // takes off) or the run's own.
                                let skips = paragraph_underline
                                    || mark_underlines
                                    || own.is_some_and(|r| r.text.decorations.underline());
                                let skew = run.run().synthesis().skew().map_or(0.0, |d| d.to_radians().tan());
                                let ink_from = inked.len();
                                // The left edge of its first cluster kept.
                                let mut first = None;
                                let mut any = false;
                                // Where each cluster starts, and where each
                                // glyph's pen is (a ligature's glyphs are its
                                // first cluster's).
                                let (mut cx, mut gx) = (run.offset(), run.offset());
                                for c in run_clusters(&mut clusters, &run, || run.run().visual_clusters()) {
                                    any = true;
                                    let advance = c.advance();
                                    let r = c.text_range();
                                    let shift = packer.removed;
                                    let placed = packer.place(cx, advance, (r.start, r.end));
                                    let kept = placed.is_some();
                                    let trim = pack.map_or(0.0, |_| trim_of(&trims, r.end));
                                    // Skip-ink leaves CJK alone.
                                    let cjk = skips
                                        && s.content
                                            .get(c.text_range())
                                            .and_then(|t| t.chars().next())
                                            .is_some_and(ink::cjk);
                                    for g in c.glyphs() {
                                        if kept && skips && !cjk && !self.fonts.is_color(face, g.id) {
                                            // Its group is known once the run's is pushed.
                                            inked.push((
                                                usize::MAX,
                                                Inked {
                                                    font: face,
                                                    glyph: g.id,
                                                    axes,
                                                    size: run.run().font_size(),
                                                    skew,
                                                    x: x0 + gx - shift + g.x,
                                                    dy: (g.y + run.baseline()) - m.baseline,
                                                },
                                            ));
                                        }
                                        gx += g.advance;
                                    }
                                    if let Some(px) = placed {
                                        first.get_or_insert(px);
                                        end = px + advance - trim;
                                    } else {
                                        whole_run = false;
                                    }
                                    cx += advance;
                                }
                                // A run the cut left nothing of has no box:
                                // no background or line behind the ellipsis.
                                if any && first.is_none() {
                                    continue;
                                }
                                let start = first.unwrap_or(end);
                                let span = run.span_metrics();
                                let mut group = Group {
                                    brush,
                                    x: x0 + start,
                                    width: end - start,
                                    ink: (x0 + start, end - start),
                                    ascent: span.ascent,
                                    descent: span.descent,
                                };
                                // A run's padding is letter spacing after the
                                // character before it and after its last one
                                // (`Self::shape`): its box, not its ink, and not
                                // the box of the text before it.
                                if let Some(r) = own {
                                    let range = run.run().text_range();
                                    let local = |i: usize| i.saturating_sub(piece.start).saturating_add(s.key.lead);
                                    let (left, right) = (r.padding.left, r.padding.right);
                                    if right > 0.0
                                        && whole_run
                                        && r.range.end <= piece.end
                                        && range.end == local(r.range.end)
                                    {
                                        group.ink.1 = (group.ink.1 - right).max(0.0);
                                    }
                                    if left > 0.0
                                        && r.range.start > piece.start
                                        && range.start == local(r.range.start)
                                        && let Some(before) = groups.last_mut()
                                    {
                                        before.width = (before.width - left).max(0.0);
                                        before.ink.1 = (before.ink.1 - left).max(0.0);
                                        group.x -= left;
                                        group.width += left;
                                    }
                                }
                                push_group(groups, group, joins);
                                joins = true;
                                let at = groups.len().saturating_sub(1);
                                for i in inked.get_mut(ink_from..).unwrap_or_default() {
                                    i.0 = at;
                                }
                            }
                            PositionedLayoutItem::InlineBox(b) => {
                                match (padding_of(b.id), packer.place(b.x, b.width, box_range(s, b.id))) {
                                    // A run's padding, where the cut keeps it.
                                    (Some(index), Some(bx)) => {
                                        let r = runs.get(usize::try_from(index).unwrap_or(usize::MAX));
                                        let size = r.map_or(t.size, |r| r.text.size);
                                        push_group(
                                            groups,
                                            Group {
                                                brush: index.saturating_add(1),
                                                x: x0 + bx,
                                                width: b.width,
                                                ink: (x0 + bx, 0.0),
                                                ascent: size * 0.97,
                                                descent: size * 0.24,
                                            },
                                            true,
                                        );
                                    }
                                    (Some(_), None) => {}
                                    (None, _) => joins = false,
                                }
                            }
                        }
                    }
                    // CSS decorates no hanging space at a line's end.
                    if let Some(last) = groups.last_mut() {
                        last.width = (last.width - m.hanging_advance).max(0.0);
                        last.ink.1 = (last.ink.1 - m.hanging_advance).max(0.0);
                    }
                    // The paragraph's primary font's ascent: a line-through
                    // declared by a box of its font is placed by it.
                    let root_ascent = layout.root_span_metrics().map(|m| m.ascent);
                    let backgrounds = sc.backgrounds.reuse();
                    sc.under.clear();
                    sc.through.clear();
                    let mut lines = Decorator {
                        fonts: &mut self.fonts,
                        inked,
                        cuts: &mut sc.cuts,
                        pieces: &mut sc.segments,
                        under: &mut sc.under,
                        through: &mut sc.through,
                        base: line_base,
                        scale,
                    };
                    let line_start = groups.first().map_or(origin.0, |g| g.ink.0);
                    if box_dashes {
                        let first = groups.iter().find(|g| g.ink.1 > 0.0).map_or(line_start, |g| g.ink.0);
                        let last = groups
                            .iter()
                            .rfind(|g| g.ink.1 > 0.0)
                            .map_or(first, |g| g.ink.0 + g.ink.1);
                        for (di, d) in sc.boxes.buf.iter().enumerate() {
                            let ascent = sc.ascents.buf.get(di).copied().flatten().or(root_ascent);
                            lines.box_lines(groups, d, opacity, (first, last), ascent);
                        }
                    }
                    let mut run_start = line_start;
                    let mut last_brush = None;
                    for (gi, g) in groups.iter().enumerate() {
                        let own = style_of(g.brush);
                        let ink = g.ink;
                        if last_brush != Some(g.brush) {
                            run_start = ink.0;
                            last_brush = Some(g.brush);
                        }
                        if ink.1 > 0.0 {
                            // CSS draws a decoration by the box that declares it
                            // (Blink's decorating box), over all it holds: the
                            // paragraph's (its own or an enclosing box's) in
                            // that box's colour and by its font under every
                            // run, which cannot take it off; a run's own,
                            // declared besides, by the run's font over the run.
                            // Each box's lines, outermost first.
                            let boxes = if box_dashes { &[][..] } else { sc.boxes.buf.as_slice() };
                            for (di, d) in boxes.iter().enumerate() {
                                let pattern = DecorationPattern::unfitted(d.style, line_start);
                                if d.lines.underline() {
                                    lines.underline(gi..gi.saturating_add(1), d, opacity, ink, pattern);
                                }
                                if d.lines.line_through() {
                                    // The declaring box's primary font's.
                                    let ascent = sc
                                        .ascents
                                        .buf
                                        .get(di)
                                        .copied()
                                        .flatten()
                                        .or(root_ascent)
                                        .unwrap_or(g.ascent);
                                    lines.line_through(g.ascent, ascent, d, opacity, ink, pattern);
                                }
                            }
                            if let Some(r) = own {
                                r.text.decorations.collect(sc.own.reuse());
                            }
                            for d in own.iter().flat_map(|_| sc.own.buf.iter()) {
                                let pattern = DecorationPattern::fit(d, ink.0, ink.0 + ink.1, run_start, scale);
                                if d.lines.underline() {
                                    lines.underline(gi..gi.saturating_add(1), d, opacity, ink, pattern);
                                }
                                if d.lines.line_through() {
                                    lines.line_through(g.ascent, g.ascent, d, opacity, ink, pattern);
                                }
                            }
                        } else if cut_line.is_some() {
                            // Padding alone, its run cut away.
                            continue;
                        }
                        if let Some(run) = own
                            && let Some(bg) = run.background
                        {
                            let top = base - g.ascent - run.padding.top;
                            backgrounds.push((
                                Bounds {
                                    x: g.x,
                                    y: top,
                                    width: g.width,
                                    height: base + g.descent + run.padding.bottom - top,
                                },
                                run.radius,
                                bg.opacity(opacity),
                            ));
                        }
                    }
                    for &(b, radius, color) in backgrounds.iter() {
                        target.fill_rounded(b, radius, color);
                    }
                    lines.under.record(target);
                }
                let mut clusters = None;
                let mut packer = Packer::new(pack, &trims, &sc.units.buf);
                for item in line.items() {
                    let run = match item {
                        PositionedLayoutItem::GlyphRun(run) => run,
                        PositionedLayoutItem::InlineBox(b) => {
                            packer.place(b.x, b.width, box_range(s, b.id));
                            continue;
                        }
                    };
                    let style = style_of(run.style().brush).map_or(t, |r| &r.text);
                    let color = style.color.opacity(opacity);
                    let face = self.fonts.face(run.run().font());
                    let axes = self
                        .fonts
                        .axes(run.run().normalized_coords().iter().map(|c| c.to_bits()));
                    let synthesis = run.run().synthesis();
                    let ppem = run.run().font_size() * scale;
                    let skew = synthesis
                        .skew()
                        .map_or(0, |d| i8::try_from(f32_to_i32(d.round())).unwrap_or(0));
                    // Whole clusters kept or dropped; a ligature's
                    // glyphs are its first cluster's.
                    let (mut cx, mut x) = (run.offset(), run.offset());
                    for c in run_clusters(&mut clusters, &run, || run.run().visual_clusters()) {
                        let advance = c.advance();
                        let r = c.text_range();
                        let shift = packer.removed;
                        let kept = packer.place(cx, advance, (r.start, r.end)).is_some();
                        cx += advance;
                        let color = shades
                            .and_then(|l| l.at(r.start.saturating_sub(s.key.lead)))
                            .map_or(color, |c| c.opacity(opacity));
                        for g in c.glyphs() {
                            if !kept {
                                x += g.advance;
                                continue;
                            }
                            let gx = (x0 + x - shift + g.x) * scale;
                            let gy = device + ((g.y + run.baseline()) - m.baseline) * scale;
                            let (px, bin) = snap(gx);
                            let mut flags = 0;
                            if hinted {
                                flags |= GlyphKey::HINTED;
                            }
                            if synthesis.embolden() {
                                flags |= GlyphKey::EMBOLDEN;
                            }
                            if self.fonts.is_color(face, g.id) {
                                flags |= GlyphKey::COLOR;
                            }
                            target.items.push(Item::Glyph {
                                key: GlyphKey {
                                    font: face,
                                    glyph: g.id,
                                    ppem: ppem.to_bits(),
                                    axes,
                                    bin,
                                    flags,
                                    skew,
                                },
                                x: f32_to_i32(px),
                                y: f32_to_i32(gy.round()),
                                color,
                            });
                            x += g.advance;
                        }
                    }
                }
                // Chrome decorates no ellipsis, not even under a line the
                // block declares (measured, Chrome 145).
                if let (Some(c), Some(e)) = (cut_line, ellipsis) {
                    let ex = origin.0 + c.ellipsis_at;
                    if let Some(es) = self.shaped.get(&e) {
                        for eline in es.layout.lines() {
                            for item in eline.items() {
                                let PositionedLayoutItem::GlyphRun(run) = item else {
                                    continue;
                                };
                                let face = self.fonts.face(run.run().font());
                                let axes = self
                                    .fonts
                                    .axes(run.run().normalized_coords().iter().map(|c| c.to_bits()));
                                let ppem = run.run().font_size() * scale;
                                let mut x = run.offset();
                                for g in run.glyphs() {
                                    let (px, bin) = snap((ex + x + g.x) * scale);
                                    target.items.push(Item::Glyph {
                                        key: GlyphKey {
                                            font: face,
                                            glyph: g.id,
                                            ppem: ppem.to_bits(),
                                            axes,
                                            bin,
                                            flags: if hinted { GlyphKey::HINTED } else { 0 },
                                            skew: 0,
                                        },
                                        x: f32_to_i32(px),
                                        y: f32_to_i32(device),
                                        color: t.color.opacity(opacity),
                                    });
                                    x += g.advance;
                                }
                            }
                        }
                    }
                }
                if decorates {
                    sc.through.record(target);
                    sc.under.clear();
                    sc.through.clear();
                    let mut lines = Decorator {
                        fonts: &mut self.fonts,
                        inked: &sc.inked.buf,
                        cuts: &mut sc.cuts,
                        pieces: &mut sc.segments,
                        under: &mut sc.under,
                        through: &mut sc.through,
                        base: line_base,
                        scale,
                    };
                    // Text backed by a glyph mask paints mark lines over
                    // the finished mask, in their own colours.
                    let mut annotation_target = Target {
                        items: marks.2.as_deref_mut().unwrap_or(&mut *target.items),
                        scale,
                        size: target.size,
                        cull: target.cull,
                        snap: target.snap,
                    };
                    for mark in mark_line {
                        let Some(d) = mark.line else { continue };
                        let x = marks.1 + mark.rect.bounds.x;
                        let width = mark.rect.bounds.width;
                        let pattern = DecorationPattern::fit(&d, x, x + width, x, scale);
                        let groups = 0..sc.groups.buf.len();
                        if d.lines.underline() {
                            lines.underline(groups, &d, opacity, (x, width), pattern);
                        }
                        if d.lines.line_through() {
                            let ascent = layout.root_span_metrics().map_or(t.size, |m| m.ascent);
                            lines.line_through(ascent, ascent, &d, opacity, (x, width), pattern);
                        }
                        lines.under.record(&mut annotation_target);
                        lines.through.record(&mut annotation_target);
                        lines.under.clear();
                        lines.through.clear();
                    }
                }
            }
        }
        self.trims = trims;
        self.scratch = sc;
    }

    /// Forget the shaped text the last frames did not use; call once per frame.
    pub fn end_frame(&mut self) {
        let frame = self.frame;
        let pinned = &self.pinned;
        self.cases.end_frame(frame);
        self.shaped
            .retain(|hash, s| frame.saturating_sub(s.used) < 2 || pinned.contains_key(hash));
        self.fits.retain(|_, f| frame.saturating_sub(f.1) < 2);
        self.bound_apart();
        self.bound_hidden();
        self.frame = frame.saturating_add(1);
        self.drawn.clear();
        self.drawn.trim();
        self.family_names.trim();
        self.scratch.trim();
        TextDecorations::sweep();
    }

    /// Keep the pieces shaped apart ([`Apart`]) to a bound that follows
    /// the working set (what this frame drew, and what retained chunks
    /// show: pinned): at most [`APART_MAX`], or twice the working set if
    /// more. Past it, the least recently used of the rest go; the working
    /// set never does, so what shows is never shaped again (a frame that
    /// draws nothing new, its chunks retained, keeps them too).
    fn bound_apart(&mut self) {
        let frame = self.frame;
        let pinned = &self.pinned;
        let (mut apart, mut used) = (0_usize, 0_usize);
        for (h, s) in self.shaped.iter().filter(|(_, s)| s.key.apart != Apart::No) {
            apart = apart.saturating_add(1);
            if s.used >= frame || pinned.contains_key(h) {
                used = used.saturating_add(1);
            }
        }
        let bound = APART_MAX.max(used.saturating_mul(2));
        let Some(over) = apart.checked_sub(bound).filter(|&n| n > 0) else {
            return;
        };
        let mut old = std::mem::take(&mut self.apart_order);
        old.clear();
        old.extend(
            self.shaped
                .iter()
                .filter(|(h, s)| s.key.apart != Apart::No && s.used < frame && !pinned.contains_key(*h))
                .map(|(h, s)| (s.used, *h)),
        );
        old.sort_unstable();
        for (_, h) in old.iter().take(over) {
            self.shaped.remove(h);
        }
        self.apart_order = old;
    }

    /// Keep the texts whose hidden lines are kept ([`access::HiddenLines`])
    /// to a bound that follows the working set (the texts this frame
    /// read): at most [`HIDDEN_MAX`], or twice the working set if more.
    /// Past it, the least recently read of the rest go; the working set
    /// never does, so fields read by turns are never cut again.
    fn bound_hidden(&mut self) {
        let frame = self.frame;
        let used = self.hidden_lines.values().filter(|h| h.used >= frame).count();
        let bound = HIDDEN_MAX.max(used.saturating_mul(2));
        let Some(over) = self.hidden_lines.len().checked_sub(bound).filter(|&n| n > 0) else {
            return;
        };
        let mut old = std::mem::take(&mut self.hidden_order);
        old.clear();
        old.extend(
            self.hidden_lines
                .iter()
                .filter(|(_, h)| h.used < frame)
                .map(|(k, h)| (h.used, *k)),
        );
        old.sort_unstable();
        for (_, k) in old.iter().take(over) {
            self.hidden_lines.remove(k);
        }
        self.hidden_order = old;
    }

    /// The pieces [`TextSystem::draw`] drew since last asked: what a paint
    /// chunk just recorded shows (a new chunk's; one recorded again takes
    /// them with [`TextSystem::swap_drawn`]). Copied out at their length:
    /// the system's room, sized by the most any chunk drew, stays here.
    pub fn take_drawn(&mut self) -> Vec<u64> {
        let pieces = self.drawn.buf.clone();
        self.drawn.clear();
        pieces
    }

    /// Forget the pieces drawn since last asked, keeping their room.
    pub fn clear_drawn(&mut self) {
        self.drawn.clear();
    }

    /// Keep shaped the pieces drawn since last asked ([`TextSystem::pin`]).
    pub fn pin_drawn(&mut self) {
        for p in &self.drawn.buf {
            let n = self.pinned.entry(*p).or_insert(0);
            *n = n.saturating_add(1);
        }
    }

    /// The pieces drawn since last asked, copied into `kept` (a chunk
    /// recorded again: what it showed before), whose room is reused: a
    /// chunk's room is the most it ever drew, never another chunk's (a
    /// hovered row recorded after a 10k-piece textarea keeps a row's).
    pub fn swap_drawn(&mut self, kept: &mut Vec<u64>) {
        kept.clear();
        kept.extend_from_slice(&self.drawn.buf);
        self.drawn.clear();
    }

    /// Keep `pieces` shaped while a retained chunk shows them: a chunk
    /// recorded again (a hover) shapes nothing again (ADR-0016).
    pub fn pin(&mut self, pieces: &[u64]) {
        for p in pieces {
            let n = self.pinned.entry(*p).or_insert(0);
            *n = n.saturating_add(1);
        }
    }

    /// Let go of `pieces` pinned by [`TextSystem::pin`].
    pub fn unpin(&mut self, pieces: &[u64]) {
        for p in pieces {
            if let Some(n) = self.pinned.get_mut(p) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    self.pinned.remove(p);
                }
            }
        }
    }

    /// Detach the worker's pass-local shapes and clamp caches, including
    /// their capacity. The caller frees them after unlocking its idle slot.
    pub(crate) fn forget_shaped(&mut self) -> impl Sized + use<> {
        self.frame = self.frame.saturating_add(1);
        (
            std::mem::take(&mut self.shaped),
            std::mem::take(&mut self.cases),
            std::mem::take(&mut self.fits),
            std::mem::take(&mut self.hidden_lines),
        )
    }

    /// Pieces of text held shaped.
    pub(crate) fn footprint(&self) -> usize {
        self.shaped.len()
    }

    /// Pieces shaped since this was last asked: a resize or a re-layout
    /// reshapes nothing, a keystroke reshapes the piece it changed.
    pub fn take_shaped(&mut self) -> u64 {
        std::mem::take(&mut self.shapes)
    }

    /// Count `n` pieces another thread's text system shaped for this frame.
    pub(crate) fn add_shaped(&mut self, n: u64) {
        self.shapes = self.shapes.saturating_add(n);
    }

    /// What a renderer's [`Glyphs`] lacks to draw what this system laid out
    /// since the last update: the faces and coordinate sets interned since,
    /// and the settings when they changed (everything when `all`, for a
    /// renderer made anew).
    pub fn glyph_update(&mut self, all: bool) -> GlyphUpdate {
        let (faces, axes) = self.fonts.glyph_tables(all);
        let settings = (all || self.sent_generation != Some(self.generation)).then(|| GlyphSettings {
            settings: self.settings,
            gamma: self.gamma,
            table: std::sync::Arc::clone(&self.table),
            generation: self.generation,
        });
        self.sent_generation = Some(self.generation);
        GlyphUpdate { faces, axes, settings }
    }

    /// A renderer's glyph tables, up to everything this system has interned
    /// (a renderer of its own: tests, a capture aside). Updates sent before
    /// are unaffected.
    #[must_use]
    pub fn glyphs(&mut self) -> Glyphs {
        let sent = self.sent_generation;
        let saved = self.fonts.sent_tables();
        let mut glyphs = Glyphs::new(
            self.settings,
            self.gamma,
            std::sync::Arc::clone(&self.table),
            self.generation,
        );
        glyphs.apply(self.glyph_update(true));
        self.fonts.restore_sent(saved);
        self.sent_generation = sent;
        glyphs
    }
}

/// What a renderer's [`Glyphs`] must take in to draw a commit's glyphs
/// (ADR-0015: sent with it, behind `Arc`s; font files are shared, never copied).
#[derive(Clone, Default)]
pub struct GlyphUpdate {
    pub(crate) faces: Vec<parley::FontData>,
    pub(crate) axes: Vec<Vec<i16>>,
    pub(crate) settings: Option<GlyphSettings>,
}

impl std::fmt::Debug for GlyphUpdate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GlyphUpdate")
            .field("faces", &self.faces.len())
            .field("axes", &self.axes.len())
            .field("settings", &self.settings.as_ref().map(|s| s.generation))
            .finish()
    }
}

impl GlyphUpdate {
    /// Nothing to take in.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.faces.is_empty() && self.axes.is_empty() && self.settings.is_none()
    }

    /// Add what `later`, made after this one, has.
    pub(crate) fn append(&mut self, later: Self) {
        self.faces.extend(later.faces);
        self.axes.extend(later.axes);
        self.settings = later.settings.or(self.settings.take());
    }
}

/// The settings glyphs are drawn with, as of a generation.
#[derive(Clone)]
pub(crate) struct GlyphSettings {
    pub(crate) settings: TextSettings,
    pub(crate) gamma: GammaParams,
    pub(crate) table: std::sync::Arc<MaskGamma>,
    pub(crate) generation: u64,
}

/// The last shown line of a paragraph cut short: which piece and line,
/// what of it is kept, the kept text's width (closed up by [`Packer`], or
/// laid out alone), where the line goes in the box (its x in the box is
/// Parley's, closed up, plus `dx`, in place of the piece's alignment
/// shift), where the ellipsis starts in the box, its width, and the pieces
/// a line clamp shapes apart ([`Apart`]), kept shaped while the paragraph
/// is drawn.
#[derive(Clone, Copy, Debug)]
struct Cut {
    piece: usize,
    line: usize,
    keep: Keep,
    kept: f32,
    dx: f32,
    ellipsis_at: f32,
    ellipsis: f32,
    probe: Option<u64>,
    /// What a clamp keeps, shaped apart as a line of its own and drawn in
    /// the line's place ([`Apart::Kept`]): its bytes in the paragraph.
    prefix: Option<Piece>,
}

/// The padding of a dropped run the kept unit ending at byte `end` holds
/// in its advance, taken out of the kept text (else 0), of `trims`: what
/// a truncation drops of the runs kept units hold padding for
/// ([`TextSystem::trims`]), sorted by byte.
fn trim_of(trims: &[(usize, f32)], end: usize) -> f32 {
    let from = trims.partition_point(|t| t.0 < end);
    trims
        .get(from..)
        .map_or(0.0, |rest| rest.iter().take_while(|t| t.0 == end).map(|t| t.1).sum())
}

/// One unit of a cut line ([`units`]): its x and advance, whether it is
/// whitespace, its bytes, the left padding it holds of the runs starting
/// where it ends, the first unit of those runs, and the unit holding its
/// run's padding (indices in visual order).
#[derive(Clone, Copy, Debug)]
struct Unit {
    x: f32,
    advance: f32,
    space: bool,
    range: (usize, usize),
    pad: f32,
    next: Option<usize>,
    owner: Option<usize>,
}

/// A cut line's units in visual order, and their order by bytes, in
/// buffers a [`TextSystem`] keeps.
#[derive(Default)]
struct Units {
    units: Vec<Unit>,
    /// (first byte, index), sorted by byte.
    order: Vec<(usize, usize)>,
}

impl Units {
    /// Fill with line `l` of `s`'s units, each with the padding it holds.
    fn fill(&mut self, s: &Shaped, l: &parley::Line<'_, u32>) {
        self.units.clear();
        self.order.clear();
        let lead = s.key.lead;
        let out = &mut self.units;
        units(s, l, |x, advance, space, range| {
            // The left padding of the runs that start where it ends, which
            // Parley adds after its character (`TextSystem::shape`), or
            // which the lead box before a leading run is.
            let pad = s
                .key
                .runs
                .iter()
                .filter(|r| r.starts && (r.range.0 > 0 || lead > 0) && r.range.0.saturating_add(lead) == range.1)
                .map(|r| f32::from_bits(r.padding.0))
                .sum();
            out.push(Unit {
                x,
                advance,
                space,
                range,
                pad,
                next: None,
                owner: None,
            });
        });
        self.order
            .extend(self.units.iter().enumerate().map(|(i, u)| (u.range.0, i)));
        self.order.sort_unstable_by_key(|o| o.0);
        for i in 0..self.units.len() {
            let Some(&Unit { pad, range, .. }) = self.units.get(i) else {
                continue;
            };
            if pad <= 0.0 {
                continue;
            }
            // The run's first unit that takes room: one that draws nothing
            // (a bidi isolate's mark) shows none of it.
            let mut next = None;
            let mut at = range.1;
            for _ in 0..self.units.len() {
                let Some(j) = self
                    .order
                    .binary_search_by_key(&at, |o| o.0)
                    .ok()
                    .and_then(|k| self.order.get(k))
                    .map(|o| o.1)
                else {
                    break;
                };
                let Some(u) = self.units.get(j) else { break };
                next = Some(j);
                if u.advance > 0.0 || u.range.1 <= at {
                    break;
                }
                at = u.range.1;
            }
            if let Some(u) = self.units.get_mut(i) {
                u.next = next;
            }
            if let Some(u) = next.and_then(|j| self.units.get_mut(j)) {
                u.owner = Some(i);
            }
        }
    }
}

/// What a cut line keeps.
#[derive(Clone, Copy, Debug)]
enum Keep {
    /// `text-overflow` (css-overflow-3 §5.1): the units visually between
    /// these x (Parley's), from the line's start edge.
    Visual { from: f32, to: f32 },
    /// css-overflow-4 `block-ellipsis`: the logical prefix of the line
    /// ending at this byte of its layout's text.
    Logical { end: usize },
}

impl Cut {
    /// Whether the cluster (or box) at `x`, `advance` wide, over bytes
    /// `range` of its layout's text, is kept. Its x is compared to x found
    /// by the same walk ([`units`]), so the slack is only float noise.
    fn keeps(&self, x: f32, advance: f32, range: (usize, usize)) -> bool {
        match self.keep {
            Keep::Visual { from, to } => x >= from - noise(from) && x + advance <= to + noise(to),
            Keep::Logical { end } => range.1 <= end,
        }
    }
}

/// The units truncated line `c` of `s` keeps, in visual order, as drawn:
/// each's x in the box and width shown (its dropped runs' padding out),
/// and its x in Parley's layout, advance, and bytes.
fn placed_units(s: &Shaped, c: Cut, trims: &[(usize, f32)], mut f: impl FnMut(f32, f32, f32, f32, (usize, usize))) {
    let Some(l) = s.layout.get(c.line) else { return };
    // Placed a unit at a time: each its own unit.
    let mut packer = Packer::new(Some(c), trims, &[]);
    units(s, &l, |x, advance, _, range| {
        if let Some(at) = packer.place(x, advance, range) {
            f(at + c.dx, advance - trim_of(trims, range.1), x, advance, range);
        }
    });
}

/// Where the kept units of a line go: each moved toward the line's left by
/// the dropped units visually before it, so what a cut keeps closes up as
/// if laid out alone (none dropped on a line not cut).
struct Packer<'t> {
    cut: Option<Cut>,
    /// The cut's padding taken out ([`trim_of`]).
    trims: &'t [(usize, f32)],
    /// The line's units ([`cut_units`]), in visual order, when it is placed
    /// a cluster at a time: each cluster is kept or dropped as its unit is.
    units: &'t [CutUnit],
    /// The unit the last cluster placed was in.
    at: usize,
    /// The advance of the units dropped so far.
    removed: f32,
}

/// One unit of a cut line ([`units`]): its x, advance and bytes.
type CutUnit = (f32, f32, (usize, usize));

/// The units of line `line` of `s` into `out`, in visual order, for a
/// [`Packer`] that places its clusters.
fn cut_units(s: &Shaped, line: &parley::Line<'_, u32>, out: &mut Vec<CutUnit>) {
    units(s, line, |x, advance, _, range| out.push((x, advance, range)));
}

impl<'t> Packer<'t> {
    fn new(cut: Option<Cut>, trims: &'t [(usize, f32)], units: &'t [CutUnit]) -> Self {
        Self {
            cut,
            trims,
            units,
            at: 0,
            removed: 0.0,
        }
    }

    /// The unit holding the cluster over bytes `range`: the last one's or
    /// the next (clusters come in the units' order, a unit's together).
    /// None when placed a unit at a time.
    fn unit_of(&mut self, range: (usize, usize)) -> Option<CutUnit> {
        let holds = |u: &CutUnit| u.2.0 <= range.0 && range.1 <= u.2.1;
        let k = (self.at..self.at.saturating_add(2)).find(|&k| self.units.get(k).is_some_and(holds))?;
        self.at = k;
        self.units.get(k).copied()
    }

    /// Where the unit at `x`, `advance` wide, over bytes `range`, is drawn
    /// (in Parley's x), or none when the cut drops it. Called for each
    /// cluster and box of the line, in visual order: a cluster is kept as
    /// its unit is, judged whole (a mark a style run shaped apart, no
    /// advance, at the cut's edge, goes with its base).
    /// The padding of a dropped run a kept unit holds closes up too: the
    /// units after it move by it.
    fn place(&mut self, x: f32, advance: f32, range: (usize, usize)) -> Option<f32> {
        let (ux, uadvance, urange) = self.unit_of(range).unwrap_or((x, advance, range));
        match self.cut {
            Some(c) if !c.keeps(ux, uadvance, urange) => {
                self.removed += advance;
                None
            }
            Some(_) => {
                let at = x - self.removed;
                self.removed += trim_of(self.trims, range.1);
                Some(at)
            }
            None => Some(x),
        }
    }
}

/// A prefix a clamp may keep of a line: where it ends (a unit's end, a
/// byte of the paragraph), its width in the line, and whether it ends a
/// word.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Prefix {
    end: usize,
    inline: f32,
    closes: bool,
}

/// The most prefixes [`word_fit`] shapes alone, however long the line.
pub(super) const FIT_SHAPES: usize = 3;

/// How many of `prefixes` a clamp keeps (0 to their count), by the line's
/// own cluster advances, walked once: the longest whose width in the line
/// fits `room`. Shaping does not reach across a word boundary, so one
/// ending a word is as wide alone; one cut inside a word is shaped alone
/// (`alone(k)`, its width), as it can shape otherwise there (Arabic's last
/// letter kept turns final). Wider so, the cut steps back a cluster at a
/// time by the advances it has, by what shaping alone added, and is shaped
/// again; after [`FIT_SHAPES`] shapes, the last whole word that fits, or,
/// no whole word fitting, the first unit when that fits alone (one shape
/// more), not nothing. It never overflows: what it keeps fits shaped
/// alone, or ends a word.
fn word_fit(prefixes: &[Prefix], room: f32, mut alone: impl FnMut(usize) -> f32) -> usize {
    // The prefix of the first `k` units.
    let nth = |k: usize| k.checked_sub(1).and_then(|i| prefixes.get(i));
    let fit = room + noise(room);
    let top = prefixes.partition_point(|p| p.inline <= fit);
    let Some(p) = nth(top) else {
        // None fits by its width in the line: its first unit may alone
        // (it can shape narrower there).
        return usize::from(!prefixes.is_empty() && alone(1) <= fit);
    };
    if p.closes {
        return top;
    }
    let words = (1..=top).rev().find(|&k| nth(k).is_some_and(|q| q.closes)).unwrap_or(0);
    let mut k = top;
    let mut first_tried = false;
    for _ in 0..FIT_SHAPES {
        if k <= words {
            break;
        }
        first_tried |= k == 1;
        let shaped = alone(k);
        if shaped <= fit {
            return k;
        }
        let grew = shaped - nth(k).map_or(0.0, |q| q.inline);
        k = k.saturating_sub(1);
        while k > words && nth(k).is_some_and(|q| q.inline + grew > fit) {
            k = k.saturating_sub(1);
        }
    }
    // No whole word fits: its first unit, when that fits alone, rather
    // than nothing.
    if words == 0 && !first_tried && alone(1) <= fit {
        return 1;
    }
    words
}

/// Native selection paints touching fragments as one band, even when the
/// reading direction changes. Range queries preserve the separate fragments.
fn selection_line_boxes(
    boxes: &mut Vec<Bounds>,
    layout: &Layout<u32>,
    line: usize,
    bytes: Range<usize>,
    (shift, y, height): (f32, f32, f32),
) {
    let start = boxes.len();
    ranges::visual_selection(layout, line, bytes, |left, right, _| {
        if left >= right {
            return;
        }
        let (x, end) = (left + shift, right + shift);
        if boxes.len() > start
            && let Some(last) = boxes.last_mut()
            && (last.x + last.width - x).abs() <= noise(x)
        {
            last.width = end - last.x;
        } else {
            boxes.push(Bounds {
                x,
                y,
                width: (end - x).max(1.0),
                height,
            });
        }
    });
}

/// The part of a retained truncation unit covered by a selection. A selected
/// letter within a ligature takes the space between its two Parley carets.
fn unit_selection(
    layout: &Layout<u32>,
    selected: (usize, usize),
    unit: (usize, usize),
    (x, advance, shown): (f32, f32, f32),
) -> Option<(f32, f32)> {
    let (a, b) = (unit.0.max(selected.0), unit.1.min(selected.1));
    if a >= b {
        return None;
    }
    if (a, b) == unit {
        return Some((0.0, shown));
    }
    let x_of = |i: usize| {
        let caret = ParleyCursor::from_byte_index(layout, i, Affinity::Downstream);
        crate::convert::f64_to_f32(caret.geometry(layout, 1.0).x0) - x
    };
    let start = x_of(unit.0);
    let end = if start < advance * 0.5 { advance } else { 0.0 };
    let xa = if a == unit.0 { start } else { x_of(a) };
    let xb = if b == unit.1 { end } else { x_of(b) };
    let shown = shown.max(0.0);
    Some((xa.min(xb).clamp(0.0, shown), xa.max(xb).clamp(0.0, shown)))
}

/// Float noise in comparing sums of advances (or x found by the same
/// walk) near `w`: four of `w`'s ULPs, never more than 1/1024 px however
/// wide (f32's ULPs reach whole pixels past 2^24). The one tolerance cuts
/// and what they keep use.
fn noise(w: f32) -> f32 {
    let w = w.abs();
    (4.0 * (w.next_up() - w)).min(1.0 / 1024.0)
}

/// The bytes of the [`OBJECT`] inline box `id` stands on, in `s`'s text:
/// found by its index, at once.
fn box_range(s: &Shaped, id: u64) -> (usize, usize) {
    #[cfg(test)]
    tests::BOX_LOOKS.with(|n| n.set(n.get().saturating_add(1)));
    s.boxes
        .get(&id)
        .map_or((0, 0), |&i| (i, i.saturating_add(OBJECT.len_utf8())))
}

/// Whether byte `at` of `s`'s layout text starts a grapheme of its text
/// (UAX #29, by the ICU data Parley's analysis uses), its lead aside: the
/// piece's grapheme checkpoints, made the first time one is asked.
fn grapheme_starts(s: &Shaped, at: usize) -> bool {
    grapheme_edge(s, at, false) == at
}

/// Byte `at` of `s`'s layout text on a grapheme boundary of its text (its
/// lead aside): `at` itself on one, else the boundary before it, or after
/// it when `forward`.
fn grapheme_edge(s: &Shaped, at: usize, forward: bool) -> usize {
    let lead = s.key.lead;
    let Some(i) = at.checked_sub(lead).filter(|&i| i > 0) else {
        return at;
    };
    let text = s.content.get(lead..).unwrap_or_default();
    let snapped = s
        .graphemes
        .get_or_init(|| Arc::new(ranges::GraphemeCheckpoints::new(text)))
        .snap(text, i, forward);
    lead.saturating_add(snapped)
}

/// The one boundary rule of a paragraph cut short (D1, TEXT-CUT-CLUSTER):
/// every byte its hit, caret and selection give or take is a grapheme
/// boundary, as its units are and as a screen reader's ranges snap
/// ([`ranges::RangeGeometry`]). A byte inside a grapheme (one a style run
/// split, which Parley's cursors stop inside) goes to the boundary before
/// it, or after it when `forward`; a ligature's letters stay apart.
fn exposed_edge(s: &Shaped, at: usize, forward: bool) -> usize {
    #[cfg(test)]
    if tests::UNSNAPPED.with(std::cell::Cell::get) {
        return at;
    }
    grapheme_edge(s, at, forward)
}

/// [`exposed_edge`] for a hit at Parley's `px` on byte `i` of `s`'s
/// layout: of the boundaries around it, the one whose caret is nearer.
fn hit_edge(s: &Shaped, i: usize, px: f32) -> usize {
    let (before, after) = (exposed_edge(s, i, false), exposed_edge(s, i, true));
    if before == after {
        return before;
    }
    let x = |j: usize| {
        let caret = ParleyCursor::from_byte_index(&s.layout, j, Affinity::Downstream);
        crate::convert::f64_to_f32(caret.geometry(&s.layout, 1.0).x0)
    };
    if (x(before) - px).abs() <= (x(after) - px).abs() {
        before
    } else {
        after
    }
}

/// The units of `line` a cut keeps or drops whole, in visual order, each
/// as `f(x, advance, whether it is whitespace, its bytes)`: its grapheme
/// clusters, a ligature's clusters (one shaped cluster over several)
/// together, a grapheme's clusters together where a style run splits it,
/// and its inline boxes, each at its own width.
fn units(s: &Shaped, line: &parley::Line<'_, u32>, mut f: impl FnMut(f32, f32, bool, (usize, usize))) {
    // The unit being gathered: its x, advance, whether all whitespace, its
    // bytes, whether its last cluster (visually) continues a ligature, and
    // whether its first (in the text) continues a grapheme.
    type Open = (f32, f32, bool, (usize, usize), bool, bool);
    let mut open: Option<Open> = None;
    let mut clusters = None;
    for item in line.items() {
        match item {
            PositionedLayoutItem::GlyphRun(run) => {
                let mut x = run.offset();
                let first = run.run().text_range().start;
                for c in run_clusters(&mut clusters, &run, || run.run().visual_clusters()) {
                    let continues = c.is_ligature_continuation();
                    let r = c.text_range();
                    // A style that changes shaping (size, features,
                    // spacing) splits Parley's items, and its clusters
                    // with them, at any character, inside a grapheme too
                    // (parley `shape/mod.rs`, `Item`): a run's first
                    // cluster that starts inside one is glued to the
                    // cluster before it in the text, drawn after it or
                    // (right to left) before it.
                    let glued = r.start == first && !grapheme_starts(s, r.start);
                    #[cfg(test)]
                    let glued = glued && !tests::UNGLUED.with(std::cell::Cell::get);
                    // A ligature's continuations follow its start in LTR
                    // and come before it in RTL (visually); a ligature is
                    // one atom, in one glyph run.
                    let joins = open.is_some_and(|u| {
                        (if c.is_rtl() { u.4 } else { continues })
                            || (glued && u.3.1 == r.start)
                            || (u.5 && r.end == u.3.0)
                    });
                    match open.as_mut() {
                        Some(u) if joins => {
                            u.1 += c.advance();
                            u.2 &= c.is_space_or_nbsp();
                            if r.start < u.3.0 {
                                u.5 = glued;
                            }
                            u.3 = (u.3.0.min(r.start), u.3.1.max(r.end));
                            u.4 = continues;
                        }
                        _ => {
                            if let Some((ux, advance, space, range, ..)) = open.take() {
                                f(ux, advance, space, range);
                            }
                            open = Some((x, c.advance(), c.is_space_or_nbsp(), (r.start, r.end), continues, glued));
                        }
                    }
                    x += c.advance();
                }
            }
            PositionedLayoutItem::InlineBox(b) => {
                if let Some((ux, advance, space, range, ..)) = open.take() {
                    f(ux, advance, space, range);
                }
                f(b.x, b.width, false, box_range(s, b.id));
            }
        }
    }
    if let Some((ux, advance, space, range, ..)) = open {
        f(ux, advance, space, range);
    }
}

/// A line's extent by its units: its left and right edges, and its
/// content's: from its start edge (the left in LTR, the right in RTL: a
/// space it starts with is content) to its last unit that is not
/// whitespace (what hangs at its end edge is not).
fn extent(s: &Shaped, line: &parley::Line<'_, u32>) -> (f32, f32, f32, f32) {
    // The edges of the units that are not whitespace, visually.
    let mut ink: Option<(f32, f32)> = None;
    let mut left = None;
    let mut right = line.metrics().offset;
    units(s, line, |x, advance, space, _| {
        left.get_or_insert(x);
        right = right.max(x + advance);
        if !space {
            ink = Some(ink.map_or((x, x + advance), |(a, _)| (a, x + advance)));
        }
    });
    let left = left.unwrap_or(right);
    let (from, to) = match ink {
        None => (right, right),
        Some((a, _)) if s.key.rtl => (a, right),
        Some((_, b)) => (left, b),
    };
    (left, right, from, to)
}

/// The grapheme clusters of glyph run `run`, in visual order, from
/// `clusters`, the visual clusters of the run it is part of (made with
/// `fresh` when it is another run's). A run with several styles, or with
/// inline boxes in it, is several glyph runs one after another; each takes
/// the clusters that hold its glyphs, by count (Parley groups a ligature
/// under its first character's style, so a cluster's own style does not
/// tell its glyph run): a ligature's continuations, which hold none, go
/// with it (after it in LTR, before it in RTL), and a cluster of no glyph
/// that continues nothing (an inline box's) is in no glyph run.
fn run_clusters<'a, 'b, I: Iterator<Item = parley::Cluster<'a, u32>>, F: FnOnce() -> I>(
    clusters: &'b mut Option<(usize, std::iter::Peekable<I>)>,
    run: &parley::GlyphRun<'a, u32>,
    fresh: F,
) -> impl Iterator<Item = parley::Cluster<'a, u32>> + use<'a, 'b, I, F> {
    let index = run.run().index();
    if clusters.as_ref().is_none_or(|(i, _)| *i != index) {
        *clusters = Some((index, fresh().peekable()));
    }
    let rtl = run.run().is_rtl();
    let mut left = run.glyphs().count();
    clusters.as_mut().map(|(_, c)| c).into_iter().flat_map(move |c| {
        std::iter::from_fn(move || {
            loop {
                let next = c.peek()?;
                let glyphs = next.glyphs().count();
                let continues = next.is_ligature_continuation();
                if glyphs == 0 && !continues {
                    if left == 0 {
                        return None;
                    }
                    c.next();
                    continue;
                }
                if left == 0 && (rtl || !continues) {
                    return None;
                }
                left = left.saturating_sub(glyphs);
                return c.next();
            }
        })
    })
}

/// A run's stretch of one line: its brush, its box (with padding), its ink
/// (without), and its primary font's ascent and descent.
#[derive(Clone, Copy, Debug)]
struct Group {
    brush: u32,
    x: f32,
    width: f32,
    ink: (f32, f32),
    ascent: f32,
    descent: f32,
}

/// A glyph an underline skips the ink of: its outline's key and where its
/// pen sits, CSS pixels across from the window's left and below the line's
/// baseline.
struct Inked {
    font: u32,
    glyph: u32,
    axes: u16,
    size: f32,
    skew: f32,
    x: f32,
    dy: f32,
}

/// A scratch buffer [`TextSystem::draw`] fills again on each use, with the
/// most it held since it was last trimmed and for how many frames its room
/// was large and past twice that.
struct Scratch<T> {
    buf: Vec<T>,
    peak: usize,
    wide: u32,
}

impl<T> Default for Scratch<T> {
    fn default() -> Self {
        Self {
            buf: Vec::new(),
            peak: 0,
            wide: 0,
        }
    }
}

/// Bytes past which a scratch buffer's room is large: cut back when it
/// stays well past what draws use ([`Scratch::trim`]).
const SCRATCH_BYTES: usize = 64 << 10;

/// The room past twice the most a scratch buffer held that it may keep.
const SCRATCH_SLACK: usize = 16;

/// Frames a large scratch buffer may stay past twice what it held before
/// it is cut to that: a burst (one huge paragraph drawn once) is let go,
/// a paragraph drawn every frame keeps its room.
const SCRATCH_AGE: u32 = 8;

impl<T> Scratch<T> {
    /// The buffer, emptied, with what it held counted toward its peak.
    fn reuse(&mut self) -> &mut Vec<T> {
        self.clear();
        &mut self.buf
    }

    /// Empty the buffer, counting what it held toward its peak.
    fn clear(&mut self) {
        self.peak = self.peak.max(self.buf.len());
        self.buf.clear();
    }

    /// One frame passed: a large room past twice the most held for
    /// [`SCRATCH_AGE`] frames is cut to that (as the painter's scratch is).
    fn trim(&mut self) {
        // What it holds is this frame's, and let go: a draw that used it
        // once does not keep it counted in the frames after.
        self.clear();
        let peak = std::mem::take(&mut self.peak);
        let room = self.buf.capacity();
        let large = room.saturating_mul(std::mem::size_of::<T>()) > SCRATCH_BYTES;
        if large && room > peak.saturating_mul(2).saturating_add(SCRATCH_SLACK) {
            self.wide = self.wide.saturating_add(1);
            if self.wide >= SCRATCH_AGE {
                self.buf.clear();
                self.buf.shrink_to(peak);
                self.wide = 0;
            }
        } else {
            self.wide = 0;
        }
    }
}

/// What [`TextSystem::draw`] works in, kept so text drawn again allocates
/// nothing: the paragraph's pieces, a line's runs and the glyphs its
/// underlines skip (with whether each is CJK), the intercepts and the
/// pieces of one line, and the decorations and backgrounds held until the
/// glyphs are down.
#[derive(Default)]
struct DrawScratch {
    laid: Scratch<(Piece, f32)>,
    groups: Scratch<Group>,
    inked: Scratch<(usize, Inked)>,
    boxes: Scratch<TextDecoration>,
    own: Scratch<TextDecoration>,
    ascents: Scratch<Option<f32>>,
    cuts: Scratch<(f32, f32)>,
    segments: Scratch<(f32, f32)>,
    /// A truncated line's units ([`cut_units`]).
    units: Scratch<CutUnit>,
    under: DecorationMarks,
    through: DecorationMarks,
    backgrounds: Scratch<(Bounds, f32, Color)>,
}

impl DrawScratch {
    fn trim(&mut self) {
        self.laid.trim();
        self.groups.trim();
        self.inked.trim();
        self.boxes.trim();
        self.own.trim();
        self.ascents.trim();
        self.cuts.trim();
        self.segments.trim();
        self.units.trim();
        self.under.trim();
        self.through.trim();
        self.backgrounds.trim();
    }
}

/// The decoration lines of one line of text, into `out`: an underline cut
/// around the ink of the glyphs of its group in `inked` (sorted by group),
/// with `cuts` and `pieces` as scratch, and a line-through; on the line's
/// baseline `base` (CSS pixels, unrounded) at `scale`.
struct Decorator<'a> {
    fonts: &'a mut Fonts,
    inked: &'a [(usize, Inked)],
    cuts: &'a mut Scratch<(f32, f32)>,
    pieces: &'a mut Scratch<(f32, f32)>,
    under: &'a mut DecorationMarks,
    through: &'a mut DecorationMarks,
    base: f32,
    scale: f32,
}

impl Decorator<'_> {
    /// Fit each declaring box's pattern over the whole line. Adjacent runs
    /// share a stroke and a skip-ink pass, even if their brushes differ.
    fn box_lines(
        &mut self,
        groups: &[Group],
        by: &TextDecoration,
        opacity: f32,
        (first, last): (f32, f32),
        decorating_ascent: Option<f32>,
    ) {
        let pattern = DecorationPattern::fit(by, first, last, first, self.scale);
        let scale = self.scale;
        let dashed = matches!(pattern, DecorationPattern::Dash(Some(_)));
        let ink_runs = |a: &Group, b: &Group| {
            dashed
                && a.ink.1 > 0.0
                && b.ink.1 > 0.0
                && dash_pixel(a.ink.0 + a.ink.1, scale) == dash_pixel(b.ink.0, scale)
        };
        if by.lines.underline() {
            let mut from = 0_usize;
            for run in groups.chunk_by(ink_runs) {
                let to = from.saturating_add(run.len());
                if let Some((ink, _)) = decoration_run(run) {
                    self.underline(from..to, by, opacity, ink, pattern);
                }
                from = to;
            }
        }
        if by.lines.line_through() {
            for run in groups.chunk_by(|a, b| {
                ink_runs(a, b)
                    && a.ascent.round() == b.ascent.round()
                    && (decorating_ascent.is_some() || a.ascent == b.ascent)
            }) {
                if let Some((ink, ascent)) = decoration_run(run) {
                    self.line_through(ascent, decorating_ascent.unwrap_or(ascent), by, opacity, ink, pattern);
                }
            }
        }
    }

    /// The underline `by`, its colour's alpha times `opacity`, over the
    /// ink `(x, width)` of these groups, skipping their glyphs' ink.
    fn underline(
        &mut self,
        groups: std::ops::Range<usize>,
        by: &TextDecoration,
        opacity: f32,
        (x, width): (f32, f32),
        pattern: DecorationPattern,
    ) {
        let color = by.color.opacity(opacity);
        let (mut below, thickness) = underline(by.size, by.offset);
        let (top, bottom) = if by.style == DecorationStyle::Wavy {
            // Blink offsets a wavy underline by thickness plus a pixel.
            below += thickness + 1.0;
            // The extrema of the cubic are at t=(3 ± √3)/6, at a
            // distance √3/6 of the control point's offset from the center.
            let amplitude = wave_size(thickness).1 * 0.288_675_13;
            ink::band(below + 0.5 - thickness / 2.0 - amplitude, thickness + 2.0 * amplitude)
        } else {
            ink::band(below, thickness)
        };
        let from = self.inked.partition_point(|(at, _)| *at < groups.start);
        let to = self.inked.partition_point(|(at, _)| *at < groups.end);
        let fonts = &mut *self.fonts;
        // Through the scratch, so each use counts toward what it keeps.
        let cuts = self.cuts.reuse();
        cuts.extend(
            self.inked
                .get(from..to)
                .unwrap_or_default()
                .iter()
                .filter_map(|(_, i)| {
                    let (l, r) = fonts.intercept(InkKey {
                        font: i.font,
                        glyph: i.glyph,
                        axes: i.axes,
                        size: i.size.to_bits(),
                        skew: i.skew.to_bits(),
                        band: ((top - i.dy).to_bits(), (bottom - i.dy).to_bits()),
                    })?;
                    Some((i.x + l, i.x + r))
                }),
        );
        let pieces = self.pieces.reuse();
        ink::segments(x, x + width, cuts, ink::dilation(thickness), pieces);
        for &(a, b) in pieces.iter() {
            self.under
                .push(a, b, self.base + below, thickness, self.scale, (pattern, color));
        }
    }

    /// The line-through `by`, whose font's ascent is `decorating_ascent`,
    /// its colour's alpha times `opacity`, over the ink `(x, width)` of
    /// text whose own ascent is `ascent`.
    fn line_through(
        &mut self,
        ascent: f32,
        decorating_ascent: f32,
        by: &TextDecoration,
        opacity: f32,
        (x, width): (f32, f32),
        pattern: DecorationPattern,
    ) {
        let color = by.color.opacity(opacity);
        let (above, thickness) = line_through(ascent, decorating_ascent, by.size);
        self.through
            .push(x, x + width, self.base + above, thickness, self.scale, (pattern, color));
    }
}

fn decoration_run(run: &[Group]) -> Option<((f32, f32), f32)> {
    let first = run.first()?;
    let last = run.last()?;
    let width = last.ink.0 + last.ink.1 - first.ink.0;
    (width > 0.0).then_some(((first.ink.0, width), first.ascent))
}

fn is_dash(style: DecorationStyle) -> bool {
    matches!(style, DecorationStyle::Dashed | DecorationStyle::Dotted)
}

fn dash_pixel(x: f32, scale: f32) -> f32 {
    (x * scale + 0.5).floor()
}

#[derive(Clone, Copy)]
enum DecorationPattern {
    Solid,
    Wave(f32),
    Dash(Option<DecorationDash>),
}

impl DecorationPattern {
    fn unfitted(style: DecorationStyle, phase: f32) -> Self {
        match style {
            DecorationStyle::Solid => Self::Solid,
            DecorationStyle::Wavy => Self::Wave(phase),
            _ => Self::Dash(None),
        }
    }

    fn fit(by: &TextDecoration, start: f32, end: f32, phase: f32, scale: f32) -> Self {
        if is_dash(by.style) {
            Self::Dash(DecorationDash::fit(by.style, thickness(by.size), start, end, scale))
        } else {
            Self::unfitted(by.style, phase)
        }
    }
}

/// An open pattern fitted once in the declaring line's coordinates.
#[derive(Clone, Copy)]
struct DecorationDash {
    start: f32,
    end: f32,
    width: f32,
    round: bool,
    intervals: Option<[f32; 2]>,
}

impl DecorationDash {
    fn fit(style: DecorationStyle, thickness: f32, start: f32, end: f32, scale: f32) -> Option<Self> {
        use crate::figure::fitted_dash;

        let (start, end) = (dash_pixel(start, scale) / scale, dash_pixel(end, scale) / scale);
        let width = (thickness * scale).round().max(1.0) / scale;
        let round = style == DecorationStyle::Dotted && thickness.round() > 3.0;
        let length = end - start - if round { width } else { 0.0 };
        let fit =
            |mark, gap| fitted_dash(f64::from(length), mark, gap, false).and_then(|dash| dash.array.try_into().ok());
        let intervals = match style {
            DecorationStyle::Dashed => {
                let (mark, gap) = if thickness.round() >= 3.0 {
                    (2.0, 1.0)
                } else {
                    (3.0, 2.0)
                };
                let (mark, gap) = (mark * width, gap * width);
                if length <= 2.0 * mark {
                    None
                } else if length <= 2.0 * mark + gap {
                    let ratio = length / (2.0 * mark + gap);
                    Some([mark * ratio, gap * ratio])
                } else {
                    fit(mark, gap)
                }
            }
            DecorationStyle::Dotted if round && length >= 2.0 * width => fit(0.0, 2.0 * width),
            DecorationStyle::Dotted if !round && length > 2.0 * width => fit(width, width),
            _ => None,
        };
        (start.is_finite() && end.is_finite() && end > start).then_some(Self {
            start,
            end,
            width,
            round,
            intervals,
        })
    }

    fn path(self, b: Bounds) -> crate::figure::Path {
        use crate::figure::{Dash, Path};
        let line = |a, z| Path::builder().move_to(a, 0.0).line_to(z, 0.0).build();
        let (from, to, anchor) = if self.round {
            // Only emit whole round dots where their caps clear the ink cut.
            let cap = (self.width / 2.0).min((self.end - self.start) / 2.0);
            (cap, b.width - cap, self.start + cap)
        } else {
            (0.0, b.width, self.start)
        };
        if from > to {
            return Path::builder().build();
        }
        if let Some([mark, gap]) = self.intervals {
            // Start the fragment at the phase it occupies in the full line.
            let offset = (b.x - anchor) + from;
            line(from, to).dashed(&Dash {
                array: vec![mark, gap],
                offset,
            })
        } else if self.round {
            let x = f32::midpoint(self.start, self.end) - b.x;
            if (from..=to).contains(&x) {
                line(x, x)
            } else {
                Path::builder().build()
            }
        } else {
            line(from, to)
        }
    }
}

#[derive(Clone, Copy)]
struct DecorationMark {
    bounds: Bounds,
    color: Color,
    pattern: DecorationPattern,
}

#[derive(Default)]
struct DecorationMarks {
    rects: Scratch<(Bounds, Color)>,
    /// The number of solid rectangles preceding each patterned mark.
    patterns: Scratch<(usize, DecorationMark)>,
}

impl DecorationMarks {
    fn clear(&mut self) {
        self.rects.clear();
        self.patterns.clear();
    }

    fn trim(&mut self) {
        self.rects.trim();
        self.patterns.trim();
    }

    fn push(
        &mut self,
        x: f32,
        end: f32,
        top: f32,
        thickness: f32,
        scale: f32,
        (pattern, color): (DecorationPattern, Color),
    ) {
        let bounds = match pattern {
            DecorationPattern::Solid => {
                if let Some(b) = line_rect(x, end, top, thickness, scale) {
                    self.rects.buf.push((b, color));
                }
                return;
            }
            DecorationPattern::Wave(_) => Bounds {
                x,
                y: top,
                width: end - x,
                height: thickness,
            },
            DecorationPattern::Dash(Some(dash)) => {
                let x = dash_pixel(x, scale) / scale;
                let end = dash_pixel(end, scale) / scale;
                Bounds {
                    x,
                    y: dash_pixel(top, scale) / scale,
                    width: end - x,
                    height: dash.width,
                }
            }
            DecorationPattern::Dash(None) => return,
        };
        self.patterns
            .buf
            .push((self.rects.buf.len(), DecorationMark { bounds, color, pattern }));
    }

    fn record(&self, target: &mut Target<'_>) {
        let mut rects = self.rects.buf.iter();
        let mut first = 0;
        for &(before, mark) in &self.patterns.buf {
            for &(b, color) in rects.by_ref().take(before.saturating_sub(first)) {
                target.fill_rect(b, color);
            }
            first = before;
            mark.record(target);
        }
        for &(b, color) in rects {
            target.fill_rect(b, color);
        }
    }
}

impl DecorationMark {
    fn record(self, target: &mut Target<'_>) {
        use crate::figure::{Join, PathStyle, Stroke};
        use crate::scene::Gradient;

        let b = self.bounds;
        if b.is_empty() || !b.width.is_finite() || !b.height.is_finite() || self.color.is_transparent() {
            return;
        }
        let (path, stroke, center) = match self.pattern {
            DecorationPattern::Wave(phase) => {
                // Round joins keep the turn at the rasterizer's curve
                // subdivisions inside the wave.
                let (period, control) = wave_size(b.height);
                let offset = (b.x - phase).rem_euclid(period);
                (
                    wave_path(b.width, offset, period, control),
                    Stroke::new(b.height).join(Join::Round),
                    0.5,
                )
            }
            DecorationPattern::Dash(Some(dash)) => {
                let stroke = if dash.round {
                    Stroke::round(dash.width)
                } else {
                    Stroke::new(dash.width)
                };
                (dash.path(b), stroke, dash.width / 2.0)
            }
            _ => return,
        };
        if path.is_empty() {
            return;
        }
        target.items.push(Item::Path {
            origin: (b.x, b.y + center),
            path,
            style: PathStyle::stroke(Gradient::Solid(self.color), stroke),
        });
    }
}

fn wave_size(thickness: f32) -> (f32, f32) {
    let thickness = thickness.max(1.0);
    (
        1.0 + 2.0 * (2.0 * thickness + 0.5).round(),
        0.5 + (3.0 * thickness + 0.5).round(),
    )
}

fn wave_path(width: f32, phase: f32, period: f32, control: f32) -> crate::figure::Path {
    use crate::figure::{Curve, Path};

    let mut p = Path::builder();
    if width <= 0.0 || !period.is_finite() || !control.is_finite() || !phase.is_finite() {
        return p.build();
    }
    let mut tile = -phase;
    // Only the first and last cubic need de Casteljau cuts. Solve their
    // parameters by x, since the horizontal speed is not constant.
    let parameter = |c: &Curve, x: f32| {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..16 {
            let mid = (lo + hi) * 0.5;
            if c.eval(mid)[0] < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo + hi) * 0.5
    };
    for i in 0..8192 {
        let next = tile + period;
        if tile >= width || next <= tile {
            break;
        }
        let mid = tile + period / 2.0;
        let mut piece = Curve::new(&[[tile, 0.0], [mid, control], [mid, -control], [next, 0.0]]);
        if tile < 0.0 || next > width {
            let a = if tile < 0.0 { parameter(&piece, 0.0) } else { 0.0 };
            let b = if next > width { parameter(&piece, width) } else { 1.0 };
            piece = piece.segment(a, b);
        }
        if i == 0 {
            let [x, y] = piece.start();
            p = p.move_to(x, y);
        }
        p = p.curve(&piece);
        tile = next;
    }
    p.build()
}

/// Add `g` to the line's groups, joined with the last when the same run
/// and `joins` (nothing between them that splits a decoration).
fn push_group(groups: &mut Vec<Group>, g: Group, joins: bool) {
    if joins
        && let Some(last) = groups.last_mut()
        && last.brush == g.brush
    {
        let right = (g.x + g.width).max(last.x + last.width);
        last.x = last.x.min(g.x);
        last.width = right - last.x;
        if g.ink.1 > 0.0 {
            let ink_right = (g.ink.0 + g.ink.1).max(last.ink.0 + last.ink.1);
            let ink_left = if last.ink.1 > 0.0 {
                last.ink.0.min(g.ink.0)
            } else {
                g.ink.0
            };
            last.ink = (ink_left, ink_right - ink_left);
        }
        return;
    }
    groups.push(g);
}

/// A device x position as a whole pixel and the quarter of a pixel past it
/// (four horizontal subpixel positions, as Skia keeps for text).
fn quarter(x: f32) -> (f32, u8) {
    let q = (x * 4.0).round();
    let whole = (q / 4.0).floor();
    let bin = f32_to_u32(q - whole * 4.0);
    (whole, u8::try_from(bin).unwrap_or(0))
}

/// The height of a piece's lines; an empty piece is one line high.
fn height(s: &Shaped, t: &ResolvedText) -> f32 {
    s.rows.last().map_or(t.line_height, |r| r.top + r.height)
}

/// One line of a piece as Blink boxes it: where it starts below the
/// piece's top, its height and its baseline below its top; and where
/// Parley put its top and baseline, and its height there, which what is in
/// the line (glyphs, inline boxes, carets) is placed against.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    top: f32,
    height: f32,
    baseline: f32,
    parley_top: f32,
    parley_baseline: f32,
    parley_height: f32,
}

impl Row {
    /// Where Parley's `y` in this line lies in ours: the line's content
    /// keeps its place against the baseline.
    fn place(&self, y: f32) -> f32 {
        self.top + self.baseline + (y - self.parley_baseline)
    }

    /// Where our `y` in this line lies in Parley's lines.
    fn parley(&self, y: f32) -> f32 {
        (self.parley_baseline + (y - self.top - self.baseline))
            .clamp(self.parley_top, self.parley_top + self.parley_height)
    }
}

/// The span box of a font whose primary font has `m`, on a line `line_height`
/// tall, as Blink sizes it: its ascent and descent each rounded to whole
/// pixels (`SimpleFontData`) and the half of the leading above them floored
/// (`CalculateLeadingSpace`); how far it reaches above and below its
/// baseline. Its baseline so lies a whole number of pixels below its top
/// (measured in Chrome: Geist Mono at 14px on a 22.75px line has its 18px
/// content box 2px below each line's top, not 2.375px). An input's line
/// (`input_scale`) is sized so in device pixels, as Blink does all text.
fn blink_box(m: parley::SpanMetrics, line_height: f32, input_scale: Option<f32>) -> (f32, f32) {
    // A half of the leading found a hair short of a whole pixel by its way through logical pixels is one.
    let (scale, short) = input_scale.map_or((1.0, 0.0), |s| (s, SHORT / LAYOUT_UNITS));
    let (ascent, descent) = ((m.ascent * scale).round(), (m.descent * scale).round());
    let over = (((line_height * scale - (ascent + descent)) / 2.0 + short).floor() + ascent) / scale;
    (over, line_height - over)
}

/// The boxes of `layout`'s lines as broken, by Blink's rules (ADR-0005):
/// the line box holds the paragraph's strut and every span box and inline
/// box on the line, each aligned on its baseline where Parley aligned it,
/// the strut and span boxes sized by [`blink_box`]. Parley sizes them from
/// unrounded metrics, so a line an inline box grows (a 24px button on a
/// 14px/22.75 line) would be 24.43 tall where Chrome's is 24 (16 above
/// the baseline, the box's, and 6.75 below, the strut's); a line nothing
/// grows is the paragraph's line height with Blink's baseline. Written
/// over `out`, whose room is kept: a piece broken again (the ellipsis, by
/// paragraphs that break differently) allocates nothing.
fn rows(layout: &Layout<u32>, key: &ShapeKey, out: &mut Vec<Row>) {
    let line_height_of = |brush: u32| {
        let style = match brush.checked_sub(1) {
            Some(i) => key.runs.iter().find(|r| r.index == i).map_or(&key.base, |r| &r.style),
            None => &key.base,
        };
        f32::from_bits(style.line_height)
    };
    let input_scale = key.base.input_scale.map(f32::from_bits);
    let primary = layout.root_span_metrics();
    let mut top = 0.0;
    out.clear();
    for line in layout.lines() {
        let m = line.metrics();
        let (mut over, mut under) = match primary {
            Some(p) => blink_box(p, line_height_of(0), input_scale),
            None => (m.baseline - m.block_min_coord, m.block_max_coord - m.baseline),
        };
        for item in line.items() {
            match item {
                PositionedLayoutItem::GlyphRun(run) => {
                    let (o, u) = blink_box(run.span_metrics(), line_height_of(run.style().brush), input_scale);
                    // How far its baseline is above the line's.
                    let shift = m.baseline - run.baseline();
                    over = over.max(o + shift);
                    under = under.max(u - shift);
                }
                PositionedLayoutItem::InlineBox(b) => {
                    over = over.max(m.baseline - b.y);
                    under = under.max(b.y + b.height - m.baseline);
                }
            }
        }
        let height = over + under;
        out.push(Row {
            top,
            height,
            baseline: over,
            parley_top: m.block_min_coord,
            parley_baseline: m.baseline,
            parley_height: m.block_max_coord - m.block_min_coord,
        });
        top += height;
    }
}

/// The row of `rows` holding Parley's `y`.
fn row_at(rows: &[Row], y: f32) -> Option<&Row> {
    rows.iter().rev().find(|r| r.parley_top <= y + 0.01).or(rows.first())
}

/// A text decoration's thickness for `text-decoration-thickness: auto`
/// (Blink's `TextDecorationThickness::Resolve`): a tenth of the size of the
/// decorating box's font, at least one pixel, in CSS pixels. It is rounded
/// only where the line is drawn ([`line_rect`]); the offsets use it whole.
fn thickness(size: f32) -> f32 {
    (size / 10.0).max(1.0)
}

/// An underline's top below the baseline and its thickness, in CSS pixels
/// before the line snaps ([`line_rect`]), as Chrome lays out
/// `text-underline-position: auto` (Blink's `ComputeUnderlineOffsetAuto`):
/// a gap of half the thickness rounded up, at least a pixel, or exactly
/// `offset` rounded, with no gap. `size` is the decorating box's font size.
/// Chrome reads no font metric for `auto`: the post table's underline
/// position and thickness are only `from-font`'s.
///
/// Measured: Chrome's own (verdict reference, macOS, 2x) underline under
/// 16px text (TypographyDemo's link) fills two device rows, not the three
/// that 3.2 device pixels rounded down would; Chrome lays the line out and
/// rounds it in CSS pixels, then scales it.
///
/// Assumed, not measured: that every platform's Chrome does so. Only
/// macOS Chrome was measured (16px at 2x: two device rows); Linux and
/// Windows Chrome may lay decorations out in device pixels (zoom for the
/// device scale factor), which would need a branch per platform here and
/// in [`line_rect`].
fn underline(size: f32, offset: Option<f32>) -> (f32, f32) {
    let thickness = thickness(size);
    let below = match offset {
        Some(offset) => offset.round(),
        None => (thickness / 2.0).ceil().max(1.0),
    };
    (below, thickness)
}

/// A line-through's top relative to the baseline (negative above) and its
/// thickness, in CSS pixels before the line snaps, as Blink's
/// `ComputeLineThroughLineData` places it: centred two thirds of the
/// decorating box's font ascent (`decorating_ascent`, unrounded) below the
/// top of the text's own box, which is its font's `ascent`, rounded as
/// Blink rounds it, above the baseline. One font: a third of the ascent
/// above the baseline.
fn line_through(ascent: f32, decorating_ascent: f32, size: f32) -> (f32, f32) {
    let thickness = thickness(size);
    (
        -ascent.round() + 2.0 * decorating_ascent / 3.0 - thickness / 2.0,
        thickness,
    )
}

/// A decoration line from `x0` to `x1` with its top at `top`, `thickness`
/// thick (CSS pixels, unsnapped), as Chrome paints a solid one: snapped on
/// the y axis (`SnapYAxis`: the top to the nearest pixel, the thickness
/// rounded down, at least a pixel), then filled without anti-aliasing at
/// `scale`, so each edge falls on the device pixel nearest it, as Skia
/// fills a non-anti-aliased rectangle (the line's ends and skip-ink's
/// clipped gaps alike). Each edge is given as device pixels over `scale`,
/// which at the scales Chrome ships (1.25, 1.5, 2, 2.5, 3) multiplies back
/// to the whole device pixel exactly. None where it covers no pixel.
///
/// The snapping is in CSS pixels on every platform, as measured on macOS
/// Chrome alone (see [`underline`]): whether Linux and Windows Chrome snap
/// in device pixels instead is not verified.
fn line_rect(x0: f32, x1: f32, top: f32, thickness: f32, scale: f32) -> Option<Bounds> {
    let y = (top + 0.5).floor();
    let h = thickness.floor().max(1.0);
    let px = |v: f32| (v * scale + 0.5).floor();
    let (l, r, t, b) = (px(x0), px(x1), px(y), px(y + h));
    (r > l && b > t).then(|| Bounds {
        x: l / scale,
        y: t / scale,
        width: (r - l) / scale,
        height: (b - t) / scale,
    })
}

/// A line's baseline at window `y` ([`Row::baseline`] below its top,
/// Blink's), in device pixels: on the nearest one, a half rounding up as
/// Skia draws horizontal text.
fn baseline(y: f32, scale: f32) -> f32 {
    (y * scale + 0.5).floor()
}

/// How far short of a value in Blink's layout units, in those units, one found by way of logical pixels is still it.
const SHORT: f32 = 0.25;

/// [`baseline`] of an input's line, cut to Blink's layout units: a half found by way of logical pixels falls
/// [`SHORT`] of one at a scale such as 1.5, and a value truly below a half stays there.
fn input_baseline(y: f32, scale: f32) -> f32 {
    baseline((y * scale * LAYOUT_UNITS + SHORT).floor() / LAYOUT_UNITS, 1.0)
}

/// The line gap of the font `layout` starts in, at `size`, in logical pixels: Parley's metrics leave it out.
fn line_gap(layout: &Layout<u32>, size: f32) -> f32 {
    use skrifa::MetadataProvider;
    layout
        .lines()
        .next()
        .and_then(|l| {
            let run = l.runs().next()?;
            let font = run.font();
            let font = skrifa::FontRef::from_index(font.data.data(), font.index).ok()?;
            let at = skrifa::instance::Size::new(size);
            Some(font.metrics(at, skrifa::instance::LocationRef::default()).leading)
        })
        .unwrap_or(0.0)
}

/// The baseline of an empty piece's one line: its primary font's, by
/// Blink's rounding ([`blink_box`]), else at the line's bottom.
fn empty_baseline(layout: &Layout<u32>, t: &ResolvedText) -> f32 {
    layout.root_span_metrics().map_or(t.line_height, |m| {
        blink_box(m, t.line_height, t.input_line.map(|l| l.scale)).0
    })
}

/// How many lines `layout` breaks into at `width`, counted to `cap` and
/// one past at most: what follows is not broken (Parley breaks line by
/// line), so a long paragraph is not broken whole to learn it is long.
/// Its lines are all broken when it returns `cap` or fewer.
fn lines_upto(layout: &mut Layout<u32>, width: f32, fit: &Fit, cap: usize, broken: &mut u64) -> usize {
    let n = break_fit(layout, width, fit, cap.saturating_add(1));
    *broken = broken.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
    n
}

/// Where a wrapped piece's lines break: the lines it narrows, by index and
/// in order, each to at most its width; the others at the box's width.
/// Line widths, not offsets, so that Parley's own breaker lands on the
/// breaks chosen: a line as wide as the text it was chosen to hold (and a
/// hair more) holds that text and not the next word. `pretty` narrows the
/// last lines before each forced break and the piece's end, `balance` all
/// of a short paragraph's. Kept per breaking ([`Shaped::settled`]), read in
/// place: a frame that breaks nothing again allocates nothing.
#[derive(Clone, Debug, Default, PartialEq)]
struct Fit {
    narrowed: Vec<(usize, f32)>,
}

impl Fit {
    /// The most line `line` may hold in a box `width` wide.
    fn line_width(&self, line: usize, width: f32) -> f32 {
        self.narrowed
            .binary_search_by_key(&line, |(l, _)| *l)
            .ok()
            .and_then(|i| self.narrowed.get(i))
            .map_or(width, |(_, w)| w.min(width))
    }
}

/// How much wider than the text it was chosen to hold a narrowed line is
/// let be: Parley sums advances in another order than [`pretty`] does, and
/// no word or space is this narrow.
const FIT_SLACK: f32 = 1.0 / LAYOUT_UNITS;

/// Break `layout`'s lines in a box `width` wide as `fit` says, line by
/// line and up to `most` of them: what follows is never broken. How many
/// lines it broke.
fn break_fit(layout: &mut Layout<u32>, width: f32, fit: &Fit, most: usize) -> usize {
    let mut lines = layout.break_lines();
    lines.state_mut().set_layout_max_advance(width);
    let mut n = 0_usize;
    while n < most {
        if break_line(&mut lines, width, fit.line_width(n, width)).is_none() {
            break;
        }
        n = n.saturating_add(1);
    }
    lines.finish();
    n
}

/// Break one line of `lines` at most `at` wide in a box `width` wide: a
/// narrowed line is still aligned in the whole box, as Blink places the
/// lines its `ScoreLineBreaker` chose. The line's metrics and why it
/// broke, if there was one.
fn break_line(lines: &mut BreakLines<'_, u32>, width: f32, at: f32) -> Option<(LineMetrics, BreakReason)> {
    lines.state_mut().set_line_max_advance(at);
    // Only a line break yields: its boxes are in flow, and it has no
    // height to exceed.
    let line = match lines.break_next()? {
        YieldData::LineBreak(data) => (data.metrics, data.reason),
        YieldData::MaxHeightExceeded(_) | YieldData::InlineBoxBreak(_) => (LineMetrics::default(), BreakReason::None),
    };
    if at < width {
        // Parley's alignment width for the line (doc-hidden, hence the
        // exact pin of parley in Cargo.toml).
        lines.set_prior_line_width(width);
    }
    Some(line)
}

/// Break `n` lines of `lines` greedily in a box `width` wide from `start`
/// (a state saved at a line's start), as they first broke.
fn greedy_from(lines: &mut BreakLines<'_, u32>, width: f32, start: BreakerState, n: usize) {
    lines.revert_to(start);
    for _ in 0..n {
        if break_line(lines, width, width).is_none() {
            break;
        }
    }
}

/// Most segments (what lies between two break opportunities) a pretty
/// window is scored over; more, and its lines stay greedy's. Blink sets
/// none (its candidate list only keeps 128 inline, `kInlineCapacity`), so
/// its work grows with the square of a line's opportunities: four lines of
/// thousands of CJK characters each. Twice Blink's inline capacity holds
/// four lines of any prose; the score's work is then at most this many
/// candidates, each against the starts one line back.
const PRETTY_MAX_SEGMENTS: usize = 256;

/// Most lines the probe for a window's segments breaks: a word may be cut
/// between every two graphemes (emergency breaks), each piece a line:
/// four pieces a segment, [`PRETTY_MAX_SEGMENTS`] segments.
const PRETTY_MAX_PROBE: usize = 4 * PRETTY_MAX_SEGMENTS;

/// The segments of `lines` from `start` (a state saved at a line's start)
/// to its paragraph's end, into `segments`: what lies between two break
/// opportunities, each its advance and the space that hangs at its end.
/// Breaking with no room at all, the breaker takes every opportunity, and
/// cuts a word between graphemes too where it may (emergency breaks):
/// those pieces are summed back into their word. It stops past
/// [`PRETTY_MAX_SEGMENTS`] segments or [`PRETTY_MAX_PROBE`] lines (then
/// holding more segments than are scored). How many lines it broke.
fn probe(lines: &mut BreakLines<'_, u32>, start: &BreakerState, segments: &mut Vec<(f32, f32)>) -> usize {
    lines.revert_to(start.clone());
    segments.clear();
    let mut piece = 0.0_f32;
    let mut probed = 0_usize;
    loop {
        lines.state_mut().set_line_max_advance(0.0);
        let Some(YieldData::LineBreak(d)) = lines.break_next() else {
            break;
        };
        probed = probed.saturating_add(1);
        piece += d.metrics.advance;
        if d.reason != BreakReason::Emergency {
            segments.push((piece, d.metrics.hanging_advance));
            piece = 0.0;
        }
        if segments.len() > PRETTY_MAX_SEGMENTS || probed > PRETTY_MAX_PROBE {
            segments.resize(PRETTY_MAX_SEGMENTS.saturating_add(1), (0.0, 0.0));
            break;
        }
        if d.reason == BreakReason::Explicit {
            break;
        }
    }
    probed
}

/// What `pretty` spends: lines broken, and line starts scored.
struct Work<'a> {
    lines: &'a mut u64,
    visits: &'a mut u64,
}

impl Work<'_> {
    fn broke(&mut self, n: usize) {
        *self.lines = self.lines.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
    }
}

/// Where `layout`'s lines break, as Chromium's `text-wrap: pretty`
/// (`ScoreLineBreaker`, a port of minikin's `OptimalLineBreaker`) re-breaks
/// the last lines of each paragraph in it, `layout` left broken so: a
/// forced break inside the piece (U+2028) ends a paragraph as the piece's
/// end does, and Blink scores each paragraph alone.
///
/// Its lines break greedily once, the breaker's state kept at the start of
/// each of the last [`PRETTY_MAX_LINES`]: at each paragraph's end its last
/// lines are re-broken ([`rebreak_window`]) and greedy goes on from where
/// they end, which is where it would have. The lines before a window are
/// greedy's. Only paragraphs whose lines are all shown (`most`: a clamp's):
/// a clamp that hides a paragraph's last line leaves its lines as they
/// wrap, the hidden ones never broken. The work past greedy's one pass is
/// bounded by the windows.
fn pretty(layout: &mut Layout<u32>, width: f32, size: f32, most: usize, mut work: Work<'_>) -> Fit {
    let mut lines = layout.break_lines();
    lines.state_mut().set_layout_max_advance(width);
    let mut starts: [BreakerState; PRETTY_MAX_LINES] = Default::default();
    let mut fit = Fit::default();
    let mut segments = Vec::new();
    let mut count = 0_usize;
    let mut paragraph = Greedy {
        first: 0,
        cut: None,
        end: LineMetrics::default(),
        reason: BreakReason::None,
    };
    while !lines.is_done() {
        // Kept for the line about to break; a slot is only read for lines
        // that did break (a window starts before its paragraph's end), so
        // the one saved before the breaker finds no line is never read.
        if count < most
            && let Some(slot) = starts.get_mut(count % PRETTY_MAX_LINES)
        {
            slot.clone_from(lines.state());
        }
        let Some((line, reason)) = break_line(&mut lines, width, width) else {
            break;
        };
        if count == most {
            // A line past the clamp's: the clamp hides this paragraph's
            // last line.
            work.broke(1);
            lines.revert();
            break;
        }
        if reason == BreakReason::Emergency {
            paragraph.cut = Some(count);
        }
        count = count.saturating_add(1);
        if reason == BreakReason::Explicit || lines.is_done() {
            paragraph.end = line;
            paragraph.reason = reason;
            rebreak_window(
                &mut lines,
                width,
                size,
                count,
                &paragraph,
                &starts,
                &mut fit,
                &mut segments,
                &mut work,
            );
            paragraph.first = count;
            paragraph.cut = None;
        }
    }
    lines.finish();
    fit
}

/// A paragraph `pretty` has broken greedily: its first line, the last it
/// cut inside a word (an emergency break), and its last line's metrics and
/// why that line broke (a forced break, or the piece's end).
struct Greedy {
    first: usize,
    cut: Option<usize>,
    end: LineMetrics,
    reason: BreakReason,
}

/// Re-break the last lines of a paragraph `lines` just broke greedily (up
/// to line `count`), its window, as Blink's `ScoreLineBreaker` does, the
/// lines it narrows added to `fit`; else break them as greedy did.
///
/// Only when greedy's last line is one segment (no break opportunity
/// inside) shorter than a third of the box (Blink's `ShouldOptimize`) and
/// no word in the window is cut. Every width compared leaves out the spaces
/// that hang at a line's end, as Blink's do: each segment's as the probe
/// finds it ([`probe`]), the last line's taken from its one segment
/// (Parley does not hang them on a paragraph's last line), each realised
/// line's. Past [`PRETTY_MAX_SEGMENTS`] segments the window stays greedy's.
/// The breaks are scored ([`best_breaks`]) and realised as line widths.
#[expect(clippy::too_many_arguments, reason = "one step of `pretty`'s loop, over its state")]
fn rebreak_window(
    lines: &mut BreakLines<'_, u32>,
    width: f32,
    size: f32,
    count: usize,
    paragraph: &Greedy,
    starts: &[BreakerState; PRETTY_MAX_LINES],
    fit: &mut Fit,
    segments: &mut Vec<(f32, f32)>,
    work: &mut Work<'_>,
) {
    let from = paragraph.first.max(count.saturating_sub(PRETTY_MAX_LINES));
    let window = count.saturating_sub(from);
    if window < 2 || paragraph.cut.is_some_and(|c| c >= from) {
        return;
    }
    let (Some(start), Some(last_start)) = (
        starts.get(from % PRETTY_MAX_LINES),
        starts.get(count.saturating_sub(1) % PRETTY_MAX_LINES),
    ) else {
        return;
    };
    // Greedy's last line first: one segment, its text (its trailing space
    // hung, which Parley does not hang on a paragraph's last line) shorter
    // than a third of the box. Then the whole window.
    let probed = probe(lines, last_start, segments);
    work.broke(probed);
    let end = &paragraph.end;
    let short = match segments.as_slice() {
        [(advance, hang)] => (advance - end.advance).abs() <= FIT_SLACK && (end.advance - hang) * 3.0 < width,
        _ => false,
    };
    if !short {
        greedy_from(lines, width, last_start.clone(), 1);
        work.broke(1);
        return;
    }
    let last_hang = segments.first().map_or(0.0, |s| s.1);
    let probed = probe(lines, start, segments);
    work.broke(probed);
    let chosen = if segments.len() <= PRETTY_MAX_SEGMENTS {
        best_breaks(segments, width, size, work.visits)
    } else {
        None
    };
    if let Some(widths) = chosen.filter(|w| w.len() == window) {
        lines.revert_to(start.clone());
        let mut realised = true;
        for (k, want) in widths.iter().enumerate() {
            let line = break_line(lines, width, want.min(width));
            let last = k.saturating_add(1) == window;
            let lands = line.is_some_and(|(m, reason)| {
                // The width of the text it holds, its trailing space hung
                // as the segments hang it.
                let hang = if last {
                    m.hanging_advance.max(last_hang)
                } else {
                    m.hanging_advance
                };
                (m.advance - hang + FIT_SLACK - want).abs() <= FIT_SLACK && (!last || reason == paragraph.reason)
            });
            if !lands {
                realised = false;
                break;
            }
        }
        work.broke(window);
        if realised {
            let narrowed = widths.iter().enumerate().map(|(k, w)| (from.saturating_add(k), *w));
            fit.narrowed.extend(narrowed);
            return;
        }
    }
    greedy_from(lines, width, start.clone(), window);
    work.broke(window);
}

/// Blink's penalty on breaking before a paragraph's last segment
/// (`kOrphansPenalty`).
const ORPHAN_PENALTY: f32 = 10_000.0;

/// The score of a line wider than its box (`kScoreOverfull`).
const OVERFULL: f32 = 1e12;

/// The best breaks of `segments` (each its advance and the space hanging
/// at its end) into lines of a box `width` wide, for text `size` px, as
/// Blink's `ScoreLineBreaker::Optimize` scores them for `text-wrap:
/// pretty`: the square of each line's room but the last's, a line penalty
/// of four times width × size, a penalty on leaving the last segment alone,
/// none on a hyphen (there are none yet). The width each line is let have
/// ([`Fit`]); none when there are fewer than three opportunities (Blink
/// keeps greedy's).
///
/// Each end is scored against the starts within one line of it only (two
/// pointers over the prefix widths): a start further back makes the line
/// overfull for this end and every later one, so it is passed for good,
/// all but the nearest when none is within reach (a segment wider than the
/// box), which Blink scores overfull too. `visits` counts the starts
/// scored.
fn best_breaks(segments: &[(f32, f32)], width: f32, size: f32, visits: &mut u64) -> Option<Vec<f32>> {
    let m = segments.len();
    // Candidates 0..=m: the window's start, the opportunity after each
    // segment but the last, and its end. Where the next line starts after
    // each (`pos_no_break`), and where the line ends before it if broken
    // there (`pos_if_break`).
    if m < 4 {
        return None;
    }
    let mut no_break = Vec::with_capacity(m.saturating_add(1));
    let mut if_break = Vec::with_capacity(m.saturating_add(1));
    no_break.push(0.0_f32);
    if_break.push(0.0_f32);
    let mut x = 0.0_f32;
    for &(advance, hang) in segments {
        x += advance;
        no_break.push(x);
        if_break.push(x - hang);
    }
    let penalty = |i: usize| if i.saturating_add(1) == m { ORPHAN_PENALTY } else { 0.0 };
    let line_penalty = 4.0 * width * size;
    let room = width + FIT_SLACK;
    // Per candidate: its best score, the candidate its line starts at, and
    // how many lines lead to it.
    let mut scores: Vec<(f32, usize, usize)> = Vec::with_capacity(m.saturating_add(1));
    scores.push((0.0, 0, 0));
    let mut active = 0_usize;
    for end in 1..=m {
        let last = end == m;
        let (mut best, mut best_start) = (f32::MAX, 0_usize);
        let start_edge = if_break.get(end).copied().unwrap_or(x) - room;
        let mut best_hope = 0.0_f32;
        while active.saturating_add(1) < end && no_break.get(active).is_some_and(|s| *s < start_edge) {
            active = active.saturating_add(1);
        }
        for start in active..end {
            *visits = visits.saturating_add(1);
            let Some(&(start_score, _, _)) = scores.get(start) else {
                continue;
            };
            if start_score + best_hope >= best {
                continue;
            }
            let delta = no_break.get(start).copied().unwrap_or(0.0) - start_edge;
            let (width_score, extra) = if delta < 0.0 {
                (OVERFULL, 0.0)
            } else if last {
                (0.0, 4.0 * penalty(start))
            } else {
                (delta * delta, 0.0)
            };
            if delta >= 0.0 {
                best_hope = width_score;
            }
            let score = start_score + width_score + extra;
            if score <= best {
                best = score;
                best_start = start;
            }
        }
        let lines = scores.get(best_start).map_or(0, |s| s.2).saturating_add(1);
        scores.push((best + penalty(end) + line_penalty, best_start, lines));
    }
    let mut widths = Vec::with_capacity(scores.last().map_or(0, |s| s.2));
    let mut end = m;
    while end > 0 {
        let start = scores.get(end).map_or(0, |s| s.1);
        let line = if_break.get(end).copied().unwrap_or(x) - no_break.get(start).copied().unwrap_or(0.0);
        widths.push(line + FIT_SLACK);
        end = start;
    }
    widths.reverse();
    Some(widths)
}

/// Most lines `text-wrap: pretty` re-breaks: a paragraph's last four, as
/// Chromium's (`kMaxLinesForOptimal`).
const PRETTY_MAX_LINES: usize = 4;

/// Most lines Chromium balances; longer text wraps as usual.
const BALANCE_MAX_LINES: usize = 6;

/// The least width that keeps the line count `layout` has at `width`, as
/// Chromium balances (`text-wrap: balance`), `layout` left broken so (up to
/// `most` lines, a clamp's): only a paragraph of at most
/// [`BALANCE_MAX_LINES`] lines, all of them shown; a longer one, or one a
/// clamp cuts, is never broken whole to learn it. Each balanced line is
/// aligned in the whole box ([`break_line`]).
fn balance(layout: &mut Layout<u32>, width: f32, most: usize, broken: &mut u64) -> Fit {
    let cap = BALANCE_MAX_LINES.min(most);
    let mut fit = Fit::default();
    let count = lines_upto(layout, width, &fit, cap, broken);
    if !(2..=cap).contains(&count) {
        break_fit(layout, width, &fit, most);
        return fit;
    }
    fit.narrowed = (0..count).map(|line| (line, width)).collect();
    let all = |fit: &mut Fit, at: f32| {
        for (_, w) in &mut fit.narrowed {
            *w = at;
        }
    };
    let (mut fits, mut wraps) = (width, 0.0_f32);
    while fits - wraps > 1.0 / LAYOUT_UNITS {
        let mid = (fits + wraps) / 2.0;
        all(&mut fit, mid);
        if lines_upto(layout, width, &fit, count, broken) == count {
            fits = mid;
        } else {
            wraps = mid;
        }
    }
    all(&mut fit, fits);
    break_fit(layout, width, &fit, most);
    fit
}

gui_api! {
    internal
    /// Where a frame's primitives are recorded: the scene's items, its scale
    /// and the clip that applies.
    pub struct Target<'a> {
        /// Display list to which painted text primitives are appended.
        pub items: &'a mut Vec<Item>,
        /// Physical pixels per logical pixel.
        pub scale: f32,
        /// The physical size painted.
        pub size: (u32, u32),
        /// What is recorded at all, in the target's space (Chromium's cull
        /// rect): text lines outside it are left out.
        pub cull: Option<Bounds>,
        /// Whether box edges snap to device pixels: only where the transform to
        /// the screen keeps the pixel grid (ADR-0020).
        pub snap: bool,
    }
}

impl Target<'_> {
    /// `b` as painted: snapped to device pixels where edges snap.
    #[must_use]
    pub fn snapped(&self, b: Bounds) -> Bounds {
        if self.snap { b.snapped(self.scale) } else { b }
    }

    /// Fill a logical-pixel rectangle with corners of radius `radius`.
    pub fn fill_rounded(&mut self, b: Bounds, radius: f32, color: Color) {
        if radius <= 0.0 {
            self.fill_rect(b, color);
            return;
        }
        self.items.push(Item::RoundedRect {
            bounds: b,
            radius: crate::style::Corners::all(radius),
            color,
        });
    }

    /// Fill a logical-pixel rectangle with a solid colour.
    pub fn fill_rect(&mut self, b: Bounds, color: Color) {
        self.items.push(Item::Rect { bounds: b, color });
    }
}

/// Physical pixel size of a logical length, at least 1.
#[must_use]
pub fn physical(len: f32, scale: f32) -> u32 {
    f32_to_u32((len * scale).round()).max(1)
}

/// A logical position in whole physical pixels.
#[must_use]
pub fn physical_pos(v: f32, scale: f32) -> i32 {
    crate::convert::f32_to_i32((v * scale).round())
}

/// Logical pixels from a physical integer.
#[must_use]
pub fn logical(v: i32, scale: f32) -> f32 {
    i32_to_f32(v) / scale
}

#[cfg(test)]
mod tests;
