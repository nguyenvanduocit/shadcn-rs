//! Lucide glyphs (ISC, `assets/icons/lucide/LICENSE`) the Research elements need that `gui::Icon` lacks. They sit
//! here, not in `crate::icons`, as the Agents and Code glyphs do.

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
            pub(crate) fn $name() -> Icon {
                Icon::Svg(&$glyph)
            }
        )*
    };
}

glyph! {
    /// A circle with a square: stopped.
    circle_stop, CIRCLE_STOP => "circle-stop", r#"<circle cx="12" cy="12" r="10"/><rect x="9" y="9" width="6" height="6" rx="1"/>"#;
    /// A circle struck through: skipped.
    circle_slash, CIRCLE_SLASH => "circle-slash", r#"<circle cx="12" cy="12" r="10"/><line x1="9" x2="15" y1="15" y2="9"/>"#;
    /// A bulleted list: the full results view.
    list, LIST => "list", r#"<path d="M3 12h.01"/><path d="M3 18h.01"/><path d="M3 6h.01"/><path d="M8 12h13"/><path d="M8 18h13"/><path d="M8 6h13"/>"#;
    /// Three rows: the compact results view.
    rows, ROWS => "rows-3", r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M21 9H3"/><path d="M21 15H3"/>"#;
    /// Four tiles: the image grid.
    grid, GRID => "layout-grid", r#"<rect width="7" height="7" x="3" y="3" rx="1"/><rect width="7" height="7" x="14" y="3" rx="1"/><rect width="7" height="7" x="14" y="14" rx="1"/><rect width="7" height="7" x="3" y="14" rx="1"/>"#;
    /// A clock turning back: version history.
    history, HISTORY => "history", r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>"#;
}
