//! Lucide glyphs (ISC, `assets/icons/lucide/LICENSE`) the Content elements need that `gui::Icon` lacks. They sit
//! here, not in `crate::icons`, while the foundation is under review; they move there with one `glyphs!` line each
//! afterwards (filed under CHATCN-B04).

use gui::{Icon, SvgIcon};

macro_rules! glyph {
    ($($(#[$doc:meta])* $name:ident, $glyph:ident => $file:literal, $body:literal;)*) => {
        $(
            static $glyph: SvgIcon = SvgIcon::new(
                concat!("lucide/", $file),
                concat!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                    $body,
                    "</svg>"
                ),
            );
            $(#[$doc])*
            #[must_use]
            pub fn $name() -> Icon {
                Icon::Svg(&$glyph)
            }
        )*
    };
}

glyph! {
    /// Two arrows out to the corners: expand, full screen.
    maximize, MAXIMIZE => "maximize-2", r#"<path d="M15 3h6v6"/><path d="M9 21H3v-6"/><path d="M21 3l-7 7"/><path d="M3 21l7-7"/>"#;
    /// A magnifier with a plus.
    zoom_in, ZOOM_IN => "zoom-in", r#"<circle cx="11" cy="11" r="8"/><path d="M21 21l-4.35-4.35"/><path d="M11 8v6"/><path d="M8 11h6"/>"#;
    /// A magnifier with a minus.
    zoom_out, ZOOM_OUT => "zoom-out", r#"<circle cx="11" cy="11" r="8"/><path d="M21 21l-4.35-4.35"/><path d="M8 11h6"/>"#;
    /// Four corners: fit the view.
    scan, SCAN => "scan", r#"<path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/>"#;
    /// A picture struck through: an image that did not load.
    image_off, IMAGE_OFF => "image-off", r#"<path d="M2 2l20 20"/><path d="M10.41 10.41a2 2 0 1 1-2.83-2.83"/><path d="M13.5 13.5L6 21"/><path d="M18 12l3 3"/><path d="M3.59 3.59A1.99 1.99 0 0 0 3 5v14a2 2 0 0 0 2 2h14c.55 0 1.052-.22 1.41-.59"/><path d="M21 15V5a2 2 0 0 0-2-2H9"/>"#;
    /// A sheet with cells: CSV, spreadsheets.
    file_spreadsheet, FILE_SPREADSHEET => "file-spreadsheet", r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M8 13h2"/><path d="M14 13h2"/><path d="M8 17h2"/><path d="M14 17h2"/>"#;
    /// A sheet with a zipper: archives.
    file_archive, FILE_ARCHIVE => "file-archive", r#"<path d="M10 12v-1"/><path d="M10 18v-2"/><path d="M10 7V6"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M15.5 22H18a2 2 0 0 0 2-2V7l-5-5H6a2 2 0 0 0-2 2v16a2 2 0 0 0 .274 1.01"/><circle cx="10" cy="20" r="2"/>"#;
    /// A sheet with a picture: images.
    file_image, FILE_IMAGE => "file-image", r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><circle cx="10" cy="12" r="2"/><path d="M20 17l-1.296-1.296a2.41 2.41 0 0 0-3.408 0L9 22"/>"#;
    /// An easel: slide decks.
    presentation, PRESENTATION => "presentation", r#"<path d="M2 3h20"/><path d="M21 3v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V3"/><path d="M7 21l5-5 5 5"/>"#;
}
