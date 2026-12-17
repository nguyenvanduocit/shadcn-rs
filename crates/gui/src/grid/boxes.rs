//! Box-drawing and block characters drawn as rectangles filling their cell,
//! as kitty, wezterm and ghostty draw them: a font's glyph for `│` or `█`
//! is as tall as the font's line, not the cell, so its rows would not join.
//! Lines meet at the cell's centre and reach its edges, which are on device
//! pixels, so neighbouring cells join without a seam.

use crate::color::Color;
use crate::geometry::Bounds;
use crate::scene::Item;

/// Arms of a line character, up, right, down, left: 0 none, 1 light,
/// 2 heavy, 3 double.
type Arms = [u8; 4];

/// The arms of `c`, if it is a line character drawn here.
fn arms(c: char) -> Option<Arms> {
    Some(match c {
        '─' => [0, 1, 0, 1],
        '━' => [0, 2, 0, 2],
        '│' => [1, 0, 1, 0],
        '┃' => [2, 0, 2, 0],
        '┌' => [0, 1, 1, 0],
        '┍' => [0, 2, 1, 0],
        '┎' => [0, 1, 2, 0],
        '┏' => [0, 2, 2, 0],
        '┐' => [0, 0, 1, 1],
        '┑' => [0, 0, 1, 2],
        '┒' => [0, 0, 2, 1],
        '┓' => [0, 0, 2, 2],
        '└' => [1, 1, 0, 0],
        '┕' => [1, 2, 0, 0],
        '┖' => [2, 1, 0, 0],
        '┗' => [2, 2, 0, 0],
        '┘' => [1, 0, 0, 1],
        '┙' => [1, 0, 0, 2],
        '┚' => [2, 0, 0, 1],
        '┛' => [2, 0, 0, 2],
        '├' => [1, 1, 1, 0],
        '┝' => [1, 2, 1, 0],
        '┞' => [2, 1, 1, 0],
        '┟' => [1, 1, 2, 0],
        '┠' => [2, 1, 2, 0],
        '┡' => [2, 2, 1, 0],
        '┢' => [1, 2, 2, 0],
        '┣' => [2, 2, 2, 0],
        '┤' => [1, 0, 1, 1],
        '┥' => [1, 0, 1, 2],
        '┦' => [2, 0, 1, 1],
        '┧' => [1, 0, 2, 1],
        '┨' => [2, 0, 2, 1],
        '┩' => [2, 0, 1, 2],
        '┪' => [1, 0, 2, 2],
        '┫' => [2, 0, 2, 2],
        '┬' => [0, 1, 1, 1],
        '┭' => [0, 1, 1, 2],
        '┮' => [0, 2, 1, 1],
        '┯' => [0, 2, 1, 2],
        '┰' => [0, 1, 2, 1],
        '┱' => [0, 1, 2, 2],
        '┲' => [0, 2, 2, 1],
        '┳' => [0, 2, 2, 2],
        '┴' => [1, 1, 0, 1],
        '┵' => [1, 1, 0, 2],
        '┶' => [1, 2, 0, 1],
        '┷' => [1, 2, 0, 2],
        '┸' => [2, 1, 0, 1],
        '┹' => [2, 1, 0, 2],
        '┺' => [2, 2, 0, 1],
        '┻' => [2, 2, 0, 2],
        '┼' => [1, 1, 1, 1],
        '┽' => [1, 1, 1, 2],
        '┾' => [1, 2, 1, 1],
        '┿' => [1, 2, 1, 2],
        '╀' => [2, 1, 1, 1],
        '╁' => [1, 1, 2, 1],
        '╂' => [2, 1, 2, 1],
        '╃' => [2, 1, 1, 2],
        '╄' => [2, 2, 1, 1],
        '╅' => [1, 1, 2, 2],
        '╆' => [1, 2, 2, 1],
        '╇' => [2, 2, 1, 2],
        '╈' => [1, 2, 2, 2],
        '╉' => [2, 1, 2, 2],
        '╊' => [2, 2, 2, 1],
        '╋' => [2, 2, 2, 2],
        '═' => [0, 3, 0, 3],
        '║' => [3, 0, 3, 0],
        '╴' => [0, 0, 0, 1],
        '╵' => [1, 0, 0, 0],
        '╶' => [0, 1, 0, 0],
        '╷' => [0, 0, 1, 0],
        '╸' => [0, 0, 0, 2],
        '╹' => [2, 0, 0, 0],
        '╺' => [0, 2, 0, 0],
        '╻' => [0, 0, 2, 0],
        '╼' => [0, 2, 0, 1],
        '╽' => [1, 0, 2, 0],
        '╾' => [0, 1, 0, 2],
        '╿' => [2, 0, 1, 0],
        _ => return None,
    })
}

/// The parts of the cell a block character fills, in eighths of its width
/// and height (`x0, y0, x1, y1`), and its alpha (a shade).
fn block(c: char) -> Option<(&'static [[u8; 4]], f32)> {
    const FULL: &[[u8; 4]] = &[[0, 0, 8, 8]];
    Some(match c {
        '▀' => (&[[0, 0, 8, 4]], 1.0),
        '▁' => (&[[0, 7, 8, 8]], 1.0),
        '▂' => (&[[0, 6, 8, 8]], 1.0),
        '▃' => (&[[0, 5, 8, 8]], 1.0),
        '▄' => (&[[0, 4, 8, 8]], 1.0),
        '▅' => (&[[0, 3, 8, 8]], 1.0),
        '▆' => (&[[0, 2, 8, 8]], 1.0),
        '▇' => (&[[0, 1, 8, 8]], 1.0),
        '█' => (FULL, 1.0),
        '▉' => (&[[0, 0, 7, 8]], 1.0),
        '▊' => (&[[0, 0, 6, 8]], 1.0),
        '▋' => (&[[0, 0, 5, 8]], 1.0),
        '▌' => (&[[0, 0, 4, 8]], 1.0),
        '▍' => (&[[0, 0, 3, 8]], 1.0),
        '▎' => (&[[0, 0, 2, 8]], 1.0),
        '▏' => (&[[0, 0, 1, 8]], 1.0),
        '▐' => (&[[4, 0, 8, 8]], 1.0),
        '░' => (FULL, 0.25),
        '▒' => (FULL, 0.5),
        '▓' => (FULL, 0.75),
        '▔' => (&[[0, 0, 8, 1]], 1.0),
        '▕' => (&[[7, 0, 8, 8]], 1.0),
        '▖' => (&[[0, 4, 4, 8]], 1.0),
        '▗' => (&[[4, 4, 8, 8]], 1.0),
        '▘' => (&[[0, 0, 4, 4]], 1.0),
        '▙' => (&[[0, 0, 4, 8], [4, 4, 8, 8]], 1.0),
        '▚' => (&[[0, 0, 4, 4], [4, 4, 8, 8]], 1.0),
        '▛' => (&[[0, 0, 8, 4], [0, 4, 4, 8]], 1.0),
        '▜' => (&[[0, 0, 8, 4], [4, 4, 8, 8]], 1.0),
        '▝' => (&[[4, 0, 8, 4]], 1.0),
        '▞' => (&[[4, 0, 8, 4], [0, 4, 4, 8]], 1.0),
        '▟' => (&[[4, 0, 8, 8], [0, 4, 4, 8]], 1.0),
        _ => return None,
    })
}

/// The arms of a rounded corner, which turns on a quarter circle:
/// `╭ ╮ ╰ ╯`, as light corners.
fn rounded(c: char) -> Option<Arms> {
    Some(match c {
        '╭' => [0, 1, 1, 0],
        '╮' => [0, 0, 1, 1],
        '╰' => [1, 1, 0, 0],
        '╯' => [1, 0, 0, 1],
        _ => return None,
    })
}

/// Whether `c` is drawn here rather than by a font.
pub(super) fn drawn(c: char) -> bool {
    arms(c).is_some() || rounded(c).is_some() || block(c).is_some()
}

/// Draw `c` into `cell` (its edges on device pixels) in `color`, at
/// `scale`; `width` is the cell's width, which sets the line thickness.
pub(super) fn draw(c: char, cell: Bounds, width: f32, scale: f32, color: Color, out: &mut Vec<Item>) {
    let snap = |v: f32| (v * scale).round() / scale;
    // A light line is a tenth of the cell's width, at least a device pixel.
    let light = snap(width / 10.0).max(1.0 / scale);
    if let Some(arms) = rounded(c) {
        corner(arms, cell, light, snap, color, out);
        return;
    }
    let mut fill = |x0: f32, y0: f32, x1: f32, y1: f32, color: Color| {
        let (x0, y0, x1, y1) = (snap(x0), snap(y0), snap(x1), snap(y1));
        if x1 > x0 && y1 > y0 {
            out.push(Item::Rect {
                bounds: Bounds {
                    x: x0,
                    y: y0,
                    width: x1 - x0,
                    height: y1 - y0,
                },
                color,
            });
        }
    };
    if let Some((parts, alpha)) = block(c) {
        let ex = |e: u8| (cell.width * f32::from(e)).mul_add(0.125, cell.x);
        let ey = |e: u8| (cell.height * f32::from(e)).mul_add(0.125, cell.y);
        for [x0, y0, x1, y1] in parts {
            fill(ex(*x0), ey(*y0), ex(*x1), ey(*y1), color.opacity(alpha));
        }
        return;
    }
    let Some([up, right, down, left]) = arms(c) else {
        return;
    };
    let thick = |w: u8| if w == 2 { light * 2.0 } else { light };
    let (cx, cy) = (snap(cell.x + cell.width / 2.0), snap(cell.y + cell.height / 2.0));
    let (right_edge, bottom) = (cell.right(), cell.bottom());
    // Half the widest crossing line: an arm reaches past the centre by it,
    // so a corner closes.
    let across_v = thick(up.max(down)) / 2.0;
    let across_h = thick(left.max(right)) / 2.0;
    let gap = light;
    let mut vertical = |w: u8, y0: f32, y1: f32| match w {
        0 => {}
        3 => {
            fill(cx - gap - light, y0, cx - gap, y1, color);
            fill(cx + gap, y0, cx + gap + light, y1, color);
        }
        _ => {
            let t = thick(w);
            fill(cx - t / 2.0, y0, cx + t / 2.0, y1, color);
        }
    };
    vertical(up, cell.y, cy + across_h);
    vertical(down, cy - across_h, bottom);
    let mut horizontal = |w: u8, x0: f32, x1: f32| match w {
        0 => {}
        3 => {
            fill(x0, cy - gap - light, x1, cy - gap, color);
            fill(x0, cy + gap, x1, cy + gap + light, color);
        }
        _ => {
            let t = thick(w);
            fill(x0, cy - t / 2.0, x1, cy + t / 2.0, color);
        }
    };
    horizontal(left, cell.x, cx + across_v);
    horizontal(right, cx - across_v, right_edge);
}

/// A rounded corner with `arms` (one vertical, one horizontal) in `cell`:
/// each arm straight from the cell's edge, then a quarter circle of half
/// the cell's width between them, stroked `light` wide down the same
/// centre lines a square corner's arms take, so it joins its neighbours.
fn corner(arms: Arms, cell: Bounds, light: f32, snap: impl Fn(f32) -> f32, color: Color, out: &mut Vec<Item>) {
    let [up, right, ..] = arms;
    // In the cell's own coordinates, the centre lines on device pixels.
    let cx = snap(cell.x + cell.width / 2.0) - cell.x;
    let cy = snap(cell.y + cell.height / 2.0) - cell.y;
    let r = cell.width / 2.0;
    // The vertical arm's end at the edge, and where it turns; likewise the
    // horizontal arm's.
    let (v_edge, v_turn) = if up > 0 { (0.0, cy - r) } else { (cell.height, cy + r) };
    let (h_edge, h_turn) = if right > 0 { (cell.width, cx + r) } else { (0.0, cx - r) };
    // A quarter circle as a cubic: its controls `KAPPA` of the radius from
    // each end towards the corner.
    const KAPPA: f32 = 0.552_284_8;
    let path = crate::figure::PathBuilder::default()
        .move_to(cx, v_edge)
        .line_to(cx, v_turn)
        .cubic_to(
            cx,
            (cy - v_turn).mul_add(KAPPA, v_turn),
            (cx - h_turn).mul_add(KAPPA, h_turn),
            cy,
            h_turn,
            cy,
        )
        .line_to(h_edge, cy)
        .build();
    out.push(Item::Path {
        origin: (cell.x, cell.y),
        path,
        style: crate::figure::PathStyle::stroke(
            crate::scene::Gradient::Solid(color),
            crate::figure::Stroke::new(light),
        ),
    });
}
