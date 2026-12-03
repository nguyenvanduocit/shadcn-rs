//! Link preview: expanded with an image, compact, and loading.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div};

use crate::content::{LinkPreviewProps, LinkPreviewState, LinkPreviewVariant, link_preview};
use crate::gallery::content::picture;
use crate::gallery::{example, page_frame};

fn docs() -> LinkPreviewProps {
    LinkPreviewProps::default()
        .url("https://www.vitejs.dev/guide/build".to_owned())
        .title(Some("Building for production".to_owned()))
        .description(Some(
            "When it is time to deploy your app, run vite build. It bundles for production and writes to dist."
                .to_owned(),
        ))
        .site_name(Some("Vite".to_owned()))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let expanded = link_preview(
            docs()
                .image(picture(382, 200, [99, 102, 241], [236, 72, 153]))
                .variant(LinkPreviewVariant::Expanded),
        );
        let compact = link_preview(docs());
        let loading = link_preview(docs().state(LinkPreviewState::Loading));
        page_frame(
            "Link preview",
            "A link with its title, site and picture; it opens on click or Enter.",
            [
                example("Expanded", div().width(380.0).child(expanded)),
                example("Compact", div().width(420.0).child(compact)),
                example("Loading", div().width(420.0).child(loading)),
            ],
        )
    })
    .into_element()
}
