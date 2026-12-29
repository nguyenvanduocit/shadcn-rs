//! The data chunk kind a canvas draws its small objects by (ADR-0017's
//! level of detail): under [`super::LOD_BOX`] pixels an object is a box of
//! its colour, and a run of such boxes is one instanced draw in the
//! canvas' place in the order, under its clip, rather than one path each.

use crate::chunk::{
    Bind, BindKind, BufferId, ChunkCompute, ChunkDraw, ChunkKind, ChunkUpload, ComputeId, DataOp, DrawId, FrameInfo,
    PipelineBuilder, Target, Words,
};
use crate::color::Color;

/// Floats a box: x, y, width, height (device pixels from the item's
/// bounds), and its colour (sRGB, straight alpha).
pub(crate) const BOX: usize = 8;

/// The params of `count` boxes.
pub(crate) fn words(count: u32) -> Words {
    let mut w = [0; 64];
    if let Some(c) = w.first_mut() {
        *c = count;
    }
    w
}

/// Box `rect` (device pixels from the item's bounds) of `color`, into `out`.
pub(crate) fn push(out: &mut Vec<f32>, rect: [f32; 4], color: Color) {
    out.extend(rect);
    out.extend(color.to_rgba());
}

pub(crate) struct Boxes {
    draw: DrawId,
    cull: Option<ComputeId>,
}

#[derive(Default)]
pub(crate) struct BoxState {
    params: Option<BufferId>,
    boxes: Option<BufferId>,
    count: u32,
    visible: Option<BufferId>,
    args: Option<BufferId>,
    groups: u32,
}

impl ChunkKind for Boxes {
    type Params = Words;
    type State = BoxState;

    fn pipelines(ctx: &mut PipelineBuilder<'_>) -> Self {
        Self {
            cull: ctx.indirect_first_instance().then(|| {
                ctx.compute(
                    "gui canvas ordered cull",
                    include_str!("boxes_cull.wgsl"),
                    "cull",
                    &[
                        BindKind::Uniform,
                        BindKind::Storage,
                        BindKind::StorageWrite,
                        BindKind::StorageWrite,
                    ],
                )
            }),
            draw: ctx.draw(
                "gui canvas boxes",
                include_str!("boxes.wgsl"),
                "vs_box",
                "fs_box",
                &[BindKind::Uniform, BindKind::Storage],
                Target::Main,
            ),
        }
    }

    fn update(&self, ctx: &mut ChunkUpload<'_>, state: &mut BoxState, params: &Words, _: &[DataOp]) {
        state.count = 0;
        state.groups = 0;
        let data = ctx.bytes(0).map(<[u8]>::to_vec).unwrap_or_default();
        let &[count, opaque, ..] = params;
        if count == 0 || u64::from(count).saturating_mul(32) != u64::try_from(data.len()).unwrap_or(0) {
            return;
        }
        let Some(b) = ctx.buffer(&mut state.params, 16) else {
            return;
        };
        let frame = ctx.frame();
        let [_, _, width, height] = frame.bounds;
        let words = [count, opaque, width.to_bits(), height.to_bits()];
        ctx.write(b, 0, bytemuck::cast_slice(&words));
        let len = u64::try_from(data.len()).unwrap_or(0).max(32);
        if let Some(b) = ctx.buffer(&mut state.boxes, len) {
            ctx.write(b, 0, &data);
            state.count = count;
            let groups = count.div_ceil(256);
            if self.cull.is_some()
                && count >= 256
                && ctx.buffer(&mut state.visible, len).is_some()
                && ctx
                    .buffer(&mut state.args, u64::from(groups).saturating_mul(16))
                    .is_some()
            {
                state.groups = groups;
            }
        }
    }

    fn compute(&self, pass: &mut ChunkCompute<'_>, state: &BoxState, _: &Words, _: &FrameInfo) {
        if state.groups > 0
            && let (Some(pipe), Some(p), Some(b), Some(v), Some(a)) =
                (self.cull, state.params, state.boxes, state.visible, state.args)
        {
            pass.dispatch(
                pipe,
                &[Bind::Buffer(p), Bind::Buffer(b), Bind::Buffer(v), Bind::Buffer(a)],
                [state.groups, 1, 1],
            );
        }
    }

    fn draw(&self, pass: &mut ChunkDraw<'_>, state: &BoxState, _: &Words, _: &FrameInfo) {
        if let (Some(p), Some(b)) = (state.params, state.boxes)
            && state.count > 0
        {
            if state.groups > 0
                && let (Some(v), Some(args)) = (state.visible, state.args)
            {
                pass.multi_draw_indirect(self.draw, &[Bind::Buffer(p), Bind::Buffer(v)], args, 0, state.groups);
            } else {
                pass.draw(self.draw, &[Bind::Buffer(p), Bind::Buffer(b)], 0..4, 0..state.count);
            }
        }
    }
}
