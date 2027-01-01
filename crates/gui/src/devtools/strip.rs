//! `strip`: a motion as one picture. The page on frames a set time apart,
//! each labelled with its time, side by side in one PNG, so whoever reads
//! pictures and not films (an agent) sees how a thing moves.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{SIGHT, Target};
use super::{Session, flag_num, flags, node_of, num, save, showing, shown_rect};
use crate::app::Scenario;
use crate::color::Color;
use crate::convert::{f32_to_i32, f32_to_u32, f64_to_u64, u32_to_f32, usize_to_f32};
use crate::element::{IntoElement, div, image, text};
use crate::geometry::Bounds;
use crate::image::{ImageSource, Pixels};
use crate::prelude::*;
use crate::styled::Styled;

/// How many frames a strip holds unless told.
const FRAMES: usize = 8;
/// The most frames in one strip: past it each is too small to read.
const MOST: usize = 24;
/// How far apart they are unless told, milliseconds: eight of them cover a
/// 350 ms transition.
const EVERY: f32 = 50.0;
/// The room the frames of a sheet share each way, pixels: past about this,
/// what reads pictures shrinks them.
const ROOM: f32 = 1600.0;
/// Around each frame, and the height of its label.
const GAP: f32 = 12.0;
const LABEL: f32 = 20.0;
/// How far past the node named its frames reach, logical pixels.
const MARGIN: f32 = 12.0;
const SHEET: u32 = 0x0045_4b57;

/// What a `strip` line asks for.
#[derive(Debug, PartialEq)]
struct Asked<'a> {
    path: PathBuf,
    /// Show only where this node is over the frames.
    sel: Option<&'a str>,
    frames: usize,
    every: Duration,
}

fn asked(args: &[String]) -> Result<Asked<'_>, String> {
    let (flags, rest) = flags(args);
    let path = rest.first().ok_or("strip: needs a PATH")?;
    let frames = flag_num(&flags, "frames")?.unwrap_or(FRAMES);
    if frames == 0 || frames > MOST {
        return Err(format!("strip: --frames is 1 to {MOST}"));
    }
    let every = flags
        .iter()
        .find(|(k, _)| *k == "every")
        .map_or(Ok(EVERY), |(_, v)| num(v))?;
    if !(1.0..=10_000.0).contains(&every) {
        return Err("strip: --every is 1 to 10000 milliseconds".to_owned());
    }
    Ok(Asked {
        path: PathBuf::from(path),
        sel: rest.get(1).map(|s| s.as_str()),
        frames,
        every: Duration::from_micros(f64_to_u64((f64::from(every) * 1000.0).round())),
    })
}

/// How the frames of a sheet are laid: how many a row, and the size each
/// is drawn at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    columns: usize,
    width: u32,
    height: u32,
}

impl Grid {
    /// `n` frames of `size` pixels in a sheet about as wide as a screen,
    /// each as large as [`ROOM`] lets it be and never enlarged.
    fn of(n: usize, size: (u32, u32)) -> Self {
        let (w, h) = (u32_to_f32(size.0).max(1.0), u32_to_f32(size.1).max(1.0));
        // The most room per frame, over every number of columns.
        let fit = |columns: usize| {
            let rows = n.div_ceil(columns.max(1));
            (ROOM / usize_to_f32(columns) / w)
                .min(ROOM / 1.6 / usize_to_f32(rows) / h)
                .min(1.0)
        };
        let columns = (1..=n.max(1)).max_by(|&a, &b| fit(a).total_cmp(&fit(b))).unwrap_or(1);
        let k = fit(columns);
        Self {
            columns,
            width: f32_to_u32((w * k).round()).max(1),
            height: f32_to_u32((h * k).round()).max(1),
        }
    }
}

/// `p` drawn `width`x`height`, no larger than it is: each pixel the mean of
/// those it covers, so a thin line fades and never drops out.
fn shrunk(p: &Pixels, width: u32, height: u32) -> Option<Pixels> {
    // The source pixels one of `n` covers of `len`.
    let span = |i: u32, n: u32, len: u32| {
        let at = |i: u32| {
            let at = u64::from(i).saturating_mul(u64::from(len)).checked_div(u64::from(n));
            at.and_then(|at| u32::try_from(at).ok()).unwrap_or(len)
        };
        let from = at(i);
        from..at(i.saturating_add(1)).max(from.saturating_add(1)).min(len)
    };
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let (mut sum, mut n) = ([0_u32; 4], 0_u32);
            for sy in span(y, height, p.height()) {
                for sx in span(x, width, p.width()) {
                    let Some(c) = p.pixel(sx, sy) else { continue };
                    for (s, c) in sum.iter_mut().zip(c) {
                        *s = s.saturating_add(u32::from(c));
                    }
                    n = n.saturating_add(1);
                }
            }
            data.extend(sum.map(|s| {
                let mean = s.checked_div(n).unwrap_or(0);
                u8::try_from(mean).unwrap_or(u8::MAX)
            }));
        }
    }
    Pixels::from_vec(width, height, data)
}

/// The part of `shot` that `area` (logical pixels of a window drawn at
/// `scale`) covers; `None` when it is outside it.
fn part(shot: &Pixels, area: Bounds, scale: f32) -> Option<Pixels> {
    let edge = |v: f32, most: u32| (v * scale).clamp(0.0, u32_to_f32(most));
    let (x0, x1) = (
        edge(area.x, shot.width()).floor(),
        edge(area.right(), shot.width()).ceil(),
    );
    let (y0, y1) = (
        edge(area.y, shot.height()).floor(),
        edge(area.bottom(), shot.height()).ceil(),
    );
    shot.crop(f32_to_i32(x0), f32_to_i32(y0), f32_to_u32(x1 - x0), f32_to_u32(y1 - y0))
}

/// `cells`, each under its label, as one picture.
fn sheet(cells: Vec<(String, Pixels)>, grid: Grid) -> Result<Pixels, String> {
    let (w, h) = (u32_to_f32(grid.width), u32_to_f32(grid.height));
    // A label of a narrow frame keeps its room.
    let column = w.max(72.0);
    let rows = usize_to_f32(cells.len().div_ceil(grid.columns.max(1)));
    let columns = usize_to_f32(grid.columns);
    let size = (columns * (column + GAP) + GAP, rows * (h + LABEL + GAP) + GAP);
    let cells: Vec<(String, ImageSource)> = cells
        .into_iter()
        .map(|(l, p)| (l, ImageSource::from_pixels(p)))
        .collect();
    let mut page = Scenario::measuring(
        move || {
            let rows = cells.chunks(grid.columns.max(1)).map(|row| {
                div()
                    .display(Display::Flex)
                    .gap(GAP)
                    .children(row.iter().map(|(label, shot)| {
                        div()
                            .width(column)
                            .child(div().height(LABEL).child(text(label.clone()).text_size(13.0)))
                            .child(image(shot.clone()).width(w).height(h))
                    }))
            });
            div()
                .size(pct(100.0))
                .padding(GAP)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(GAP)
                .background(Color::hex(SHEET))
                .text_color(Color::WHITE)
                .children(rows)
                .into_element()
        },
        f32_to_u32(size.0.ceil()),
        f32_to_u32(size.1.ceil()),
        1.0,
    )
    .map_err(|e| e.to_string())?;
    page.settle().map_err(|e| e.to_string())?;
    page.shot(false).map_err(|e| e.to_string())
}

impl Session {
    /// `strip`: the page now and on each of the frames after, `every`
    /// apart, drawn and read back as presented, then written side by side.
    pub(super) fn strip(&mut self, args: &[String]) -> Result<String, String> {
        let Asked {
            path,
            sel,
            frames,
            every,
        } = asked(args)?;
        let mut shots = Vec::with_capacity(frames);
        let mut area: Option<Bounds> = None;
        let mut scale = 1.0;
        for i in 0..frames {
            if i > 0 {
                self.scenario.wait(every);
                self.draw()?;
            }
            let target = showing(&mut self.scenario);
            let (frame, seen) = (target.frame(), target.presented());
            // Where the node is on every frame that has it: one that opens
            // is not there at first, one that closes not at last.
            if let Some(found) = sel.and_then(|s| node_of(frame, seen, s).ok())
                && let Some(n) = frame.node(found)
            {
                let at = shown_rect(frame, seen, found, n.bounds(SIGHT));
                area = Some(area.map_or(at, |a| a.union(&at)));
            }
            let window = frame.viewport(SIGHT).width;
            let shot = self.scenario.shot(false).map_err(|e| e.to_string())?;
            if window > 0.0 {
                scale = u32_to_f32(shot.width()) / window;
            }
            shots.push(shot);
        }
        if let Some(sel) = sel {
            let area = area.ok_or_else(|| format!("strip: no frame has {sel:?}"))?;
            shots = shots
                .iter()
                .map(|s| part(s, area.outset(MARGIN), scale))
                .collect::<Option<_>>()
                .ok_or_else(|| format!("strip: {sel:?} is outside the window ({area})"))?;
        }
        let still = shots.windows(2).all(|w| matches!(w, [a, b] if a.data() == b.data()));
        let size = shots.first().map_or((0, 0), |s| (s.width(), s.height()));
        let grid = Grid::of(shots.len(), size);
        let cells = shots
            .iter()
            .zip(0_u32..)
            .map(|(s, i)| {
                let small = shrunk(s, grid.width, grid.height)?;
                Some((format!("+{} ms", every.saturating_mul(i).as_millis()), small))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or("strip: a frame could not be scaled")?;
        // On a thread of its own: the sheet is a page too, and a scenario
        // sets its thread's clock to its own start, which would take this
        // page's back.
        let made = std::thread::spawn(move || sheet(cells, grid))
            .join()
            .map_err(|_| "strip: the sheet could not be drawn".to_owned())??;
        save(&made, &path)?;
        Ok(told(&path, &made, (frames, every), grid, still))
    }
}

/// What a strip answers: what it wrote, and why nothing moves in it.
fn told(path: &Path, made: &Pixels, (frames, every): (usize, Duration), grid: Grid, still: bool) -> String {
    let mut out = format!(
        "wrote {} ({}x{}): {frames} frames {} ms apart, {} a row, each {}x{}",
        path.display(),
        made.width(),
        made.height(),
        every.as_millis(),
        grid.columns,
        grid.width,
        grid.height
    );
    if still && frames > 1 {
        out.push_str(
            "\nevery frame is the same: motion ends as it starts until `motion play`, given before the act that \
             starts it",
        );
    }
    out
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "test pictures are a few hundred pixels wide"
)]
mod tests {
    use super::*;
    use crate::reactive::Signal;

    /// A black box that slides 100 px right over 200 ms once `moved` is set.
    fn slider() -> Session {
        let on = Signal::labeled("moved", false);
        let scenario = Scenario::measuring(
            move || {
                div()
                    .size(pct(100.0))
                    .background(Color::WHITE)
                    .child(
                        div()
                            .named("slider")
                            .size(40.0)
                            .background(Color::BLACK)
                            .transition(Properties::TRANSFORM)
                            .duration_ms(200.0)
                            .translate_x(move || crate::style::Calc::px(if on.get() { 100.0 } else { 0.0 })),
                    )
                    .into_element()
            },
            320,
            200,
            1.0,
        )
        .expect("a scenario");
        Session::new(scenario).expect("a session")
    }

    /// Where the black box starts in each frame of a one-row sheet of
    /// frames `width` wide, by the middle row of the box.
    fn starts(sheet: &Pixels, frames: u32, width: u32) -> Vec<u32> {
        let (gap, label) = (f32_to_u32(GAP), f32_to_u32(LABEL));
        (0..frames)
            .map(|i| {
                let left = gap + i * (width + gap);
                (0..width)
                    .find(|x| sheet.pixel(left + x, gap + label + 20).is_some_and(|p| p[0] < 40))
                    .expect("the box is in every frame")
            })
            .collect()
    }

    #[test]
    fn a_strip_shows_a_motion_frame_by_frame_and_the_clock_goes_on_after_it() {
        let dir = std::env::temp_dir().join(format!("gui-strip-{}", std::process::id()));
        let png = dir.join("strip.png");
        let line = format!("strip {} --frames=4 --every=60", png.display());
        let mut s = slider();

        let out = s.run(&line).expect("strip");
        assert!(out.contains("every frame is the same"), "nothing moves yet: {out}");

        s.run("motion play").expect("motion");
        s.run("set moved true").expect("set");
        let out = s.run(&line).expect("strip");
        assert!(out.contains("4 a row, each 320x200"), "{out}");
        assert!(!out.contains("the same"), "{out}");
        let at = starts(&Pixels::load_png(&png).expect("the sheet"), 4, 320);
        assert!(at.windows(2).all(|w| w[1] > w[0]), "it moves right in each: {at:?}");
        assert!(at[0] < 5 && at[3] < 100, "from its start, still on its way: {at:?}");

        // The sheet is drawn by a scenario of its own: the page's clock is
        // where the strip left it, so the motion ends 20 ms on.
        s.run("wait 30").expect("wait");
        let shown = s.run("record #slider --frames=1").expect("record");
        assert!(shown.contains("shown 100"), "{shown}");
        std::fs::remove_dir_all(dir).expect("cleaned up");
    }

    #[test]
    fn a_strip_of_a_node_holds_where_it_goes() {
        let dir = std::env::temp_dir().join(format!("gui-strip-node-{}", std::process::id()));
        let png = dir.join("strip.png");
        let mut s = slider();
        s.run("motion play").expect("motion");
        s.run("set moved true").expect("set");
        // 0 to 140 px across and 0 to 40 down, 12 px more where the window goes on.
        let out = s
            .run(&format!("strip {} #slider --frames=5 --every=60", png.display()))
            .expect("strip");
        assert!(out.contains("each 152x52"), "{out}");
        let err = s.run(&format!("strip {} #nobody", png.display())).expect_err("no node");
        assert!(err.contains("no frame has"), "{err}");
        for bad in ["strip", "strip a.png --frames=0", "strip a.png --every=0"] {
            assert!(s.run(bad).is_err(), "{bad}");
        }
        std::fs::remove_dir_all(dir).expect("cleaned up");
    }

    #[test]
    fn a_shrunk_picture_keeps_a_thin_line() {
        // One white column in eight, shrunk to a quarter: it is a quarter bright.
        let mut p = Pixels::new(8, 4).expect("pixels");
        p.fill([0, 0, 0, 255]);
        for y in 0..4 {
            let at = usize::try_from(y * 8 + 5).expect("in range") * 4;
            p.data_mut()[at..at + 3].fill(255);
        }
        let s = shrunk(&p, 2, 1).expect("shrunk");
        assert_eq!(s.pixel(0, 0), Some([0, 0, 0, 255]));
        assert_eq!(s.pixel(1, 0), Some([63, 63, 63, 255]));
    }
}
