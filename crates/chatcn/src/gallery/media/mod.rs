//! Media galleries and deterministic, decoded fixture images.
use super::Page;
use crate::media::GeneratedImage;
use gui::prelude::*;
use gui::{Div, ImageSource, div, text};
use shadcn::{ButtonSize, ButtonVariant, button};

/// aspect ratio picker page.
pub mod aspect_ratio_picker;
/// generation settings page.
pub mod generation_settings;
/// image compare page.
pub mod image_compare;
/// image edit region page.
pub mod image_edit_region;
/// image generation page.
pub mod image_generation;
/// image loader page.
pub mod image_loader;
/// media gallery page.
pub mod media_gallery;
/// style picker page.
pub mod style_picker;
/// tool image gen page.
pub mod tool_image_gen;
/// video generation page.
pub mod video_generation;

/// Media pages in batch order.
pub const PAGES: &[Page] = &[
    Page::new("image-generation", image_generation::render, image_generation::script),
    Page::new(
        "image-edit-region",
        image_edit_region::render,
        image_edit_region::script,
    ),
    Page::new("video-generation", video_generation::render, video_generation::script),
    Page::new("media-gallery", media_gallery::render, media_gallery::script),
    Page::new("tool-image-gen", tool_image_gen::render, tool_image_gen::script),
    Page::new("image-loader", image_loader::render, image_loader::script),
    Page::new("image-compare", image_compare::render, image_compare::script),
    Page::new(
        "aspect-ratio-picker",
        aspect_ratio_picker::render,
        aspect_ratio_picker::script,
    ),
    Page::new("style-picker", style_picker::render, style_picker::script),
    Page::new(
        "generation-settings",
        generation_settings::render,
        generation_settings::script,
    ),
];

fn column(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}

fn demo_button(name: &'static str, label: &'static str, act: impl Fn() + 'static) -> Div {
    button(ButtonVariant::Outline, ButtonSize::Sm)
        .named(name)
        .child(text(label))
        .on_click(move |_| act())
        .into_div()
}

fn scene(palette: u8) -> Option<ImageSource> {
    // A small opaque raster fixture with two ridgelines and a sun.
    let mut pixels = Vec::with_capacity(160 * 90 * 4);
    let (sky, sun, far, near) = match palette {
        1 => ([34_u8, 48, 75], [237_u8, 189, 153], [92_u8, 98, 135], [18_u8, 32, 49]),
        2 => ([80_u8, 40, 63], [255_u8, 205, 135], [137_u8, 75, 104], [46_u8, 30, 48]),
        _ => ([48_u8, 59, 90], [255_u8, 205, 165], [99_u8, 94, 137], [33_u8, 41, 68]),
    };
    for y in 0..90_i16 {
        for x in 0..160_i16 {
            let ridge = (x - 55).abs() / 2 + 26;
            let front = 63 + (x - 117).abs() / 5;
            let color = if y > front {
                near
            } else if y > ridge {
                far
            } else if (x - 114) * (x - 114) + (y - 28) * (y - 28) < 95 {
                sun
            } else {
                sky.map(|c| c.saturating_add(u8::try_from(y / 4).unwrap_or_default()))
            };
            pixels.extend_from_slice(&color);
            pixels.push(255);
        }
    }
    ImageSource::from_rgba(160, 90, &pixels)
}

fn variations() -> Vec<GeneratedImage> {
    (0..2_u8)
        .map(|i| GeneratedImage {
            id: format!("ridge-{i}"),
            src: scene(i),
            alt: format!("Ridge study {}", i + 1),
            width: Some(160),
            height: Some(90),
            ..Default::default()
        })
        .collect()
}
