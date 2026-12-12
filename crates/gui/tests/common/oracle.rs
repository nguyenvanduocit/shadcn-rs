//! Taffy's algorithms as the seeded layout tests' oracle, on a tree of
//! their own, with the places where Chrome lays out otherwise put
//! right where a node is dispatched (ADR-0027, "Bugs L2 fixes"; the
//! fixtures `chrome_one_pass/fill_in_hug_row` and `percent_indefinite`).
//! gui's engine fixes them inside its algorithms (`engine/row.rs`,
//! `engine/flex.rs`); this works them out from Taffy's own answers alone:
//!
//! - A single-line row whose width is not known is as wide as it fits
//!   (CSS Sizing 3 §5.1, fit-content): when the width Taffy gives it is wider
//!   than a definite space, the space, but not less than its min-content.
//! - Such a row is then laid out at that width as a known one, as it is
//!   when one of its items reads its width (a percentage): the item's
//!   height is measured at the width it gets.
//!
//! - Overflowing stretched wrap-reverse lines go to flex-start. The four Chrome
//!   row/column and LTR/RTL cases are in `chrome_layout/engine/scroll_inflow`.
//!
//! Everything else is `TaffyTree` as it is: a flex node outside those
//! cases is `compute_flexbox_layout` with its own input, and every other
//! node is dispatched as `TaffyTree` dispatches it. ADR-0027:472-474 keeps
//! the seeded tests bit-identical to Taffy "except where a listed Chrome
//! fixture says otherwise (the two bugs below are the first)", and
//! ADR-0027:534 makes each fix "a listed exception to bit-identical to
//! Taffy". [`Oracle::overrides`] counts the nodes where an exception applied, so a
//! test can check that a tree with none lays out as `TaffyTree` bit for bit
//! (`flex_rows.rs`, `the_oracle_is_taffy_where_no_exception_applies`).

#![allow(dead_code, reason = "each test uses what it needs")]

use taffy::prelude::*;
use taffy::{
    BlockContext, Cache, CacheTree, CompactLength, DetailedGridInfo, DetailedLayoutInfo, FlexWrap, Layout,
    LayoutBlockContainer, LayoutContainingBlock, LayoutFlexboxContainer, LayoutGridContainer, LayoutInput,
    LayoutOutput, LayoutPartialTree, MaybeResolve, RequestedAxis, RunMode, SizingMode, TraversePartialTree,
    TraverseTree, compute_block_layout, compute_cached_layout, compute_flexbox_layout, compute_grid_layout,
    compute_hidden_layout, compute_oof_layout, compute_root_layout,
};

type Style = taffy::Style<String>;

#[path = "scrollable_overflow.rs"]
pub mod scrollable_overflow;

/// Whether a style reads its parent's width: a percentage in its width,
/// minimum or maximum width, horizontal insets, margins, padding, borders
/// or flex basis.
fn reads_width(s: &Style) -> bool {
    let reads = |c: CompactLength| c.uses_percentage();
    reads(s.size.width.into_raw())
        || reads(s.min_size.width.into_raw())
        || reads(s.max_size.width.into_raw())
        || reads(s.inset.left.into_raw())
        || reads(s.inset.right.into_raw())
        || reads(s.flex_basis.into_raw())
        || [s.margin.left, s.margin.right, s.margin.top, s.margin.bottom]
            .iter()
            .any(|m| reads(m.into_raw()))
        || [s.padding.left, s.padding.right, s.padding.top, s.padding.bottom]
            .iter()
            .chain([s.border.left, s.border.right, s.border.top, s.border.bottom].iter())
            .any(|p| reads(p.into_raw()))
}

/// Lay flex node `id` out as Taffy does, with a single-line row whose width
/// is not known sized and laid out as Chrome does (the module's comment).
pub fn flexbox<T: LayoutFlexboxContainer>(
    tree: &mut T,
    id: NodeId,
    inputs: LayoutInput,
    style: fn(&T, NodeId) -> &Style,
    style_mut: fn(&mut T, NodeId) -> &mut Style,
    layout: fn(&T, NodeId) -> &Layout,
) -> LayoutOutput {
    flexbox_counted(tree, id, inputs, style, style_mut, layout).0
}

/// [`flexbox`], and whether one of the two exceptions applied.
fn flexbox_counted<T: LayoutFlexboxContainer>(
    tree: &mut T,
    id: NodeId,
    inputs: LayoutInput,
    style: fn(&T, NodeId) -> &Style,
    style_mut: fn(&mut T, NodeId) -> &mut Style,
    layout: fn(&T, NodeId) -> &Layout,
) -> (LayoutOutput, bool) {
    let s = style(tree, id);
    // Chrome's wrap-reverse goldens: overflowing stretch aligns to flex-start.
    // Taffy 0.15.1 makes stretch implicitly safe. Compare the same line's
    // two possible alignments to measure the actual signed free space.
    if inputs.run_mode == RunMode::PerformLayout
        && matches!(s.flex_wrap, FlexWrap::WrapReverse | FlexWrap::BalanceReverse)
        && (s.overflow.x.is_scroll_container() || s.overflow.y.is_scroll_container())
        && matches!(s.align_content, AlignContent::NORMAL | AlignContent::STRETCH)
    {
        let first = tree.child_ids(id).find(|&n| {
            let c = style(tree, n);
            c.display != Display::None && !c.position.is_out_of_flow()
        });
        if let Some(first) = first {
            let align = s.align_content;
            let row = matches!(s.flex_direction, FlexDirection::Row | FlexDirection::RowReverse);
            let rtl = s.direction.is_rtl();
            let cross = |tree: &T| {
                let p = layout(tree, first).location;
                if row {
                    p.y
                } else if rtl {
                    -p.x
                } else {
                    p.x
                }
            };
            style_mut(tree, id).align_content = AlignContent::FLEX_END;
            compute_flexbox_layout(tree, id, inputs);
            let end = cross(tree);
            style_mut(tree, id).align_content = AlignContent::FLEX_START;
            let start = compute_flexbox_layout(tree, id, inputs);
            style_mut(tree, id).align_content = align;
            if cross(tree) < end {
                return (start, true);
            }
        }
    }
    let s = style(tree, id);
    let row =
        matches!(s.flex_direction, FlexDirection::Row | FlexDirection::RowReverse) && s.flex_wrap == FlexWrap::NoWrap;
    let parent = inputs.parent_size.width;
    let min = s.min_size.width.maybe_resolve(parent, |_, _| 0.0);
    let max = s.max_size.width.maybe_resolve(parent, |_, _| 0.0);
    let min_is_max = matches!((min, max), (Some(min), Some(max)) if max <= min);
    let resolve = |d: Dimension| d.maybe_resolve(parent, |_, _| 0.0);
    let styled = s.aspect_ratio.is_some()
        || min_is_max
        || (inputs.sizing_mode == SizingMode::InherentSize && resolve(s.size.width).is_some());
    if !row || styled || inputs.known_dimensions.width.is_some() {
        return (compute_flexbox_layout(tree, id, inputs), false);
    }
    if tree.child_count(id) == 0 {
        return (compute_flexbox_layout(tree, id, inputs), false);
    }
    let reads = tree.child_ids(id).any(|c| {
        let child = style(tree, c);
        child.display != Display::None && !child.position.is_out_of_flow() && reads_width(child)
    });
    let width_in = |tree: &mut T, width: AvailableSpace| {
        let probe = LayoutInput {
            run_mode: RunMode::ComputeSize,
            axis: RequestedAxis::Horizontal,
            available_space: Size {
                width,
                height: inputs.available_space.height,
            },
            ..inputs
        };
        compute_flexbox_layout(tree, id, probe).size.width
    };
    let mut width = width_in(tree, inputs.available_space.width);
    let mut settled = reads;
    if let AvailableSpace::Definite(space) = inputs.available_space.width
        && width > space
    {
        width = space.max(width_in(tree, AvailableSpace::MinContent));
        settled = true;
    }
    if !settled {
        return (compute_flexbox_layout(tree, id, inputs), false);
    }
    if inputs.run_mode == RunMode::ComputeSize && inputs.axis == RequestedAxis::Horizontal {
        return (LayoutOutput::from_outer_size(Size { width, height: 0.0 }), true);
    }
    let at_width = LayoutInput {
        known_dimensions: Size {
            width: Some(width),
            height: inputs.known_dimensions.height,
        },
        known_dimensions_are_definite: Size {
            width: true,
            height: inputs.known_dimensions_are_definite.height,
        },
        ..inputs
    };
    (compute_flexbox_layout(tree, id, at_width), true)
}

/// How a leaf is measured, as `TaffyTree::compute_layout_with_measure` takes it.
pub type MeasureFn<C> = fn(LayoutInput, NodeId, Option<&mut C>, &Style) -> LayoutOutput;

/// `TaffyTree`'s API as the tests use it, over the oracle.
#[derive(Clone)]
pub struct Oracle<C> {
    nodes: Vec<OracleNode<C>>,
    /// Flex nodes laid out under one of the two exceptions since the last
    /// [`Oracle::overrides`].
    overrides: usize,
    /// Until a layout gives one, a leaf measures nothing.
    measure: MeasureFn<C>,
}

#[derive(Clone)]
struct OracleNode<C> {
    style: Style,
    context: Option<C>,
    children: Vec<NodeId>,
    cache: Cache,
    layout: Layout,
    flow: taffy::Point<f32>,
    hoisted: Vec<NodeId>,
    info: DetailedLayoutInfo<String>,
}

impl<C> Oracle<C> {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            overrides: 0,
            measure: |_, _, _, _| LayoutOutput::HIDDEN,
        }
    }

    /// How many flex nodes were laid out at a width other than the one
    /// Taffy's input gave (one of the two exceptions), since the last call.
    pub fn overrides(&mut self) -> usize {
        std::mem::take(&mut self.overrides)
    }

    /// The oracle never rounds (as `TaffyTree::disable_rounding`).
    pub fn disable_rounding(&mut self) {}

    fn push(&mut self, style: Style, children: Vec<NodeId>) -> NodeId {
        self.nodes.push(OracleNode {
            style,
            context: None,
            children,
            cache: Cache::new(),
            layout: Layout::new(),
            flow: taffy::Point::ZERO,
            hoisted: Vec::new(),
            info: DetailedLayoutInfo::None,
        });
        NodeId::from(self.nodes.len() - 1)
    }

    pub fn new_leaf(&mut self, style: Style) -> Result<NodeId, ()> {
        Ok(self.push(style, Vec::new()))
    }

    pub fn new_with_children(&mut self, style: Style, children: &[NodeId]) -> Result<NodeId, ()> {
        Ok(self.push(style, children.to_vec()))
    }

    pub fn set_node_context(&mut self, id: NodeId, context: Option<C>) -> Result<(), ()> {
        self.node_mut(id).context = context;
        Ok(())
    }

    pub fn compute_layout_with_measure(
        &mut self,
        id: NodeId,
        space: Size<AvailableSpace>,
        measure: MeasureFn<C>,
    ) -> Result<(), ()>
    where
        C: Clone,
    {
        self.measure = measure;
        let mut normal = self.clone();
        for n in &mut normal.nodes {
            n.cache.clear();
            if n.style.position == Position::Relative {
                n.style.inset = Rect::auto();
            }
        }
        compute_root_layout(&mut normal, id, space);
        for (node, laid) in self.nodes.iter_mut().zip(normal.nodes) {
            node.flow = laid.layout.location;
        }
        compute_root_layout(self, id, space);
        Ok(())
    }

    pub fn layout(&self, id: NodeId) -> Result<&Layout, ()> {
        Ok(&self.node(id).layout)
    }

    pub fn expected_layout(&self, id: NodeId, hidden: bool, content: fn(&C, Size<f32>) -> Size<f32>) -> Layout {
        let rect = if hidden {
            Rect::ZERO
        } else {
            scrollable_overflow::model(
                self,
                id,
                |t, n| (&t.node(n).style, &t.node(n).layout, &t.node(n).info),
                |n| self.node(n).flow,
                |n, space| self.node(n).context.as_ref().map_or(Size::ZERO, |c| content(c, space)),
            )
        };
        Layout {
            scrollable_overflow_rect: rect,
            ..self.node(id).layout
        }
    }

    pub fn children(&self, id: NodeId) -> Result<Vec<NodeId>, ()> {
        Ok(self.node(id).children.clone())
    }

    fn node(&self, id: NodeId) -> &OracleNode<C> {
        &self.nodes[usize::from(id)]
    }

    fn node_mut(&mut self, id: NodeId) -> &mut OracleNode<C> {
        &mut self.nodes[usize::from(id)]
    }

    pub fn style_of(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }

    fn layout_child(&mut self, id: NodeId, inputs: LayoutInput, block: Option<&mut BlockContext<'_>>) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            self.node_mut(id).layout = Layout::with_order(0);
            return compute_hidden_layout(self, id);
        }
        compute_cached_layout(self, id, inputs, |tree, id, inputs| {
            let node = tree.node(id);
            let mut output = match (node.style.display, node.children.is_empty()) {
                (Display::None, _) => compute_hidden_layout(tree, id),
                (Display::Block, false) => compute_block_layout(tree, id, inputs, block),
                (Display::FlowRoot, false) => compute_block_layout(tree, id, inputs, None),
                (Display::Flex, false) => {
                    let (output, excepted) = flexbox_counted(
                        tree,
                        id,
                        inputs,
                        Self::style_of,
                        |t, n| &mut t.node_mut(n).style,
                        |t, n| &t.node(n).layout,
                    );
                    tree.overrides += usize::from(excepted);
                    output
                }
                (Display::Grid, false) => compute_grid_layout(tree, id, inputs),
                (_, true) => {
                    let measure = tree.measure;
                    let node = tree.node_mut(id);
                    measure(inputs, id, node.context.as_mut(), &node.style)
                }
            };
            if inputs.run_mode == RunMode::PerformLayout {
                compute_oof_layout(tree, id, &mut output);
            }
            output
        })
    }
}

impl<C> TraversePartialTree for Oracle<C> {
    type ChildIter<'a>
        = std::iter::Copied<std::slice::Iter<'a, NodeId>>
    where
        C: 'a;
    fn child_ids(&self, id: NodeId) -> Self::ChildIter<'_> {
        self.node(id).children.iter().copied()
    }
    fn child_count(&self, id: NodeId) -> usize {
        self.node(id).children.len()
    }
    fn get_child_id(&self, id: NodeId, index: usize) -> NodeId {
        self.node(id).children[index]
    }
}

impl<C> TraverseTree for Oracle<C> {}

impl<C> LayoutPartialTree for Oracle<C> {
    type CoreContainerStyle<'a>
        = &'a Style
    where
        C: 'a;
    type CustomIdent = String;
    fn get_core_container_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        self.node_mut(id).layout = *layout;
    }
    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.layout_child(id, inputs, None)
    }
}

impl<C> LayoutContainingBlock for Oracle<C> {
    type OofItemStyle<'a>
        = &'a Style
    where
        C: 'a;
    fn get_oof_item_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn clear_hoisted_children(&mut self, id: NodeId) {
        self.node_mut(id).hoisted.clear();
    }
    fn add_hoisted_children(&mut self, id: NodeId, hoisted: &[NodeId]) {
        self.node_mut(id).hoisted.extend_from_slice(hoisted);
    }
    fn get_detailed_layout_info(&self, id: NodeId) -> &DetailedLayoutInfo<String> {
        &self.node(id).info
    }
}

impl<C> CacheTree for Oracle<C> {
    fn cache_get(&mut self, id: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        self.node_mut(id).cache.get(input)
    }
    fn cache_store(&mut self, id: NodeId, input: &LayoutInput, output: LayoutOutput) {
        self.node_mut(id).cache.store(input, output);
    }
    fn cache_clear(&mut self, id: NodeId) {
        self.node_mut(id).cache.clear();
    }
}

impl<C> LayoutBlockContainer for Oracle<C> {
    type BlockContainerStyle<'a>
        = &'a Style
    where
        C: 'a;
    type BlockItemStyle<'a>
        = &'a Style
    where
        C: 'a;
    fn get_block_container_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn get_block_child_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn compute_block_child_layout(
        &mut self,
        id: NodeId,
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        self.layout_child(id, inputs, block)
    }
}

impl<C> LayoutFlexboxContainer for Oracle<C> {
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        C: 'a;
    type FlexboxItemStyle<'a>
        = &'a Style
    where
        C: 'a;
    fn get_flexbox_container_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn get_flexbox_child_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
}

impl<C> LayoutGridContainer for Oracle<C> {
    type GridContainerStyle<'a>
        = &'a Style
    where
        C: 'a;
    type GridItemStyle<'a>
        = &'a Style
    where
        C: 'a;
    fn get_grid_container_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn get_grid_child_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn set_detailed_grid_info(&mut self, id: NodeId, info: DetailedGridInfo<String>) {
        self.node_mut(id).info = DetailedLayoutInfo::Grid(Box::new(info));
    }
}
