//! Lucide glyphs chatcn needs that `gui`'s embedded set lacks, under `assets/icons/lucide/` (ISC, its LICENSE
//! beside them). Use `gui::Icon` for the rest; add a glyph here (one line) only when `gui::Icon` has none.

use gui::{Icon, SvgIcon};

macro_rules! glyphs {
    ($($(#[$doc:meta])* $name:ident, $glyph:ident => $file:literal,)*) => {
        $(
            static $glyph: SvgIcon = SvgIcon::new(
                concat!("lucide/", $file),
                include_str!(concat!("../assets/icons/lucide/", $file, ".svg")),
            );
            $(#[$doc])*
            #[must_use]
            pub fn $name() -> Icon {
                Icon::Svg(&$glyph)
            }
        )*
    };
}

glyphs! {
    /// A circle struck through: denied, blocked.
    ban, BAN => "ban",
    /// An open hand: waiting for the user's approval.
    hand, HAND => "hand",
    /// A wrench: a tool with no icon of its own.
    wrench, WRENCH => "wrench",
    /// A triangle pointing on: run.
    play, PLAY => "play",
    /// A line falling to the right: a drop.
    trending_down, TRENDING_DOWN => "trending-down",
    /// A stack of discs: a database.
    database, DATABASE => "database",
}
