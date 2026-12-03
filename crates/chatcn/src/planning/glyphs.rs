//! Lucide glyphs (ISC, `assets/icons/lucide/LICENSE`) the Planning elements need that `gui::Icon` lacks. They sit
//! here, not in `crate::icons`, while the foundation is under review; they move there with one `glyphs!` line each
//! afterwards (filed under CHATCN-B07).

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
    /// A circle with a bar: blocked.
    circle_minus, CIRCLE_MINUS => "circle-minus", r#"<circle cx="12" cy="12" r="10"/><path d="M8 12h8"/>"#;
    /// A circle with a square: stopped.
    circle_stop, CIRCLE_STOP => "circle-stop", r#"<circle cx="12" cy="12" r="10"/><rect x="9" y="9" width="6" height="6" rx="1"/>"#;
    /// A cross: remove.
    x, X => "x", r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#;
    /// Four corners: fit to view.
    scan, SCAN => "scan", r#"<path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/>"#;
    /// A fork: a subagent.
    git_fork, GIT_FORK => "git-fork", r#"<circle cx="12" cy="18" r="3"/><circle cx="6" cy="6" r="3"/><circle cx="18" cy="6" r="3"/><path d="M18 9v2c0 .6-.4 1-1 1H7c-.6 0-1-.4-1-1V9"/><path d="M12 12v3"/>"#;
    /// Two arrows passing: a handoff.
    arrow_right_left, ARROW_RIGHT_LEFT => "arrow-right-left", r#"<path d="m16 3 4 4-4 4"/><path d="M20 7H4"/><path d="m8 21-4-4 4-4"/><path d="M4 17h16"/>"#;
    /// A chip: the model.
    cpu, CPU => "cpu", r#"<path d="M12 20v2"/><path d="M12 2v2"/><path d="M17 20v2"/><path d="M17 2v2"/><path d="M2 12h2"/><path d="M2 17h2"/><path d="M2 7h2"/><path d="M20 12h2"/><path d="M20 17h2"/><path d="M20 7h2"/><path d="M7 20v2"/><path d="M7 2v2"/><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="8" y="8" width="8" height="8" rx="1"/>"#;
}
