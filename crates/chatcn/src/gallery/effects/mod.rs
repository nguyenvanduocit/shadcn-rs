//! Gallery pages for Effects 1.

use super::Page;

/// Gallery example for ascii 3d.
pub mod ascii_3d;
/// Gallery example for ascii video.
pub mod ascii_video;
/// Gallery example for contour field.
pub mod contour_field;
/// Gallery example for dither video.
pub mod dither_video;
/// Gallery example for e ink panel.
pub mod e_ink_panel;
/// Gallery example for engrave image.
pub mod engrave_image;
/// Gallery example for flip dot display.
pub mod flip_dot_display;
/// Gallery example for glyph morph.
pub mod glyph_morph;
/// Gallery example for highlight sweep.
pub mod highlight_sweep;
/// Gallery example for line draw reveal.
pub mod line_draw_reveal;
/// Gallery example for oscilloscope.
pub mod oscilloscope;
/// Gallery example for particle image.
pub mod particle_image;
/// Gallery example for particle text.
pub mod particle_text;
/// Gallery example for pixel font.
pub mod pixel_font;
/// Gallery example for pixel image.
pub mod pixel_image;
/// Gallery example for text roll.
pub mod text_roll;
/// Gallery example for text scramble.
pub mod text_scramble;
/// Gallery example for wireframe globe.
pub mod wireframe_globe;
/// Gallery example for word sync captions.
pub mod word_sync_captions;

/// Effects 1 pages.
pub const PAGES: &[Page] = &[
    Page::new("line-draw-reveal", line_draw_reveal::render, line_draw_reveal::script),
    Page::new("highlight-sweep", highlight_sweep::render, highlight_sweep::script),
    Page::new("glyph-morph", glyph_morph::render, glyph_morph::script),
    Page::new("engrave-image", engrave_image::render, engrave_image::script),
    Page::new("flip-dot-display", flip_dot_display::render, flip_dot_display::script),
    Page::new("e-ink-panel", e_ink_panel::render, e_ink_panel::script),
    Page::new("contour-field", contour_field::render, contour_field::script),
    Page::new("particle-text", particle_text::render, particle_text::script),
    Page::new("particle-image", particle_image::render, particle_image::script),
    Page::new("wireframe-globe", wireframe_globe::render, wireframe_globe::script),
    Page::new("oscilloscope", oscilloscope::render, oscilloscope::script),
    Page::new("text-scramble", text_scramble::render, text_scramble::script),
    Page::new("text-roll", text_roll::render, text_roll::script),
    Page::new(
        "word-sync-captions",
        word_sync_captions::render,
        word_sync_captions::script,
    ),
    Page::new("dither-video", dither_video::render, dither_video::script),
    Page::new("ascii-video", ascii_video::render, ascii_video::script),
    Page::new("ascii-3d", ascii_3d::render, ascii_3d::script),
    Page::new("pixel-image", pixel_image::render, pixel_image::script),
    Page::new("pixel-font", pixel_font::render, pixel_font::script),
];
