//! Media gallery examples.
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::media::{MediaGalleryProps, MediaItem, MediaKind, media_gallery};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        let items = (0..18)
            .map(|n| MediaItem {
                id: format!("ridge-{n}"),
                kind: if n % 4 == 0 { MediaKind::Video } else { MediaKind::Image },
                title: format!("Ridge study {}", n + 1),
                thumbnail_src: super::scene(n % 3),
                created_at: Some(1_796_590_800 - i64::from(n) * 3600),
                duration: (n % 4 == 0).then_some(6.0),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        page_frame(
            "Media gallery",
            "Filter images and clips, select a range, or open an item in the viewer.",
            [
                example(
                    "Recent media",
                    media_gallery(
                        MediaGalleryProps::default()
                            .items(items)
                            .now(Some(1_796_590_900))
                            .on_download(|_| {})
                            .on_delete(|_| {}),
                    ),
                ),
                example("Loading", media_gallery(MediaGalleryProps::default().loading(true))),
                example("Empty", media_gallery(MediaGalleryProps::default())),
            ],
        )
    })
    .into_element()
}

/// Exercise the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "media-gallery-tile")?;
    s.frame("viewer")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.frame("closed")?;
    Ok(())
}
