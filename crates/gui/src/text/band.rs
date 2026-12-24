//! How a selection looks (ADR-0059): what of its lines is filled, and in what
//! colour. Pure, and the same for an input and for text in an area.
//!
//! A selection that goes on past a line fills it to the edge of its box, as
//! AppKit's and WebKit's do: a blank line shows, and so does whether a line
//! break is selected.

use crate::color::Color;
use crate::geometry::Bounds;

/// The bytes of a text that are selected, and where the selection goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Band {
    pub(crate) from: usize,
    pub(crate) to: usize,
    /// It comes from a text before this one.
    pub(crate) before: bool,
    /// It goes on past the last line it has here: into another text, or over
    /// the line break selected last.
    pub(crate) after: bool,
    /// How far below this text's box the next one it goes on into starts.
    pub(crate) gap: f32,
}

/// The box a selection is painted in: its width, whether its lines run right
/// to left, and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lines {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) rtl: bool,
}

impl Band {
    /// Widen `boxes`, what the text selected covers line after line, to the
    /// box's edges where the selection goes on: from the start of each line
    /// it came to from the one before, to the end of each it leaves for the
    /// next, and down to the text it goes on into.
    pub(crate) fn fill<'b>(self, boxes: impl IntoIterator<Item = &'b mut Bounds>, within: Lines) {
        let mut lines: Vec<Vec<&'b mut Bounds>> = Vec::new();
        for b in boxes {
            match lines.last_mut() {
                Some(line) if line.first().is_some_and(|first| (first.y - b.y).abs() < 0.5) => line.push(b),
                _ => lines.push(vec![b]),
            }
        }
        let count = lines.len();
        for (n, line) in lines.iter_mut().enumerate() {
            let last = n.saturating_add(1) == count;
            let starts = self.before || n > 0;
            let ends = self.after || !last;
            let (left, right) = if within.rtl { (ends, starts) } else { (starts, ends) };
            if left && let Some(b) = line.iter_mut().min_by(|a, b| a.x.total_cmp(&b.x)) {
                let to = b.x.min(0.0);
                b.width += b.x - to;
                b.x = to;
            }
            if right && let Some(b) = line.iter_mut().max_by(|a, b| a.right().total_cmp(&b.right())) {
                b.width = b.right().max(within.width) - b.x;
            }
            if last && self.gap > 0.0 {
                for b in line {
                    b.height = (within.height + self.gap - b.y).max(b.height);
                }
            }
        }
    }
}

/// What is painted behind selected text of colour `text`: what the app says
/// (`own`), else the blue of the system's own text, deeper under light text.
/// In a window that is not `active` it is the grey of that.
pub(crate) fn behind(own: Option<Color>, text: Color, active: bool) -> Color {
    let color = own.unwrap_or_else(|| {
        // Between the muted text of a light theme and that of a dark one.
        if text.luminance() > 0.25 {
            Color::hex(0x006f_b1ff).opacity(0.5)
        } else {
            Color::hex(0x0003_66d6).opacity(0.3)
        }
    });
    if active {
        return color;
    }
    let [l, ..] = color.to_oklab();
    Color::oklab([l, 0.0, 0.0], color.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WITHIN: Lines = Lines {
        width: 100.0,
        height: 60.0,
        rtl: false,
    };

    fn line(x: f32, y: f32, width: f32) -> Bounds {
        Bounds {
            x,
            y,
            width,
            height: 20.0,
        }
    }

    fn filled(band: Band, within: Lines, mut boxes: Vec<Bounds>) -> Vec<Bounds> {
        band.fill(&mut boxes, within);
        boxes
    }

    #[test]
    fn lines_it_goes_on_past_are_filled_to_the_edge() {
        let boxes = vec![line(30.0, 0.0, 40.0), line(0.0, 20.0, 1.0), line(10.0, 40.0, 30.0)];
        assert_eq!(
            filled(Band::default(), WITHIN, boxes.clone()),
            [line(30.0, 0.0, 70.0), line(0.0, 20.0, 100.0), line(0.0, 40.0, 40.0)]
        );
        let rtl = Lines { rtl: true, ..WITHIN };
        assert_eq!(
            filled(Band::default(), rtl, boxes),
            [line(0.0, 0.0, 70.0), line(0.0, 20.0, 100.0), line(10.0, 40.0, 90.0)]
        );
        assert_eq!(
            filled(Band::default(), WITHIN, vec![line(30.0, 0.0, 40.0)]),
            [line(30.0, 0.0, 40.0)],
            "within one line, only what is selected"
        );
    }

    #[test]
    fn it_goes_on_into_the_text_after() {
        let band = Band {
            before: true,
            after: true,
            gap: 12.0,
            ..Band::default()
        };
        // Two boxes of one line (a run right to left in it): its ends alone
        // go to the edges.
        let boxes = vec![line(10.0, 40.0, 20.0), line(50.0, 40.0, 20.0)];
        let tall = |x, width| Bounds {
            height: 32.0,
            ..line(x, 40.0, width)
        };
        assert_eq!(filled(band, WITHIN, boxes), [tall(0.0, 30.0), tall(50.0, 50.0)]);
    }

    #[test]
    fn an_inactive_window_has_the_same_lightness_and_no_hue() {
        let active = behind(None, Color::BLACK, true);
        let grey = behind(None, Color::BLACK, false);
        assert!((active.to_oklab().first().copied().unwrap_or_default() - grey.to_oklab()[0]).abs() < 0.01);
        assert!(
            (grey.r - grey.g).abs() < 0.01 && (grey.g - grey.b).abs() < 0.01,
            "{grey:?}"
        );
        assert!((active.a - grey.a).abs() < f32::EPSILON);
        assert_eq!(behind(Some(Color::WHITE), Color::BLACK, true), Color::WHITE);
    }
}
