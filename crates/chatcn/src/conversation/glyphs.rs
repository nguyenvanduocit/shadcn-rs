//! Lucide glyphs (ISC, `assets/icons/lucide/LICENSE`) the Conversation elements need that `gui::Icon` lacks. They
//! sit here while `crate::icons` is shared; they move there with one `glyphs!` line each afterwards (filed under
//! CHATCN-B01).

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
    /// Signal arcs: the connection.
    wifi, WIFI => "wifi", r#"<path d="M12 20h.01"/><path d="M2 8.82a15 15 0 0 1 20 0"/><path d="M5 12.859a10 10 0 0 1 14 0"/><path d="M8.5 16.429a5 5 0 0 1 7 0"/>"#;
    /// An hourglass: wait until a time.
    hourglass, HOURGLASS => "hourglass", r#"<path d="M5 22h14"/><path d="M5 2h14"/><path d="M17 22v-4.172a2 2 0 0 0-.586-1.414L12 12l-4.414 4.414A2 2 0 0 0 7 17.828V22"/><path d="M7 2v4.172a2 2 0 0 0 .586 1.414L12 12l4.414-4.414A2 2 0 0 0 17 6.172V2"/>"#;
    /// A rewinding arrow: go back to a point.
    history, HISTORY => "history", r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>"#;
}
