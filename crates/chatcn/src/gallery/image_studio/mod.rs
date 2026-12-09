//! Image Studio gallery pages.

use super::Page;
use crate::image_studio::{MaskSource, StudioRaster};

/// Background remover.
pub mod background_remover;
/// Camera angle gizmo.
pub mod camera_angle_gizmo;
/// Character sheet.
pub mod character_sheet;
/// Click segment.
pub mod click_segment;
/// Collection board.
pub mod collection_board;
/// Describe image.
pub mod describe_image;
/// Image export dialog.
pub mod image_export_dialog;
/// Layer stack.
pub mod layer_stack;
/// Mask overlay.
pub mod mask_overlay;
/// Node canvas.
pub mod node_canvas;
/// Node card set.
pub mod node_card_set;
/// Outpaint canvas.
pub mod outpaint_canvas;
/// Palette extract.
pub mod palette_extract;
/// Preference pair.
pub mod preference_pair;
/// Prompt history.
pub mod prompt_history;
/// Realtime canvas.
pub mod realtime_canvas;
/// Relight sphere.
pub mod relight_sphere;
/// Remix lineage.
pub mod remix_lineage;
/// Sketch pad.
pub mod sketch_pad;

mod b38_samples;
/// Text in image edit.
pub mod text_in_image_edit;
/// Generation feed.
pub mod generation_feed;
/// Generation lightbox.
pub mod generation_lightbox;
/// Variation actions.
pub mod variation_actions;
/// Quad grid select.
pub mod quad_grid_select;
/// Edit history strip.
pub mod edit_history_strip;
/// Upscale compare.
pub mod upscale_compare;
/// Inpaint brush.
pub mod inpaint_brush;
/// Imagine bar.
pub mod imagine_bar;
/// Prompt builder.
pub mod prompt_builder;
/// Image model picker.
pub mod image_model_picker;
/// Resolution picker.
pub mod resolution_picker;
/// Batch stepper.
pub mod batch_stepper;
/// Reference tray.
pub mod reference_tray;
/// Moodboard.
pub mod moodboard;
/// Generation metadata.
pub mod generation_metadata;
/// Moderation blur gate.
pub mod moderation_blur_gate;
/// Provenance badge.
pub mod provenance_badge;

/// Image studio gallery entries (B37, then B38).
pub const PAGES: &[Page] = &[
    Page::new("palette-extract", palette_extract::render, palette_extract::script),
    Page::new("character-sheet", character_sheet::render, character_sheet::script),
    Page::new("layer-stack", layer_stack::render, layer_stack::script),
    Page::new("remix-lineage", remix_lineage::render, remix_lineage::script),
    Page::new("describe-image", describe_image::render, describe_image::script),
    Page::new("preference-pair", preference_pair::render, preference_pair::script),
    Page::new("collection-board", collection_board::render, collection_board::script),
    Page::new("prompt-history", prompt_history::render, prompt_history::script),
    Page::new("node-canvas", node_canvas::render, node_canvas::script),
    Page::new("node-card-set", node_card_set::render, node_card_set::script),
    Page::new(
        "image-export-dialog",
        image_export_dialog::render,
        image_export_dialog::script,
    ),
    Page::new("mask-overlay", mask_overlay::render, mask_overlay::script),
    Page::new("click-segment", click_segment::render, click_segment::script),
    Page::new(
        "background-remover",
        background_remover::render,
        background_remover::script,
    ),
    Page::new("outpaint-canvas", outpaint_canvas::render, outpaint_canvas::script),
    Page::new("relight-sphere", relight_sphere::render, relight_sphere::script),
    Page::new(
        "camera-angle-gizmo",
        camera_angle_gizmo::render,
        camera_angle_gizmo::script,
    ),
    Page::new("sketch-pad", sketch_pad::render, sketch_pad::script),
    Page::new("realtime-canvas", realtime_canvas::render, realtime_canvas::script),
    Page::new("text-in-image-edit", text_in_image_edit::render, text_in_image_edit::script),
    Page::new("generation-feed", generation_feed::render, generation_feed::script),
    Page::new("generation-lightbox", generation_lightbox::render, generation_lightbox::script),
    Page::new("variation-actions", variation_actions::render, variation_actions::script),
    Page::new("quad-grid-select", quad_grid_select::render, quad_grid_select::script),
    Page::new("edit-history-strip", edit_history_strip::render, edit_history_strip::script),
    Page::new("upscale-compare", upscale_compare::render, upscale_compare::script),
    Page::new("inpaint-brush", inpaint_brush::render, inpaint_brush::script),
    Page::new("imagine-bar", imagine_bar::render, imagine_bar::script),
    Page::new("prompt-builder", prompt_builder::render, prompt_builder::script),
    Page::new("image-model-picker", image_model_picker::render, image_model_picker::script),
    Page::new("resolution-picker", resolution_picker::render, resolution_picker::script),
    Page::new("batch-stepper", batch_stepper::render, batch_stepper::script),
    Page::new("reference-tray", reference_tray::render, reference_tray::script),
    Page::new("moodboard", moodboard::render, moodboard::script),
    Page::new("generation-metadata", generation_metadata::render, generation_metadata::script),
    Page::new("moderation-blur-gate", moderation_blur_gate::render, moderation_blur_gate::script),
    Page::new("provenance-badge", provenance_badge::render, provenance_badge::script),
];

fn sample() -> Option<StudioRaster> {
    let rgba: Vec<_> = (0..48_u8)
        .flat_map(|y| {
            (0..64_u8).flat_map(move |x| {
                if y < 22 {
                    [88_u8.saturating_add(x), 150_u8.saturating_add(y), 187, 255]
                } else if x.abs_diff(31) < y.saturating_sub(6) {
                    [183, 88_u8.saturating_add(y), 72, 255]
                } else {
                    [133, 104, 146, 255]
                }
            })
        })
        .collect();
    StudioRaster::new(64, 48, rgba)
}

fn mask() -> Option<MaskSource> {
    MaskSource::new(
        64,
        48,
        (0..48_u8)
            .flat_map(|y| {
                (0..64_u8).map(move |x| {
                    if y >= 22 && x.abs_diff(31) < y.saturating_sub(6) {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect::<Vec<_>>(),
    )
}
