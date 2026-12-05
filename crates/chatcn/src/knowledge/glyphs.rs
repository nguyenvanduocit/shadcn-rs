//! Lucide glyphs (ISC, `assets/icons/lucide/LICENSE`) the Knowledge elements need that `gui::Icon` lacks. Each
//! element declares the ones it uses with [`glyph!`] in its own file, so elements never share a glyph list.

/// Declare `pub(crate) fn <name>() -> gui::Icon` for Lucide glyph bodies:
/// `glyph! { /// doc
/// name, STATIC => "lucide-file-name", r#"<path d="..."/>"#; }`.
macro_rules! glyph {
    ($($(#[$doc:meta])* $name:ident, $glyph:ident => $file:literal, $body:literal;)*) => {
        $(
            static $glyph: gui::SvgIcon = gui::SvgIcon::new(
                concat!("lucide/", $file),
                concat!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
                    $body,
                    "</svg>"
                ),
            );
            $(#[$doc])*
            #[must_use]
            pub(crate) fn $name() -> gui::Icon {
                gui::Icon::Svg(&$glyph)
            }
        )*
    };
}
