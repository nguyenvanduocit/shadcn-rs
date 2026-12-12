use taffy::Overflow;
use taffy::prelude::*;

type Style = taffy::Style<String>;
type Geometry<T> = fn(&T, NodeId) -> (&Style, &taffy::Layout, &taffy::DetailedLayoutInfo<String>);

fn scrolls(s: &Style) -> bool {
    [s.overflow.x, s.overflow.y]
        .into_iter()
        .any(|v| matches!(v, Overflow::Hidden | Overflow::Scroll))
}

// CSS 2 §8.3.1: adjoining margins collapse to the largest positive plus
// the most negative. Follow the last in-flow blocks through adjoining
// bottom edges, including siblings connected by a zero-height block.
fn block_end<T: taffy::TraversePartialTree>(
    tree: &T,
    parent: NodeId,
    child: NodeId,
    get: Geometry<T>,
    omit: Omit,
) -> f32 {
    fn collect<T: taffy::TraversePartialTree>(tree: &T, id: NodeId, get: Geometry<T>, strut: &mut (f32, f32)) {
        let (s, b, _) = get(tree, id);
        strut.0 = strut.0.max(b.margin.bottom);
        strut.1 = strut.1.min(b.margin.bottom);
        if s.display != Display::Block
            || scrolls(s)
            || !s.size.height.is_auto()
            || b.padding.bottom + b.border.bottom > 0.
            || s.align_content.keyword != taffy::AlignContentKeyword::Normal
            || s.contain.establishes_independent_formatting_context()
            || s.float != taffy::Float::None
        {
            return;
        }
        let kids: Vec<_> = tree.child_ids(id).collect();
        for &n in kids.iter().rev() {
            let (cs, cb, _) = get(tree, n);
            if cs.display == Display::None || cs.position.is_out_of_flow() || cs.float != taffy::Float::None {
                continue;
            }
            collect(tree, n, get, strut);
            if cb.size.height > 0. || cs.display != Display::Block || scrolls(cs) {
                break;
            }
            strut.0 = strut.0.max(cb.margin.top);
            strut.1 = strut.1.min(cb.margin.top);
        }
    }
    let mut strut = (0., 0.);
    collect(tree, child, get, &mut strut);
    let (s, b, _) = get(tree, child);
    if omit != Omit::SelfCollapse
        && s.display == Display::Block
        && !scrolls(s)
        && b.size.height == 0.
        && s.float == taffy::Float::None
    {
        // Its normal-flow y already includes the adjoining start margins.
        let mut before = (b.margin.top.max(0.), b.margin.top.min(0.));
        let previous: Vec<_> = tree.child_ids(parent).take_while(|&n| n != child).collect();
        for n in previous.into_iter().rev() {
            let (cs, cb, _) = get(tree, n);
            if cs.display == Display::None || cs.position.is_out_of_flow() || cs.float != taffy::Float::None {
                continue;
            }
            collect(tree, n, get, &mut before);
            if cb.size.height != 0. || cs.display != Display::Block || scrolls(cs) {
                break;
            }
            before.0 = before.0.max(cb.margin.top);
            before.1 = before.1.min(cb.margin.top);
        }
        return (strut.0.max(before.0) + strut.1.min(before.1)) - (before.0 + before.1);
    }
    strut.0 + strut.1
}

/// Omit one term of the oracle for the Chrome mutation test.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Omit {
    Nothing,
    PreInset,
    EndStrut,
    Tracks,
    MainReverse,
    WrapReverse,
    InflowPadding,
    NegativeLimit,
    ScrollerCut,
    AxisClip,
    ContainingBlock,
    EmptyFragment,
    BorderTranslation,
    Reflection,
    Descendants,
    SelfCollapse,
}

pub fn reversed(style: &Style, omit: Omit) -> (bool, bool) {
    if style.display != Display::Flex {
        return (false, false);
    }
    let row = matches!(style.flex_direction, FlexDirection::Row | FlexDirection::RowReverse);
    let main = omit != Omit::MainReverse
        && matches!(
            style.flex_direction,
            FlexDirection::RowReverse | FlexDirection::ColumnReverse
        );
    let cross =
        omit != Omit::WrapReverse && matches!(style.flex_wrap, FlexWrap::WrapReverse | FlexWrap::BalanceReverse);
    if row { (main, cross) } else { (cross, main) }
}

/// Compute overflow from Taffy's placements and the fixture's content model. Absolute boxes belong to their
/// nearest positioned ancestor, even under static wrappers. Fixed boxes
/// are viewport-owned in these fixture styles.
pub fn model<T: taffy::TraversePartialTree>(
    tree: &T,
    id: NodeId,
    get: Geometry<T>,
    normal: impl Fn(NodeId) -> taffy::Point<f32> + Copy,
    content: impl Fn(NodeId, Size<f32>) -> Size<f32> + Copy,
) -> Rect<f32> {
    without(tree, id, get, normal, content, Omit::Nothing)
}

pub fn without<T: taffy::TraversePartialTree>(
    tree: &T,
    id: NodeId,
    get: Geometry<T>,
    normal: impl Fn(NodeId) -> taffy::Point<f32> + Copy,
    content: impl Fn(NodeId, Size<f32>) -> Size<f32> + Copy,
    omit: Omit,
) -> Rect<f32> {
    let (style, layout, info) = get(tree, id);
    if style.display == Display::None {
        return Rect::ZERO;
    }
    if tree.child_count(id) == 0 {
        let space = (layout.content_box_size() - layout.scrollbar_size).map(|v| v.max(0.));
        let measured = content(id, space);
        let p = layout.padding;
        let (start, end) = if style.direction.is_rtl() {
            (p.right, p.left)
        } else {
            (p.left, p.right)
        };
        let scroller = scrolls(style);
        let port = layout.size - layout.border.sum_axes() - layout.scrollbar_size;
        return Rect {
            left: 0.,
            top: 0.,
            right: port.width.max(start + measured.width + if scroller { end } else { 0. }),
            bottom: port
                .height
                .max(p.top + measured.height + if scroller { p.bottom } else { 0. }),
        };
    }
    let rtl = style.direction.is_rtl();
    let (reverse_x, reverse_y) = reversed(style, omit);
    let port_w = layout.size.width - layout.border.horizontal_axis_sum() - layout.scrollbar_size.width;
    let port_h = layout.size.height - layout.border.vertical_axis_sum() - layout.scrollbar_size.height;
    let mut result = Rect::ZERO;
    if scrolls(style)
        && omit != Omit::Tracks
        && let taffy::DetailedLayoutInfo::Grid(grid) = info
    {
        // CSS Grid §5.3: the grid bounds participate even when cells are empty.
        let extent = |tracks: &taffy::DetailedGridTracksInfo<String>| {
            let empty = tracks.empty_axis_line.unwrap_or_default();
            tracks
                .positions
                .iter()
                .map(|t| (t.start.min(t.end), t.start.max(t.end)))
                .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
                .unwrap_or((empty, empty))
        };
        let (a, b) = extent(&grid.columns);
        let (top, bottom) = extent(&grid.rows);
        let (left, right) = if rtl {
            (
                layout.size.width - b - layout.border.right,
                layout.size.width - a - layout.border.right,
            )
        } else {
            (a - layout.border.left, b - layout.border.left)
        };
        result = result.union(Rect {
            left,
            right: right + if rtl { layout.padding.left } else { layout.padding.right },
            top: top - layout.border.top,
            bottom: bottom - layout.border.top + layout.padding.bottom,
        });
    }
    let mut children = Vec::new();
    for child in tree.child_ids(id) {
        let (style, _, _) = get(tree, child);
        if !style.position.is_out_of_flow() {
            children.push(child);
        }
    }
    if style.position != Position::Static {
        let mut candidates: Vec<_> = tree.child_ids(id).collect();
        while let Some(child) = candidates.pop() {
            let (cs, _, _) = get(tree, child);
            if cs.display != Display::None {
                match cs.position {
                    Position::Absolute => children.push(child),
                    Position::Static if omit != Omit::ContainingBlock => candidates.extend(tree.child_ids(child)),
                    _ => {}
                }
            }
        }
    }
    for child in children {
        let (cs, c, _) = get(tree, child);
        if cs.display == Display::None {
            continue;
        }
        let w = c.size.width;
        let h = c.size.height;
        let x = if rtl && cs.position == Position::Absolute {
            // Absolute placement is relative to the containing block's
            // padding area. Map its local inset from that area's inline end.
            let start = layout.border.left + layout.scrollbar_size.width;
            let width = layout.size.width - (start + layout.border.right);
            width - (c.location.x - start) - w
        } else if rtl {
            layout.size.width - (c.location.x + w) - layout.border.right
        } else {
            c.location.x - layout.border.left
        };
        let y = c.location.y - layout.border.top;
        let mut content = without(tree, child, get, normal, content, omit);
        let start = if cs.direction.is_rtl() {
            c.border.right
        } else {
            c.border.left
        };
        if omit == Omit::Descendants {
            content = Rect::ZERO;
        }
        if omit != Omit::BorderTranslation {
            content.left += start;
            content.right += start;
            content.top += c.border.top;
            content.bottom += c.border.top;
        }
        if omit != Omit::Reflection && rtl != cs.direction.is_rtl() {
            (content.left, content.right) = (w - content.right, w - content.left);
        }
        let clips = |axis| {
            cs.contain.contains_scrollable_overflow()
                || if scrolls(cs) {
                    omit != Omit::ScrollerCut
                } else {
                    omit != Omit::AxisClip && axis != Overflow::Visible
                }
        };
        let clip_x = clips(cs.overflow.x);
        let clip_y = clips(cs.overflow.y);
        let right = if clip_x { w } else { w.max(content.right) };
        let bottom = if clip_y { h } else { h.max(content.bottom) };
        let left = x + if clip_x { 0. } else { content.left.min(0.) };
        let top = y + if clip_y { 0. } else { content.top.min(0.) };
        let reachable_x = if reverse_x { left < port_w } else { x + right > 0. };
        let reachable_y = if reverse_y { top < port_h } else { y + bottom > 0. };
        if right > 0. && bottom > 0. && (!scrolls(style) || (reachable_x && reachable_y)) {
            result = result.union(Rect {
                left,
                right: x + right,
                top,
                bottom: y + bottom,
            });
        }
        if scrolls(style)
            && style.display != Display::Grid
            && cs.position != Position::Absolute
            && (omit != Omit::EmptyFragment || w != 0. || h != 0.)
        {
            // CSS Position §3.3. The second layout has zero relative insets.
            let flow = if omit == Omit::PreInset {
                c.location
            } else {
                normal(child)
            };
            let x = if rtl {
                layout.size.width - (flow.x + w) - layout.border.right
            } else {
                flow.x - layout.border.left
            };
            let y = flow.y - layout.border.top;
            let (m0, m1, p0, p1) = if rtl {
                (c.margin.right, c.margin.left, layout.padding.right, layout.padding.left)
            } else {
                (c.margin.left, c.margin.right, layout.padding.left, layout.padding.right)
            };
            let mb = if style.display == Display::Block && omit != Omit::EndStrut {
                block_end(tree, id, child, get, omit)
            } else {
                c.margin.bottom
            };
            let limit = |margin: f32, size: f32| {
                if omit == Omit::NegativeLimit {
                    margin
                } else {
                    margin.max(-size)
                }
            };
            let mut r = Rect {
                left: x - m0.max(0.),
                right: x + w + m1.max(0.),
                top: y - c.margin.top.max(0.),
                bottom: y + h + mb.max(0.),
            };
            if reverse_x {
                r.left = x - limit(m0, w) - p0;
            } else {
                r.right = x + (w + limit(m1, w)) + p1;
            }
            if reverse_y {
                r.top = y - limit(c.margin.top, h) - layout.padding.top;
            } else {
                r.bottom = y + (h + limit(mb, h)) + layout.padding.bottom;
            }
            if omit == Omit::InflowPadding {
                if reverse_x {
                    r.left += p0;
                } else {
                    r.right -= p1;
                }
                if reverse_y {
                    r.top += layout.padding.top;
                } else {
                    r.bottom -= layout.padding.bottom;
                }
            }
            result = result.union(r);
        }
    }
    if omit == Omit::InflowPadding && scrolls(style) && style.display != Display::Grid {
        // Broken predecessor pads even the escaping descendant term.
        if reverse_x {
            result.left -= if rtl { layout.padding.right } else { layout.padding.left };
        } else {
            result.right += if rtl { layout.padding.left } else { layout.padding.right };
        }
        if reverse_y {
            result.top -= layout.padding.top;
        } else {
            result.bottom += layout.padding.bottom;
        }
    }
    result
}
