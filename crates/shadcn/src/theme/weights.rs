//! The weights a theme draws for the weights text asks for. A design writes a role's weight as CSS does (400, 500,
//! 600, 700); the theme says which weight each of those is drawn at, as claude.ai's design system draws dark-mode
//! text lighter (`--font-wght-regular: "wght" 360` and so on) because light text on a dark ground reads heavier
//! than the same weight dark on light.

/// The drawn weight of each named step. Upstream's theme draws each at its own value (400, 500, 600, 700).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FontWeights {
    /// Drawn for 400 (`font-normal`).
    pub regular: u16,
    /// Drawn for 500 (`font-medium`).
    pub medium: u16,
    /// Drawn for 600 (`font-semibold`).
    pub semibold: u16,
    /// Drawn for 700 (`font-bold`).
    pub bold: u16,
}

impl FontWeights {
    setters!(const
        regular: u16,
        medium: u16,
        semibold: u16,
        bold: u16,
    );

    /// Each step drawn at its own weight.
    pub const CSS: Self = Self {
        regular: 400,
        medium: 500,
        semibold: 600,
        bold: 700,
    };

    /// The weight drawn for `asked`: a step's own, a weight between two steps at the same place between theirs, and a
    /// weight under 400 or over 700 moved as far as its nearest step is.
    #[must_use]
    pub fn drawn(self, asked: u16) -> u16 {
        let regular = (400, i32::from(self.regular));
        let medium = (500, i32::from(self.medium));
        let semibold = (600, i32::from(self.semibold));
        let bold = (700, i32::from(self.bold));
        let asked = i32::from(asked);
        let (low, high) = match asked {
            ..400 => (regular, regular),
            400..500 => (regular, medium),
            500..600 => (medium, semibold),
            600..700 => (semibold, bold),
            _ => (bold, bold),
        };
        let drawn = if low.0 == high.0 {
            asked.saturating_add(low.1.saturating_sub(low.0))
        } else {
            // Steps are 100 apart, so the share between them is (asked - low) / 100.
            let share = asked.saturating_sub(low.0);
            low.1.saturating_add(
                high.1
                    .saturating_sub(low.1)
                    .saturating_mul(share)
                    .checked_div(100)
                    .unwrap_or(0),
            )
        };
        u16::try_from(drawn.clamp(1, 1000)).unwrap_or(400)
    }
}

impl Default for FontWeights {
    fn default() -> Self {
        Self::CSS
    }
}
