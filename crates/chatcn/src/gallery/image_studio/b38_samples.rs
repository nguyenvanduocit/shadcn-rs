//! Decoded sample imagery for the Image Studio workflow gallery.

use crate::image_studio::{StudioImage, StudioRaster};

/// Provide raster handling for this component.
pub(super) fn raster() -> Option<StudioRaster> {
    let pixels = (0..48_u8)
        .flat_map(|y| {
            (0..64_u8).flat_map(move |x| {
                if y < 22 {
                    [42_u8.saturating_add(x), 80_u8.saturating_add(y), 142, 255]
                } else if x.abs_diff(35) <= y.saturating_sub(10) {
                    [151, 62_u8.saturating_add(y), 123, 255]
                } else {
                    [71, 66, 117, 255]
                }
            })
        })
        .collect::<Vec<_>>();
    StudioRaster::new(64, 48, pixels)
}

/// Provide sample handling for this component.
pub(super) fn sample() -> Option<gui::ImageSource> {
    raster().and_then(|raster| raster.image())
}

/// Provide image handling for this component.
pub(super) fn image(id: &str, alt: &str) -> StudioImage {
    StudioImage {
        id: id.into(),
        src: sample(),
        alt: alt.into(),
        width: 64,
        height: 48,
        ..Default::default()
    }
}
