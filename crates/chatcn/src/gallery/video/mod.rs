//! Gallery entries for the Video category.
use super::Page;
/// Gallery example for asset viewer 3d.
pub mod asset_viewer_3d;
/// Gallery example for audio lanes.
pub mod audio_lanes;
/// Gallery example for camera motion picker.
pub mod camera_motion_picker;
/// Gallery example for caption editor.
pub mod caption_editor;
/// Gallery example for clip timeline.
pub mod clip_timeline;
/// Gallery example for duration picker.
pub mod duration_picker;
/// Gallery example for extend clip.
pub mod extend_clip;
/// Gallery example for frame scrubber.
pub mod frame_scrubber;
/// Gallery example for generation queue.
pub mod generation_queue;
/// Gallery example for keyframe strip.
pub mod keyframe_strip;
/// Gallery example for lipsync panel.
pub mod lipsync_panel;
/// Gallery example for loop card.
pub mod loop_card;
/// Gallery example for motion brush.
pub mod motion_brush;
/// Gallery example for motion path.
pub mod motion_path;
/// Gallery example for reference elements.
pub mod reference_elements;
/// Gallery example for render filmstrip.
pub mod render_filmstrip;
/// Gallery example for shot sequencer.
pub mod shot_sequencer;
/// Gallery example for shot storyboard.
pub mod shot_storyboard;
/// Gallery example for timecode.
pub mod timecode;
/// Gallery example for video compare.
pub mod video_compare;
/// Gallery example for video player pro.
pub mod video_player_pro;
/// Gallery example for video prompt bar.
pub mod video_prompt_bar;

/// Video gallery pages in batch order.
pub const PAGES: &[Page] = &[
    Page::new("timecode", timecode::render, timecode::script),
    Page::new("loop-card", loop_card::render, loop_card::script),
    Page::new("audio-lanes", audio_lanes::render, audio_lanes::script),
    Page::new("caption-editor", caption_editor::render, caption_editor::script),
    Page::new(
        "reference-elements",
        reference_elements::render,
        reference_elements::script,
    ),
    Page::new("lipsync-panel", lipsync_panel::render, lipsync_panel::script),
    Page::new("video-player-pro", video_player_pro::render, video_player_pro::script),
    Page::new("frame-scrubber", frame_scrubber::render, frame_scrubber::script),
    Page::new("clip-timeline", clip_timeline::render, clip_timeline::script),
    Page::new("render-filmstrip", render_filmstrip::render, render_filmstrip::script),
    Page::new("video-compare", video_compare::render, video_compare::script),
    Page::new("shot-storyboard", shot_storyboard::render, shot_storyboard::script),
    Page::new("shot-sequencer", shot_sequencer::render, shot_sequencer::script),
    Page::new("3d-asset-viewer", asset_viewer_3d::render, asset_viewer_3d::script),
    Page::new("video-prompt-bar", video_prompt_bar::render, video_prompt_bar::script),
    Page::new("keyframe-strip", keyframe_strip::render, keyframe_strip::script),
    Page::new(
        "camera-motion-picker",
        camera_motion_picker::render,
        camera_motion_picker::script,
    ),
    Page::new("motion-brush", motion_brush::render, motion_brush::script),
    Page::new("motion-path", motion_path::render, motion_path::script),
    Page::new("duration-picker", duration_picker::render, duration_picker::script),
    Page::new("extend-clip", extend_clip::render, extend_clip::script),
    Page::new("generation-queue", generation_queue::render, generation_queue::script),
];

// The demo shows decoded frames with a moving square. The media surfaces remain usable
// without I/O, additional assets or native decoder state in a cold rebuild.
fn demo_frames() -> Vec<crate::video::VideoFrame> {
    (0_u32..8)
        .filter_map(|i| {
            let side = 12_u32;
            let pixel = (0..side)
                .flat_map(|y| {
                    (0..side).flat_map(move |x| {
                        let moving = x.abs_diff(i.saturating_add(1)) <= 1 && (4..=7).contains(&y);
                        if moving {
                            [240, 188, 100, 255]
                        } else if y > 6 {
                            [37, 72, 99, 255]
                        } else {
                            [29, 39, 55, 255]
                        }
                    })
                })
                .collect::<Vec<u8>>();
            gui::ImageSource::from_rgba(side, side, &pixel).map(|image| crate::video::VideoFrame {
                at: f64::from(i),
                image,
            })
        })
        .collect()
}
fn demo_clip() -> Option<crate::video::ClipSource> {
    Some(crate::video::ClipSource::new(
        8.0,
        crate::video::FrameRate::F24,
        demo_frames(),
    ))
}
