//! Unscrolled geometry from the broken pieces that paint will draw.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ops::Range;
use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;

use crate::convert::f64_to_f32;
use crate::edit::{RangeValue, Shown, TextField, TextRange};
use crate::element::{MarkMeaning, TextMark};
use crate::geometry::{Bounds, NodeId};
use crate::reactive::Signal;
use crate::style::{ResolvedText, TextDecoration};

use super::{
    Affinity, DisplayText, Layout, Paragraph, ParleyCursor, PositionedLayoutItem, Row, TextSystem, placed_units,
    run_clusters, unit_selection,
};

/// A contiguous visual fragment of a logical range, in the node's text box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RangeRect {
    /// The fragment in unscrolled text-box coordinates.
    pub bounds: Bounds,
    /// Zero-based visual line number.
    pub line: u32,
    /// Whether the fragment reads from right to left.
    pub rtl: bool,
}

/// The vertical position and metrics of a visual line in a text box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineBox {
    /// Zero-based visual line number.
    pub line: u32,
    /// The top in unscrolled text-box coordinates.
    pub top: f32,
    /// The used height of the line.
    pub height: f32,
    /// The baseline in unscrolled text-box coordinates.
    pub baseline: f32,
}

/// Reactive reference to a mounted paragraph or input's laid-out text.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct TextRef {
    geometry: Signal<Option<Rc<Attached>>>,
}

crate::engine::engine_local! {
    [Fresh] static LAYING_OUT: Cell<Option<TextRef>> = const { Cell::new(None) };
    [Fresh] static BUILDING: RefCell<Option<Vec<BuildRef>>> = const { RefCell::new(None) };
}

struct BuildRef {
    reference: TextRef,
    read: Option<&'static Location<'static>>,
    tracked: bool,
    attached: bool,
}
crate::engine::parts_whole!(BuildRef);

struct RestoreBuild(Option<Vec<BuildRef>>);

impl Drop for RestoreBuild {
    fn drop(&mut self) {
        let _restored = BUILDING.try_with(|refs| refs.replace(self.0.take()));
    }
}

struct RestoreRef(Option<TextRef>);

impl Drop for RestoreRef {
    fn drop(&mut self) {
        let _restored = LAYING_OUT.try_with(|reference| reference.set(self.0));
    }
}

struct Attached {
    id: NodeId,
    input: Option<(TextField, Shown, RangeValue)>,
    geometry: Rc<RangeGeometry>,
}

impl PartialEq for Attached {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && std::ptr::eq(self, other)
    }
}

impl std::fmt::Debug for TextRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextRef").finish_non_exhaustive()
    }
}

impl TextRef {
    /// Make a reference to attach with `text_ref`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            geometry: Signal::new(None),
        }
    }

    /// Cover the visible part of a range, in order by visual line and x.
    #[must_use]
    #[track_caller]
    pub fn rects(&self, range: TextRange) -> Vec<RangeRect> {
        let site = Location::caller();
        self.query(site, |attached| {
            attached.map_or_else(Vec::new, |attached| {
                let Some(bytes) = attached.shown_range(range, site) else {
                    return Vec::new();
                };
                attached.geometry.rects(bytes)
            })
        })
    }

    /// Map a range to the current value, or return `None` if it is stale.
    #[must_use]
    #[track_caller]
    pub fn map(&self, range: TextRange) -> Option<TextRange> {
        let site = Location::caller();
        self.query(site, |attached| attached?.map(range, site))
    }

    /// The visible line boxes the range touches, in visual order.
    #[must_use]
    #[track_caller]
    pub fn lines(&self, range: TextRange) -> Vec<LineBox> {
        let site = Location::caller();
        self.query(site, |attached| {
            attached.map_or_else(Vec::new, |attached| {
                let Some(bytes) = attached.shown_range(range, site) else {
                    return Vec::new();
                };
                let mut lines = Vec::new();
                for rect in attached.geometry.rects(bytes) {
                    if lines.last().is_none_or(|previous: &LineBox| previous.line != rect.line)
                        && let Some(line) = attached.geometry.line(rect.line)
                    {
                        lines.push(line);
                    }
                }
                lines
            })
        })
    }

    fn attached(&self) -> Option<Rc<Attached>> {
        self.geometry.is_alive().then(|| self.geometry.get()).flatten()
    }

    fn query<R>(&self, site: &'static Location<'static>, read: impl FnOnce(Option<Rc<Attached>>) -> R) -> R {
        if LAYING_OUT.with(Cell::get) == Some(*self) {
            crate::field::text_range_fault("text-geometry-self-read", site);
            return read(None);
        }
        match self.build_ref(Some(site)) {
            Some(true) => read(None),
            Some(false) => crate::reactive::untracked(|| read(self.attached())),
            None => read(self.attached()),
        }
    }

    /// Record a read or an attachment in the current build. A read before
    /// attachment can only be recognized as a self-read once the build ends.
    fn build_ref(&self, site: Option<&'static Location<'static>>) -> Option<bool> {
        BUILDING.with(|refs| {
            let mut refs = refs.borrow_mut();
            let refs = refs.as_mut()?;
            let i = refs
                .iter()
                .position(|entry| entry.reference == *self)
                .unwrap_or(refs.len());
            if i == refs.len() {
                refs.push(BuildRef {
                    reference: *self,
                    read: None,
                    tracked: false,
                    attached: false,
                });
            }
            let entry = refs.get_mut(i)?;
            if let Some(site) = site {
                entry.read.get_or_insert(site);
                entry.tracked |= crate::reactive::tracking();
            } else {
                entry.attached = true;
            }
            Some(entry.attached)
        })
    }

    pub(crate) fn declared(&self) {
        let _attached = self.build_ref(None);
    }

    /// A body may return a retained description instead of calling its
    /// setters during this build. Check the output when there were reads.
    pub(crate) fn built(root: &crate::Element) {
        BUILDING.with(|refs| {
            let mut refs = refs.borrow_mut();
            let Some(refs) = refs.as_mut() else { return };
            refs.retain(|entry| entry.read.is_some());
            if refs.is_empty() {
                return;
            }
            for entry in refs.iter_mut() {
                entry.attached = false;
            }
            let mut pending = vec![root];
            while let Some(element) = pending.pop() {
                if let Some(reference) = element.common().and_then(|common| common.text_ref)
                    && let Some(entry) = refs.iter_mut().find(|entry| entry.reference == reference)
                {
                    entry.attached = true;
                }
                if let crate::Element::Deferred(layer) = element {
                    pending.push(&layer.child);
                } else if let Some(children) = element.kids() {
                    pending.extend(children);
                }
            }
        });
    }

    pub(crate) fn during_build<R>(f: impl FnOnce() -> R) -> R {
        let restore = RestoreBuild(BUILDING.with(|refs| refs.replace(Some(Vec::new()))));
        let result = f();
        let refs = BUILDING.with(|refs| refs.take()).unwrap_or_default();
        drop(restore);
        for entry in refs {
            let Some(site) = entry.read else { continue };
            if entry.attached {
                crate::field::text_range_fault("text-geometry-self-read", site);
            } else if entry.tracked
                && let Some(attached) = entry.reference.attached()
                && let Some((field, _, _)) = attached.input.as_ref()
                && field.is_alive()
            {
                let _revision = field.revision();
            }
        }
        result
    }

    pub(crate) fn during_layout<R>(reference: Option<Self>, f: impl FnOnce() -> R) -> R {
        let Some(reference) = reference else { return f() };
        let _restore = RestoreRef(LAYING_OUT.with(|r| r.replace(Some(reference))));
        f()
    }

    pub(crate) fn mount(self, id: NodeId, site: &'static Location<'static>) -> TextMount {
        TextMount(crate::engine::Ends::new(Mounted {
            reference: self,
            id,
            site,
        }))
    }
}

impl Attached {
    fn map(&self, range: TextRange, site: &'static Location<'static>) -> Option<TextRange> {
        if let Some((field, _, _)) = &self.input {
            return field.map_range(range, site);
        }
        let range = range.validate(self.geometry.len(), site)?;
        Some(TextRange::new(range))
    }

    fn shown_range(&self, range: TextRange, site: &'static Location<'static>) -> Option<Range<usize>> {
        if let Some((field, shown, value)) = &self.input {
            if !field.is_alive() {
                return None;
            }
            let _revision = field.revision();
            return value.shown_range(value.map(range, site)?, shown);
        }
        range.validate(self.geometry.len(), site)
    }
}

/// Held by the live node so the reference cannot query a removed node. Its
/// end releases the published geometry in the world that mounted it
/// ([`crate::engine::Ends`], ADR-0035 D1): a layout node dropped inside a
/// check writes no live signal.
pub(crate) struct TextMount(crate::engine::Ends<Mounted>);

impl std::ops::Deref for TextMount {
    type Target = Mounted;
    fn deref(&self) -> &Mounted {
        &self.0
    }
}

/// A [`TextMount`]'s reference and the node it is mounted on.
pub(crate) struct Mounted {
    pub(crate) reference: TextRef,
    id: NodeId,
    site: &'static Location<'static>,
}

impl Mounted {
    pub(crate) fn publish(&self, input: Option<(TextField, Shown, RangeValue)>, geometry: Rc<RangeGeometry>) {
        let signal = self.reference.geometry;
        if !signal.is_alive() {
            return;
        }
        if let Some(old) = signal.with_untracked(Clone::clone) {
            if old.id != self.id {
                crate::field::text_range_fault("duplicate-text-ref", self.site);
                return;
            }
            let same_input = match (&old.input, &input) {
                (Some((a, first, _)), Some((b, second, _))) => a == b && first.same_source(second),
                (None, None) => true,
                _ => false,
            };
            if (Rc::ptr_eq(&old.geometry, &geometry) || old.geometry.same(&geometry)) && same_input {
                return;
            }
        }
        signal.set(Some(Rc::new(Attached {
            id: self.id,
            input,
            geometry,
        })));
    }
    /// A retained offstage node releases the published geometry.
    pub(crate) fn unpublish(&self) {
        let geometry = self.reference.geometry;
        if geometry.is_alive() && geometry.with_untracked(|g| g.as_ref().is_some_and(|g| g.id == self.id)) {
            geometry.set(None);
        }
    }
}

impl crate::engine::Ending for Mounted {
    fn end(self) {
        self.unpublish();
    }
}

struct Piece {
    bytes: Range<usize>,
    top: f32,
    shift: f32,
    lead: usize,
    first_line: u32,
    lines: usize,
    hard_break: bool,
    rtl: bool,
    layout: Arc<Layout<u32>>,
    rows: Arc<Vec<Row>>,
    graphemes: Option<Arc<GraphemeCheckpoints>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CutUnit {
    from: usize,
    to: usize,
    x: f32,
    width: f32,
    laid: f32,
    advance: f32,
}

enum LastLine {
    Prefix(Piece),
    Packed { line: usize, units: Vec<CutUnit> },
}

/// A query view of the live broken pieces. The layout and rows are shared
/// with shaping. Width changes retain the previous breaking until published.
pub(crate) struct RangeGeometry {
    source: Arc<str>,
    /// Logical byte of each inline object (with the preceding objects omitted).
    objects: Vec<usize>,
    display: Option<Arc<DisplayText>>,
    pieces: Vec<Piece>,
    last: Option<LastLine>,
    origin: (f32, f32),
    width: Option<f32>,
    line_height: f32,
}

impl std::fmt::Debug for RangeGeometry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RangeGeometry")
            .field("pieces", &self.pieces.len())
            .finish_non_exhaustive()
    }
}

/// Resolved once at placement and reused by paint, access and hit testing.
#[derive(Clone, Debug, Default)]
pub(crate) struct PlacedMarks {
    pub(crate) fragments: Vec<MarkFragment>,
    pub(crate) attributes: Vec<MarkAttribute>,
    pub(crate) actions: BTreeMap<crate::MarkKey, MarkAction>,
    /// The bytes of the paragraph its area has selected, whose fragments are
    /// the highlight.
    pub(crate) selected: Option<(usize, usize)>,
    /// The handles of the ends of a selection that lie in it.
    pub(crate) handles: Vec<super::handle::Handle>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MarkAction {
    pub(crate) range: Range<usize>,
    pub(crate) fragments: Vec<Bounds>,
}

impl PartialEq for PlacedMarks {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || (self.fragments == other.fragments
                && self.attributes == other.attributes
                && self.actions == other.actions
                && self.selected == other.selected
                && self.handles == other.handles)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MarkFragment {
    pub(crate) rect: RangeRect,
    pub(crate) fill: Option<crate::Color>,
    pub(crate) line: Option<TextDecoration>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MarkAttribute {
    pub(crate) range: Range<usize>,
    pub(crate) meaning: Option<MarkMeaning>,
    pub(crate) line: Option<TextDecoration>,
}

impl PlacedMarks {
    pub(crate) fn push(&mut self, geometry: &RangeGeometry, mark: &TextMark, bytes: Range<usize>) {
        if bytes.is_empty() && mark.acts.is_none() {
            return;
        }
        #[cfg(test)]
        MARK_BOXES.with(|count| count.set(count.get().saturating_add(1)));
        let rects = geometry.rects(bytes.clone());
        if rects.is_empty() {
            return;
        }
        if mark.acts.is_some() {
            self.actions.entry(mark.key).or_insert_with(|| MarkAction {
                range: geometry.source_bytes(bytes.clone()),
                fragments: rects.iter().map(|r| r.bounds).collect(),
            });
        }
        if !bytes.is_empty() && (mark.fill.is_some() || mark.line.is_some()) {
            self.fragments.extend(rects.into_iter().map(|rect| MarkFragment {
                rect,
                fill: mark.fill,
                line: mark.line,
            }));
        }
        if !bytes.is_empty() && (mark.meaning.is_some() || mark.line.is_some()) {
            let range = geometry.source_bytes(bytes);
            self.attributes.push(MarkAttribute {
                range,
                meaning: mark.meaning,
                line: mark.line,
            });
        }
    }

    pub(crate) fn sort_by_line(&mut self) {
        self.fragments.sort_by_key(|fragment| fragment.rect.line);
    }
}

#[cfg(test)]
crate::engine::engine_local! {
    [Fork] static MARK_BOXES: Cell<u64> = const { Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn take_mark_boxes() -> u64 {
    MARK_BOXES.with(|count| count.replace(0))
}

impl TextSystem {
    pub(crate) fn range_geometry(
        &mut self,
        source: Arc<str>,
        p: Paragraph<'_>,
        t: &ResolvedText,
        width: Option<f32>,
        origin: (f32, f32),
    ) -> RangeGeometry {
        let objects = p
            .boxes
            .iter()
            .enumerate()
            .map(|(i, slot)| slot.at.saturating_sub(i.saturating_mul(super::OBJECT.len_utf8())))
            .collect();
        let display = self.cases.get(p, t.case, self.frame);
        if let Some(display) = &display {
            display
                .source_graphemes
                .get_or_init(|| GraphemeCheckpoints::new(&source));
        }
        let p = display.as_ref().map_or(p, |d| d.paragraph());
        let laid = self.laid_out(p, t, width);
        let cut = self.cut(p, &laid, t, width);
        let (mut first_line, mut last) = (0_u32, None);
        let mut pieces = Vec::with_capacity(laid.len());
        for (index, (piece, top)) in laid.iter().enumerate() {
            let Some(s) = self.shaped.get(&piece.hash) else {
                continue;
            };
            let cutting = cut.filter(|c| c.piece == index);
            let lines = cutting.map_or(s.rows.len().max(1), |c| c.line.saturating_add(1));
            let snapshot = Piece {
                bytes: piece.start..piece.end,
                top: *top + origin.1,
                shift: s.shift + origin.0,
                lead: s.key.lead,
                first_line,
                lines,
                hard_break: cutting.is_none() && p.content.as_bytes().get(piece.end) == Some(&b'\n'),
                rtl: s.key.rtl,
                layout: s.layout.clone(),
                rows: s.rows.clone(),
                graphemes: display.is_none().then(|| {
                    s.graphemes
                        .get_or_init(|| {
                            Arc::new(GraphemeCheckpoints::new(
                                s.content.get(s.key.lead..).unwrap_or_default(),
                            ))
                        })
                        .clone()
                }),
            };
            if let Some(c) = cutting {
                if let Some(prefix) = c.prefix.and_then(|k| self.shaped.get(&k.hash).map(|s| (k, s))) {
                    let (k, kept) = prefix;
                    last = Some(LastLine::Prefix(Piece {
                        bytes: k.start..k.end,
                        shift: c.dx + origin.0,
                        lead: kept.key.lead,
                        layout: kept.layout.clone(),
                        ..snapshot.on_line(c.line)
                    }));
                } else {
                    let mut units = Vec::new();
                    placed_units(s, c, &self.trims, |x, width, laid, advance, (from, to)| {
                        units.push(CutUnit {
                            from,
                            to,
                            x: x + origin.0,
                            width,
                            laid,
                            advance,
                        });
                    });
                    last = Some(LastLine::Packed { line: c.line, units });
                }
            }
            pieces.push(snapshot);
            first_line = first_line.saturating_add(usize_to_u32(lines));
            if cutting.is_some() {
                break;
            }
        }
        RangeGeometry {
            source,
            objects,
            display,
            pieces,
            last,
            origin,
            width,
            line_height: t.line_height,
        }
    }
}

impl Piece {
    fn on_line(&self, line: usize) -> Self {
        Self {
            bytes: self.bytes.clone(),
            top: self.top,
            shift: self.shift,
            lead: self.lead,
            first_line: self.first_line.saturating_add(usize_to_u32(line)),
            lines: 1,
            hard_break: false,
            rtl: self.rtl,
            layout: self.layout.clone(),
            rows: Arc::new(self.rows.get(line).copied().into_iter().collect()),
            graphemes: self.graphemes.clone(),
        }
    }

    fn line(&self, index: usize, line_height: f32) -> LineBox {
        let row = self.rows.get(index);
        let top = self.top + row.map_or(0.0, |r| r.top);
        LineBox {
            line: self.first_line.saturating_add(usize_to_u32(index)),
            top,
            height: row.map_or(line_height, |r| r.height),
            baseline: top + row.map_or(line_height, |r| r.baseline),
        }
    }

    fn local(&self, byte: usize) -> usize {
        byte.saturating_sub(self.bytes.start).saturating_add(self.lead)
    }

    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.layout, &other.layout)
            && self.bytes == other.bytes
            && self.top.to_bits() == other.top.to_bits()
            && self.shift.to_bits() == other.shift.to_bits()
            && self.lines == other.lines
    }

    fn line_at(&self, local: usize) -> usize {
        selection_line(&self.layout, local)
    }

    fn rects(&self, bytes: &Range<usize>, lines: usize, line_height: f32, out: &mut Vec<RangeRect>) {
        let from = self.local(bytes.start);
        if bytes.is_empty() {
            if self.bytes.contains(&bytes.start) || bytes.start == self.bytes.end {
                let index = self.line_at(from);
                if index < lines {
                    let caret = ParleyCursor::from_byte_index(&self.layout, from, Affinity::Downstream);
                    let x = f64_to_f32(caret.geometry(&self.layout, 1.0).x0) + self.shift;
                    let rtl = parley::Cluster::from_byte_index(&self.layout, from)
                        .map_or(self.rtl, |cluster| cluster.is_rtl());
                    push(out, self.line(index, line_height), x, x + 1.0, rtl, false);
                }
            }
            return;
        }
        let to = self.local(bytes.end.min(self.bytes.end));
        if from >= to {
            if lines != 0 && self.hard_break && bytes.start <= self.bytes.end && bytes.end > self.bytes.end {
                let caret = ParleyCursor::from_byte_index(&self.layout, to, Affinity::Upstream);
                let x = f64_to_f32(caret.geometry(&self.layout, 1.0).x0) + self.shift;
                push(
                    out,
                    self.line(lines.saturating_sub(1), line_height),
                    x,
                    x + 1.0,
                    self.rtl,
                    false,
                );
            }
            return;
        }

        let first = self.line_at(from);
        let end = self.line_at(to.saturating_sub(1)).saturating_add(1).min(lines);
        for index in first..end {
            let line = self.line(index, line_height);
            visual_selection(&self.layout, index, from..to, |left, right, rtl| {
                push(out, line, left + self.shift, right + self.shift, rtl, true);
            });
        }
    }

    fn cut_rects(
        &self,
        bytes: &Range<usize>,
        index: usize,
        line_height: f32,
        units: &[CutUnit],
        out: &mut Vec<RangeRect>,
    ) {
        let line = self.line(index, line_height);
        let (from, to) = (self.local(bytes.start), self.local(bytes.end));
        let at = |i, affinity| {
            f64_to_f32(
                ParleyCursor::from_byte_index(&self.layout, i, affinity)
                    .geometry(&self.layout, 1.0)
                    .x0,
            )
        };
        for u in units {
            let rtl =
                parley::Cluster::from_byte_index(&self.layout, u.from).map_or(self.rtl, |cluster| cluster.is_rtl());
            if bytes.is_empty() && u.from <= from && from <= u.to {
                let x = u.x + (at(from, Affinity::Downstream) - u.laid).clamp(0.0, u.width.max(0.0));
                push(out, line, x, x + 1.0, rtl, false);
                break;
            }
            if let Some((left, right)) =
                unit_selection(&self.layout, (from, to), (u.from, u.to), (u.laid, u.advance, u.width))
            {
                push(out, line, u.x + left, u.x + right, rtl, true);
            }
        }
    }
}

pub(super) fn selection_line(layout: &Layout<u32>, at: usize) -> usize {
    parley::Cluster::from_byte_index(layout, at)
        .map_or_else(|| layout.len().saturating_sub(1), |cluster| cluster.path().line_index())
}

/// Walk selected visual advances. Positioned runs already account for
/// intervening inline boxes. Only the edge lines require per-cluster work.
pub(super) fn visual_selection(
    layout: &Layout<u32>,
    index: usize,
    bytes: Range<usize>,
    mut emit: impl FnMut(f32, f32, bool),
) {
    let Some(row) = layout.get(index) else { return };
    let row_bytes = row.text_range();
    let full_line = bytes.start <= row_bytes.start && bytes.end >= row_bytes.end;
    let mut clusters = None;
    for item in row.items() {
        let PositionedLayoutItem::GlyphRun(run) = item else {
            continue;
        };
        let rtl = run.run().is_rtl();
        let mut x = run.offset();
        if full_line {
            emit(x, x + run.advance(), rtl);
        } else {
            for cluster in run_clusters(&mut clusters, &run, || run.run().visual_clusters()) {
                let next = x + cluster.advance();
                let cluster = cluster.text_range();
                if cluster.start < bytes.end && bytes.start < cluster.end {
                    emit(x, next, rtl);
                }
                x = next;
            }
        }
    }
}

fn usize_to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn push(out: &mut Vec<RangeRect>, line: LineBox, left: f32, right: f32, rtl: bool, merge: bool) {
    if left >= right {
        return;
    }
    if merge
        && let Some(last) = out.last_mut()
        && last.line == line.line
        && last.rtl == rtl
        && (last.bounds.right() - left).abs() <= super::noise(left)
    {
        last.bounds.width = right - last.bounds.x;
        return;
    }
    out.push(RangeRect {
        bounds: Bounds {
            x: left,
            y: line.top,
            width: right - left,
            height: line.height,
        },
        line: line.line,
        rtl,
    });
}

impl RangeGeometry {
    pub(crate) fn len(&self) -> usize {
        self.source
            .len()
            .saturating_sub(self.objects.len().saturating_mul(super::OBJECT.len_utf8()))
    }

    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.source, &other.source)
            && self.origin == other.origin
            && self.width == other.width
            && self.line_height.to_bits() == other.line_height.to_bits()
            && self.objects == other.objects
            && match (&self.display, &other.display) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && self.pieces.len() == other.pieces.len()
            && self.pieces.iter().zip(&other.pieces).all(|(a, b)| a.same(b))
            && match (&self.last, &other.last) {
                (Some(LastLine::Prefix(a)), Some(LastLine::Prefix(b))) => a.same(b),
                (Some(LastLine::Packed { line: a, units: x }), Some(LastLine::Packed { line: b, units: y })) => {
                    a == b && x == y
                }
                (None, None) => true,
                _ => false,
            }
    }

    fn source_bytes(&self, bytes: Range<usize>) -> Range<usize> {
        let map_inline = |byte: usize, downstream| {
            let n = self
                .objects
                .partition_point(|at| *at < byte || (*at == byte && downstream));
            byte.saturating_add(n.saturating_mul(super::OBJECT.len_utf8()))
        };
        let empty = bytes.is_empty();
        let start = map_inline(bytes.start, true);
        let end = map_inline(bytes.end, empty);
        let start = self.snap_source(start, false);
        let end = if empty { start } else { self.snap_source(end, true) };
        start..end
    }

    fn snap_source(&self, at: usize, forward: bool) -> usize {
        if let Some(display) = self.display.as_ref().and_then(|d| d.source_graphemes.get()) {
            return display.snap(&self.source, at, forward);
        }
        if self.source.as_bytes().get(at.saturating_sub(1)..=at) == Some(b"\r\n") {
            return if forward {
                at.saturating_add(1)
            } else {
                at.saturating_sub(1)
            };
        }
        if ascii_boundary(&self.source, at) {
            return at.min(self.source.len());
        }
        let i = self.pieces.partition_point(|p| p.bytes.end <= at);
        let Some(piece) = self.pieces.get(i).filter(|p| p.bytes.contains(&at)) else {
            return at;
        };
        let Some(graphemes) = &piece.graphemes else { return at };
        let start = piece.bytes.start;
        let source = self.source.get(piece.bytes.clone()).unwrap_or_default();
        start.saturating_add(graphemes.snap(source, at.saturating_sub(start), forward))
    }

    fn display_bytes(&self, bytes: Range<usize>) -> Range<usize> {
        let bytes = self.source_bytes(bytes);
        let case = |at| self.display.as_ref().map_or(at, |d| d.display(at));
        case(bytes.start)..case(bytes.end)
    }

    pub(crate) fn line(&self, line: u32) -> Option<LineBox> {
        let n = self.pieces.partition_point(|p| p.first_line <= line);
        let piece = self.pieces.get(n.checked_sub(1)?)?;
        let index = usize::try_from(line.checked_sub(piece.first_line)?).ok()?;
        (index < piece.lines).then(|| piece.line(index, self.line_height))
    }

    pub(crate) fn rects(&self, bytes: Range<usize>) -> Vec<RangeRect> {
        let bytes = self.display_bytes(bytes);
        let mut out = Vec::new();
        let first = self.pieces.partition_point(|p| p.bytes.end < bytes.start);
        for (index, piece) in self.pieces.iter().enumerate().skip(first) {
            if bytes.end < piece.bytes.start {
                break;
            }
            let tail = self
                .last
                .as_ref()
                .filter(|_| index.saturating_add(1) == self.pieces.len());
            let lines = piece.lines.saturating_sub(usize::from(tail.is_some()));
            piece.rects(&bytes, lines, self.line_height, &mut out);
            match tail {
                Some(LastLine::Prefix(prefix)) => prefix.rects(&bytes, 1, self.line_height, &mut out),
                Some(LastLine::Packed { line, units }) => {
                    piece.cut_rects(&bytes, *line, self.line_height, units, &mut out)
                }
                None => {}
            }
        }
        out
    }
}

fn ascii_boundary(text: &str, at: usize) -> bool {
    at == 0
        || at >= text.len()
        || text
            .as_bytes()
            .get(at.saturating_sub(1)..=at)
            .is_some_and(|pair| pair.is_ascii() && pair != b"\r\n")
}

const GRAPHEME_CONTEXT: usize = 64;

/// Restart positions known to be real ICU grapheme boundaries. A query
/// reads at most two blocks of context, except within an oversized cluster.
/// The two ends of an oversized cluster are both checkpoints. Starting
/// at a real boundary also preserves regional-indicator pairing.
pub(super) struct GraphemeCheckpoints(Vec<usize>);

impl GraphemeCheckpoints {
    pub(super) fn new(text: &str) -> Self {
        let mut checkpoints = Vec::new();
        if !text.is_ascii() {
            let mut previous = 0;
            let mut anchor = 0;
            for at in icu_segmenter::GraphemeClusterSegmenter::new().segment_str(text) {
                if at.saturating_sub(anchor) >= GRAPHEME_CONTEXT {
                    if at.saturating_sub(previous) > GRAPHEME_CONTEXT && previous > anchor {
                        checkpoints.push(previous);
                    }
                    checkpoints.push(at);
                    anchor = at;
                }
                previous = at;
            }
        }
        Self(checkpoints)
    }

    pub(super) fn snap(&self, text: &str, at: usize, forward: bool) -> usize {
        if ascii_boundary(text, at) {
            return at.min(text.len());
        }
        if text.as_bytes().get(at.saturating_sub(1)..=at) == Some(b"\r\n") {
            return if forward {
                at.saturating_add(1)
            } else {
                at.saturating_sub(1)
            };
        }
        let n = self.0.partition_point(|&anchor| anchor <= at);
        let start = self.0.get(..n).and_then(|anchors| anchors.last()).copied().unwrap_or(0);
        let Some(context) = text.get(start..) else { return at };
        let mut previous = start;
        for offset in icu_segmenter::GraphemeClusterSegmenter::new().segment_str(context) {
            let bound = start.saturating_add(offset);
            if bound >= at {
                return if forward || bound == at { bound } else { previous };
            }
            previous = bound;
        }
        at
    }
}

#[cfg(test)]
pub(crate) fn range_rects_agree_with_text_runs(
    runs: &[crate::text::TextRun],
    bytes: Range<usize>,
    actual: &[RangeRect],
) -> bool {
    tests::agree(&tests::referee(runs, bytes), actual)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(debug_assertions)]
    #[test]
    #[ignore = "deterministic allocation counter for range snapping"]
    fn text_range_measure_local_snap() {
        let mut system = TextSystem::new();
        let style = ResolvedText::root(crate::Color::BLACK);
        let mut allocated = Vec::new();
        for words in [32, 4096] {
            let source: Arc<str> = format!("é {}", "word ".repeat(words)).into();
            let geometry = system.range_geometry(source.clone(), (&*source).into(), &style, None, (0.0, 0.0));
            let (boxes, bytes) = crate::heap::allocated_bytes(|| geometry.rects(0..1));
            assert_eq!(boxes, geometry.rects(0..2));
            assert_eq!(boxes.len(), 1);
            allocated.push(bytes);
        }
        let [short, long] = allocated.as_slice() else {
            panic!("both workloads were measured")
        };
        assert_eq!(
            short, long,
            "snapping a single accented letter must cost the same at both lengths"
        );
        println!("TEXT-RANGE-MEASURE grapheme_snap: short_bytes {short} long_bytes {long}");
    }

    #[test]
    fn text_range_local_snap_matches_icu_across_restart_points() {
        for source in [
            format!("{}🇧é", "🇦".repeat(129)),
            format!("é👩{}‍💻z", "\u{301}".repeat(98)),
            format!("{}क\r\n\u{600}a", "क्".repeat(70)),
        ] {
            let checkpoints = GraphemeCheckpoints::new(&source);
            let boundaries: Vec<_> = icu_segmenter::GraphemeClusterSegmenter::new()
                .segment_str(&source)
                .collect();
            for at in 0..=source.len() {
                let before = boundaries
                    .iter()
                    .copied()
                    .take_while(|&edge| edge <= at)
                    .last()
                    .unwrap_or(0);
                let after = boundaries
                    .iter()
                    .copied()
                    .find(|&edge| edge >= at)
                    .unwrap_or(source.len());
                assert_eq!(checkpoints.snap(&source, at, false), before, "previous edge at {at}");
                assert_eq!(checkpoints.snap(&source, at, true), after, "next edge at {at}");
            }
        }
    }

    // The AccessKit consumer builds each box from the endpoint character
    // positions in a text run. This path does not call range_geometry,
    // rects, or any of the Parley glyph-run fragment walking above.
    pub(super) fn referee(runs: &[crate::text::TextRun], bytes: Range<usize>) -> Vec<RangeRect> {
        let mut rects = Vec::new();
        for run in runs.iter().filter(|run| !run.hidden) {
            let mut edges: Option<(f32, f32)> = None;
            let mut from = run.range.start;
            for ((len, x), width) in run.lengths.iter().zip(&run.positions).zip(&run.widths) {
                let to = from.saturating_add(usize::from(*len));
                if bytes.start < to && from < bytes.end && *width > 0.0 {
                    let left = if run.rtl {
                        run.bounds.right() - x - width
                    } else {
                        run.bounds.x + x
                    };
                    edges = Some(edges.map_or((left, left + width), |(a, b)| (a.min(left), b.max(left + width))));
                }
                from = to;
            }
            if let Some((a, b)) = edges {
                rects.push(RangeRect {
                    bounds: Bounds {
                        x: a,
                        width: b - a,
                        ..run.bounds
                    },
                    line: usize_to_u32(run.line),
                    rtl: run.rtl,
                });
            }
        }
        rects.sort_by(|a, b| a.line.cmp(&b.line).then_with(|| a.bounds.x.total_cmp(&b.bounds.x)));
        // AccessKit can split adjacent characters of the same visual run
        // into separate nodes. Coalesce their touching boxes for the
        // range API's visual-run contract.
        let mut visual: Vec<RangeRect> = Vec::new();
        for rect in rects {
            if let Some(previous) = visual.last_mut()
                && previous.line == rect.line
                && previous.rtl == rect.rtl
                && rect.bounds.x <= previous.bounds.right() + 0.01
            {
                previous.bounds = previous.bounds.union(&rect.bounds);
            } else {
                visual.push(rect);
            }
        }
        visual
    }

    pub(super) fn agree(expected: &[RangeRect], actual: &[RangeRect]) -> bool {
        expected.len() == actual.len()
            && expected.iter().zip(actual).all(|(a, b)| {
                a.line == b.line
                    && a.rtl == b.rtl
                    && (a.bounds.x - b.bounds.x).abs() <= 1.0
                    && (a.bounds.right() - b.bounds.right()).abs() <= 1.0
                    && (a.bounds.y - b.bounds.y).abs() <= 1.0
                    && (a.bounds.bottom() - b.bounds.bottom()).abs() <= 1.0
            })
    }

    #[test]
    fn text_range_geometry_agrees_with_accesskit_character_positions() {
        let mut system = TextSystem::new();
        let source: Arc<str> = "text אבג xyz\nffi ß 👩‍💻 end".into();
        let style = ResolvedText {
            case: crate::style::TextCase::Upper,
            ..ResolvedText::root(crate::Color::BLACK)
        };
        let width = Some(220.0);
        let geometry = system.range_geometry(source.clone(), (&*source).into(), &style, width, (0.0, 0.0));
        let runs = system.text_runs(&source, &style, width);
        for range in [0..5, 5..11, 2..13, 16..21, 2..source.len()] {
            let expected = referee(&runs, range.clone());
            let actual = geometry.rects(range.clone());
            assert!(agree(&expected, &actual), "{range:?}: {expected:?} != {actual:?}");
        }
        let requested = 2..13;
        let expected = referee(&runs, requested.clone());
        let mut broken = geometry.rects(requested);
        assert!(broken.len() >= 2, "the range crosses different visual runs");
        let right = broken.last().expect("last fragment").bounds.right();
        broken.truncate(1);
        if let Some(union) = broken.first_mut() {
            union.bounds.width = right - union.bounds.x;
        }
        assert!(!agree(&expected, &broken), "the referee accepted a union rectangle");
    }

    #[test]
    fn text_range_referee_rejects_an_unshifted_edit_and_an_old_wrap_width() {
        let mut system = TextSystem::new();
        let field = TextField::new("some long words ending in target");
        let original = field.text();
        let start = original.find("target").expect("target word");
        let end = start.saturating_add("target".len());
        let old_range = TextRange::at(field.revision(), start..end);
        field.edit.update(|edit| {
            edit.place(0, false);
            edit.insert("extra ");
        });
        let source: Arc<str> = field.text().into();
        let mapped = field
            .map_range(old_range, Location::caller())
            .expect("edit before the range");
        let style = ResolvedText::root(crate::Color::BLACK);
        let narrow = Some(72.0);
        let old = system.range_geometry(source.clone(), (&*source).into(), &style, Some(400.0), (0.0, 0.0));
        let new = system.range_geometry(source.clone(), (&*source).into(), &style, narrow, (0.0, 0.0));
        let runs = system.text_runs(&source, &style, narrow);
        let expected = referee(&runs, mapped.start..mapped.end);
        assert!(!expected.is_empty());
        assert!(agree(&expected, &new.rects(mapped.start..mapped.end)));
        assert!(
            !agree(&expected, &new.rects(start..end)),
            "the referee accepted unshifted offsets"
        );
        assert!(
            !agree(&expected, &old.rects(mapped.start..mapped.end)),
            "the referee accepted geometry from before rewrap"
        );
    }

    #[test]
    fn text_range_geometry_snaps_to_graphemes_and_has_an_insertion_box() {
        let mut system = TextSystem::new();
        let source: Arc<str> = "ß 👩‍💻 ffi".into();
        let style = ResolvedText {
            case: crate::style::TextCase::Upper,
            ..ResolvedText::root(crate::Color::BLACK)
        };
        let geometry = system.range_geometry(source.clone(), (&*source).into(), &style, None, (0.0, 0.0));
        assert_eq!(geometry.rects(0..1), geometry.rects(0..2));
        assert_eq!(geometry.rects(6..9), geometry.rects(3..14));
        let insertion = geometry.rects(2..2);
        assert_eq!(insertion.len(), 1);
        assert_eq!(insertion.first().map(|r| r.bounds.width), Some(1.0));
        let prepend = "\u{600}a";
        let checkpoints = GraphemeCheckpoints::new(prepend);
        assert_eq!(checkpoints.snap(prepend, 2, false), 0);
        assert_eq!(checkpoints.snap(prepend, 2, true), prepend.len());
    }

    #[test]
    fn text_range_truncation_matches_selection_for_a_ligature() {
        let mut system = TextSystem::new();
        let source: Arc<str> = "fi and more words than fit".into();
        let plain = ResolvedText {
            nowrap: true,
            family: crate::style::FontFamily::new(&[], crate::style::GenericFamily::Serif),
            ..ResolvedText::root(crate::Color::BLACK)
        };
        let width = Some(system.measure("fi and…", &plain, None).0 + 1.0);
        let style = ResolvedText {
            truncate: true,
            ..plain
        };
        let geometry = system.range_geometry(source.clone(), (&*source).into(), &style, width, (0.0, 0.0));
        let first = geometry.rects(0..1);
        let second = geometry.rects(1..2);
        assert_eq!(first.len(), 1);
        assert_eq!(second.len(), 1);
        for (from, to, rect) in [(0, 1, &first[0]), (1, 2, &second[0])] {
            let native = system.selection(&*source, &style, width, from, to);
            assert_eq!(native.len(), 1);
            assert!((native[0].x - rect.bounds.x).abs() <= 1.0);
            assert!((native[0].right() - rect.bounds.right()).abs() <= 1.0);
        }
        assert!(geometry.rects(18..source.len()).is_empty());
    }
}
