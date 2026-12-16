//! LIST-WINDOW-ROWS (#1154, D455): a window bounded in rows chooses them
//! from geometry alone. The referee is a model of its own: prefix sums over
//! the heights the test set, D455's rules 1-3 applied to them, never
//! `ExtentTree`, `compute_at` or the selection. It reads the frame the
//! scenario drew (the rows mounted, where they lie) and the pixels the GPU
//! read back (every visible row at least one device pixel tall painted).
//! Every reviewer repro of r1 is a test here; the generator runs the shapes
//! and operations of the r2 brief at 1x, 1.5x and 2x and across switches.
#![expect(clippy::arithmetic_side_effects, reason = "test geometry in pixels and row counts")]

use super::*;
use crate::Color;
use crate::compositor::input_log::Told;
use crate::list::virtual_list::{BROKEN, Broken, units};
use crate::list::{Edge, Hold, Stick};

const WHITE: [u8; 4] = [255; 4];
const WIDTH: u32 = 100;
const P_ROWS: usize = 256;

/// A row of the data: its key and its height in pixels.
type Data = Rc<Vec<(u64, f32)>>;

/// A shape: runs of rows, `(count, height)`.
fn rows_of(shape: &[(u64, f32)]) -> Vec<(u64, f32)> {
    let mut out = Vec::new();
    for &(n, h) in shape {
        for _ in 0..n {
            let key = u64::try_from(out.len()).unwrap();
            out.push((key, h));
        }
    }
    out
}

fn units_of(px: f32) -> u64 {
    // As heights are kept: the nearest 1/64 px.
    crate::convert::f64_to_u64((f64::from(px.max(0.0)) * 64.0).round())
}

struct Fixture {
    scene: Scenario,
    list: ListState,
    data: Signal<Data>,
    vp: f32,
    scale: f32,
    next_key: u64,
}

impl Fixture {
    fn new(shape: &[(u64, f32)], vp: u32, prefetch: Option<f32>, scale: f32) -> Self {
        Self::coloured(shape, vp, prefetch, scale, Rc::new(|_| Color::BLACK))
    }

    fn coloured(
        shape: &[(u64, f32)],
        vp: u32,
        prefetch: Option<f32>,
        scale: f32,
        colour: Rc<dyn Fn(u64) -> Color>,
    ) -> Self {
        let rows = rows_of(shape);
        let list = ListState::new(24.0);
        if let Some(px) = prefetch {
            list.set_prefetch(px);
        }
        let n = u64::try_from(rows.len()).unwrap();
        list.sync_len(n);
        // The heights as the application knows them: measured.
        list.write(|s| {
            for (i, &(_, h)) in rows.iter().enumerate() {
                super::super::super::measure_row(s, u64::try_from(i).unwrap(), units(h));
            }
        });
        let next_key = n;
        let data = Signal::new(Rc::new(rows));
        let height = u32_to_f32(vp);
        let scene = Scenario::measuring(
            move || {
                div().background(Color::WHITE).child(
                    virtual_each(
                        &list,
                        move || u64::try_from(data.with(|d| d.len())).unwrap(),
                        move |i| data.with(|d| d.get(usize::try_from(i).unwrap()).map_or(u64::MAX, |r| r.0)),
                        move |row| {
                            let key = row.key();
                            let colour = Rc::clone(&colour);
                            div()
                                .height(move || {
                                    data.with(|d| d.get(usize::try_from(row.index()).unwrap()).map_or(0.0, |r| r.1))
                                })
                                .background(colour(key))
                        },
                    )
                    .height(height),
                )
            },
            WIDTH,
            vp,
            scale,
        )
        .unwrap();
        let mut f = Self {
            scene,
            list,
            data,
            vp: height,
            scale,
            next_key,
        };
        f.scene.settle().unwrap();
        f
    }

    fn len(&self) -> usize {
        self.data.with_untracked(|d| d.len())
    }

    fn heights(&self) -> Vec<f32> {
        self.data.with_untracked(|d| d.iter().map(|r| r.1).collect())
    }

    /// The model's tops, in units: a plain prefix sum.
    fn tops(&self) -> Vec<u64> {
        let mut y = 0;
        self.heights()
            .into_iter()
            .map(|h| {
                let top = y;
                y += units_of(h);
                top
            })
            .collect()
    }

    fn extent(&self) -> u64 {
        self.heights().into_iter().map(units_of).sum()
    }

    fn top(&self) -> u64 {
        units_of(crate::convert::f64_to_f32(self.list.view_top()))
    }

    /// Switch the window to `scale`, its logical size kept.
    fn rescale(&mut self, scale: f32) {
        let physical = |px: f32| crate::text::physical(px, scale);
        let told = Told::Resized {
            size: (physical(u32_to_f32(WIDTH)), physical(self.vp)),
            scale,
        };
        self.scene.told(&told).unwrap();
        self.scale = scale;
        self.scene.frame("rescale").unwrap();
        self.scene.settle().unwrap();
    }

    /// Change row `i`'s height: the data says it, and a row not built is
    /// told its height as its application measures it (the list cannot).
    fn set_height(&mut self, i: usize, h: f32) {
        let mut rows = self.data.get_untracked().as_ref().clone();
        rows[i].1 = h;
        self.scene.act("set a row's height", || self.data.set(Rc::new(rows)));
        self.list.write(|s| {
            super::super::super::measure_row(s, u64::try_from(i).unwrap(), units(h));
        });
        self.scene.settle().unwrap();
    }

    /// Insert `n` rows of height `h` at `at`, through the list's splice.
    fn insert(&mut self, at: usize, n: usize, h: f32) {
        let mut rows = self.data.get_untracked().as_ref().clone();
        for k in 0..n {
            rows.insert(at + k, (self.next_key, h));
            self.next_key += 1;
        }
        let list = self.list;
        let data = self.data;
        self.scene.act("insert rows", || {
            data.set(Rc::new(rows));
            list.splice(u64::try_from(at).unwrap(), 0, u64::try_from(n).unwrap());
        });
        // D455 6: a row the source added is an estimate until measured.
        let row = u64::try_from(at).unwrap();
        assert_eq!(
            self.list.peek(|s| s.extents.is_measured(row)),
            Some(false),
            "an inserted row starts unmeasured"
        );
        self.list.write(|s| {
            for k in 0..n {
                super::super::super::measure_row(s, u64::try_from(at + k).unwrap(), units(h));
            }
        });
        self.scene.settle().unwrap();
    }

    /// The window's children as the frame holds them: each data row and
    /// where its top lies from the viewport's top, in pixels.
    fn mounted(&self) -> Vec<(usize, f32, f32)> {
        let frame = self.scene.last();
        let (viewport, node) = frame
            .entries()
            .find(|(_, n)| n.name == Some("virtual-list-viewport"))
            .unwrap();
        let inset = node.content_box(OUTSIDE).y - node.bounds(OUTSIDE).y;
        let top = node.scroll(OUTSIDE).unwrap().offset.1 + inset;
        let index: Map<u64, usize> = self
            .data
            .with_untracked(|d| d.iter().enumerate().map(|(i, r)| (r.0, i)).collect());
        frame
            .children(viewport)
            .filter_map(|(_, row)| {
                let i = *index.get(&row.seg.element_key()?)?;
                let b = row.bounds(OUTSIDE);
                Some((i, b.y - node.bounds(OUTSIDE).y - top, b.height))
            })
            .collect()
    }

    /// The rows of the window built: mounted and not pinned.
    fn built(&self) -> Vec<usize> {
        let pinned: Vec<u64> = self.list.pinned();
        let mut rows: Vec<usize> = self
            .mounted()
            .into_iter()
            .map(|(i, _, _)| i)
            .filter(|&i| !pinned.contains(&u64::try_from(i).unwrap()))
            .collect();
        rows.sort_unstable();
        rows
    }

    /// Judge the frame against the model (D455 1-5, 11).
    #[track_caller]
    fn check(&mut self, cause: &str) {
        let tops = self.tops();
        let hs: Vec<u64> = self.heights().into_iter().map(units_of).collect();
        let n = hs.len();
        let t = self.top();
        let vp = units_of(self.vp);
        let end = t + vp;
        let scale = f64::from(self.scale);
        let budget = crate::convert::f64_to_u64(f64::from((self.vp * self.scale).ceil())) + 1;
        let tall = |i: usize| crate::convert::u64_to_f64(hs[i]) * scale >= 64.0;
        let visible = |i: usize| tops[i] < end && (tops[i] + hs[i] > t || (hs[i] == 0 && tops[i] >= t));
        let first = (0..n).find(|&i| visible(i) || tops[i] >= end).unwrap_or(n);
        // D457 1, one edge rule: the viewport's rows run past the rows it
        // shows over the zero-height rows at its bottom edge and the row
        // starting there, as the pixel planner reaches them.
        let mut last = (first..n).find(|&i| !visible(i)).unwrap_or(n);
        while last < n && tops[last] == end && hs[last] == 0 {
            last += 1;
        }
        if last < n && tops[last] == end {
            last += 1;
        }
        // D459: a row starting on the bottom edge shows nothing and spends
        // no V; the planner's edge rows, `edge..last`, head the side below.
        let edge = (first..last).find(|&i| tops[i] >= end).unwrap_or(last);
        // Rule 2: every tall row the viewport shows, then the others from
        // the top until V.
        let shows = |i: usize| tall(i) && tops[i] < end;
        let talls = (first..edge).filter(|&i| shows(i)).count();
        let mut spare = usize::try_from(budget).unwrap().saturating_sub(talls);
        let mut chosen = Vec::new();
        for i in first..edge {
            if shows(i) {
                chosen.push(i);
            } else if spare > 0 {
                spare -= 1;
                chosen.push(i);
            }
        }
        let stick_row = self.list.peek(|s| match s.stick {
            Stick::Row { row, .. } => Some(usize::try_from(row).unwrap()),
            Stick::Free | Stick::End => None,
        });
        let forced = stick_row.flatten();
        let built = self.built();
        let what = format!(
            "{cause}: top {} px, scale {}, viewport rows {first}..{last} (edge {edge}), built {:?}",
            crate::convert::u64_to_f64(t) / 64.0,
            self.scale,
            ranges(&built)
        );
        let in_view: Vec<usize> = built.iter().copied().filter(|&i| (first..edge).contains(&i)).collect();
        let mut want = chosen.clone();
        if let Some(r) = forced.filter(|r| (first..edge).contains(r)) {
            want.push(r);
            want.sort_unstable();
            want.dedup();
        }
        assert_eq!(ranges(&in_view), ranges(&want), "visible rows, {what}");
        // Rule 3: each side the rows nearest the viewport, at most P_ROWS
        // whether built before or not (D457 2); none above at a margin of 0,
        // and below exactly the edge rows (D459).
        let (margin_above, margin_below) = self.margins();
        let above: Vec<usize> = built
            .iter()
            .copied()
            .filter(|&i| i < first && Some(i) != forced)
            .collect();
        let below: Vec<usize> = built
            .iter()
            .copied()
            .filter(|&i| i >= edge && Some(i) != forced)
            .collect();
        assert!(
            above.len() <= P_ROWS && below.len() <= P_ROWS,
            "margin allowance, {what}"
        );
        assert!(
            above.iter().copied().eq(first - above.len()..first),
            "rows above are the nearest, {what}"
        );
        assert!(
            below.iter().copied().eq(edge..edge + below.len()),
            "rows below are the nearest, {what}"
        );
        if margin_above == 0.0 {
            assert!(above.is_empty(), "no margin above builds nothing, {what}");
        }
        if margin_below == 0.0 {
            assert!(
                below.iter().copied().eq(edge..last.min(edge + P_ROWS)),
                "no margin below builds the edge rows alone, {what}"
            );
        } else {
            let band = (edge..n)
                .take_while(|&i| tops[i] < end + units_of(margin_below / 2.0))
                .count();
            assert!(below.len() >= band.min(P_ROWS), "the margin below is built, {what}");
        }
        if margin_above > 0.0 {
            let band = (0..first)
                .rev()
                .take_while(|&i| tops[i] + hs[i] > t.saturating_sub(units_of(margin_above / 2.0)))
                .count();
            assert!(above.len() >= band.min(P_ROWS), "the margin above is built, {what}");
        }
        // D455 5: a held anchor at least a device pixel tall is in view, or
        // ends at the top (the first row at the top, none tall in view).
        if let Some(a) = self
            .list
            .peek(|s| s.position.request().is_none().then(|| s.position.anchor()))
            .flatten()
        {
            let r = usize::try_from(a.row).unwrap();
            if r < n && tall(r) {
                assert!(
                    visible(r) || tops[r] + hs[r] == t,
                    "anchor row {r} (offset {}) is out of view, {what}",
                    a.offset
                );
            }
        }
        // Placement: every built row at its own offset from the top.
        for (i, y, h) in self.mounted() {
            if !built.contains(&i) {
                continue;
            }
            let model = (crate::convert::u64_to_f64(tops[i]) - crate::convert::u64_to_f64(t)) / 64.0;
            assert!(
                (f64::from(y) - model).abs() <= 0.02,
                "row {i} at {y}, the model puts it at {model}, {what}"
            );
            assert!((units_of(h)).abs_diff(hs[i]) <= 1, "row {i} is {h} px tall, {what}");
        }
        self.check_pixels(&chosen, &tops, &hs, t, &what);
    }

    /// D455 11: every visible row at least one device pixel tall is painted.
    fn check_pixels(&mut self, rows: &[usize], tops: &[u64], hs: &[u64], t: u64, what: &str) {
        let shot = self.scene.shot(false).unwrap();
        let scale = f64::from(self.scale);
        let vp = f64::from(self.vp);
        for &i in rows {
            if crate::convert::u64_to_f64(hs[i]) * scale < 64.0 {
                continue;
            }
            let y0 = ((crate::convert::u64_to_f64(tops[i]) - crate::convert::u64_to_f64(t)) / 64.0).max(0.0);
            let y1 = ((crate::convert::u64_to_f64(tops[i] + hs[i]) - crate::convert::u64_to_f64(t)) / 64.0).min(vp);
            // A sliver under a device pixel can blend with the next row.
            if (y1 - y0) * scale < 1.0 {
                continue;
            }
            let device = |v: f64| crate::convert::f32_to_u32(crate::convert::f64_to_f32(v.floor()));
            let y = device((y0 + y1) / 2.0 * scale);
            let x = device(f64::from(WIDTH) / 2.0 * scale);
            assert_ne!(shot.pixel(x, y), Some(WHITE), "row {i} not painted at y {y}, {what}");
        }
    }

    /// The prefetch margin on each side, pixels (no compositor reach here).
    fn margins(&self) -> (f32, f32) {
        let m = self.list.peek(|s| s.prefetch.unwrap_or(s.viewport.1)).unwrap_or(0.0);
        (m, m)
    }
}

fn u32_to_f32(n: u32) -> f32 {
    crate::convert::u32_to_f32(n)
}

/// Rows as runs, for messages.
fn ranges(rows: &[usize]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for &r in rows {
        match out.last_mut() {
            Some(last) if last.end == r => last.end = r + 1,
            _ => out.push(r..r + 1),
        }
    }
    out
}

/// Claude r1: 4,000 rows of 24 px, rows 40..3039 at 0 px, 400 px viewport.
const CLAUDE: &[(u64, f32)] = &[(40, 24.0), (3000, 0.0), (960, 24.0)];

#[test]
fn row_budget_jump_lands_its_row_at_the_top() {
    let mut f = Fixture::new(CLAUDE, 400, None, 1.0);
    f.check("open");
    let list = f.list;
    f.scene.act("scroll to row 30", || list.scroll_to_row(30));
    f.scene.settle().unwrap();
    // Was top 560 with row 30 at y=160.
    assert_eq!(f.list.view_top(), 720.0);
    f.check("row 30");
}

#[test]
fn row_budget_every_wheel_step_moves_the_view() {
    let mut f = Fixture::new(CLAUDE, 400, None, 1.0);
    let list = f.list;
    f.scene.act("scroll to row 30", || list.scroll_to_row(30));
    f.scene.settle().unwrap();
    f.scene.hover(50.0, 200.0);
    for step in 1..=10 {
        f.scene.wheel(24.0);
        f.scene.settle().unwrap();
        // Was frozen at 560 for ten steps, then a 424 px jump.
        assert_eq!(f.list.view_top(), 720.0 + 24.0 * f64::from(step), "step {step}");
        f.check("wheel");
    }
}

#[test]
fn row_budget_rows_past_a_long_zero_run_are_painted() {
    let mut f = Fixture::new(CLAUDE, 400, None, 1.0);
    f.scene.check_cold(true);
    let list = f.list;
    f.scene.act("jump into the zero run", || list.scroll_to_row(3040));
    f.scene.settle().unwrap();
    assert_eq!(f.list.view_top(), 960.0);
    // Was 47 of 50 sampled pixels unpainted: rows 3040..3056 not built.
    f.check("top 960");
}

/// Generator seed 4: rows past V at the viewport's bottom, none built below
/// them. Their gap reaches the visible end, so the room held below the rows
/// is built and the scroll reaches the row (was clamped to the rows built:
/// top 0 while the list chose rows for top 11).
#[test]
fn stick_row_past_unbuilt_zero_rows_reaches_its_top() {
    let mut f = Fixture::new(&[(1, 8.0), (64, 0.0), (1, 3.0), (56, 0.0)], 25, None, 1.5);
    f.scene.check_cold(true);
    let list = f.list;
    f.scene.act("stick", || {
        list.set_stick(Stick::Row {
            row: 103,
            key: None,
            edge: Edge::Start,
            margin: 0.0,
            hold: Hold::WhileGrowing,
            then_end: false,
        });
    });
    f.scene.settle().unwrap();
    assert_eq!(f.list.view_top(), 11.0);
    f.check("stick");
}

/// Half-pixel rows: at 1x below a device pixel, at 2x one.
const HALF: &[(u64, f32)] = &[(30, 24.0), (1_500, 0.5), (30, 24.0)];

#[test]
fn row_budget_sub_pixel_rows_leave_a_gap_of_their_height() {
    let mut f = Fixture::new(HALF, 100, None, 1.0);
    let list = f.list;
    // 200 half-pixel rows fill the viewport; 101 are built, and the rows
    // below the margin's start lie 49.5 px further down.
    f.scene.act("into the half-pixel rows", || list.scroll_to_row(30));
    f.scene.settle().unwrap();
    assert_eq!(f.list.view_top(), 720.0);
    f.check("top 720");
    // The run ends half-way down: the tall rows after it are placed below
    // a 1 px gap and painted.
    f.scene.act("to the run's end", || list.scroll_to_row(1_430));
    f.scene.settle().unwrap();
    assert_eq!(f.list.view_top(), 1_420.0);
    f.check("top 1420");
}

/// Claude r1: an 8 px head, 120 zero rows, a 500 px tail, a 25 px viewport.
const HEAD: &[(u64, f32)] = &[(1, 8.0), (120, 0.0), (1, 500.0)];

#[test]
fn row_budget_reveal_of_a_row_in_view_keeps_the_top() {
    let mut f = Fixture::new(HEAD, 25, Some(0.0), 1.0);
    f.check("open");
    let list = f.list;
    f.scene.act("reveal row 118", || list.scroll_into_view(118));
    f.scene.settle().unwrap();
    // Row 118 lies at y=8, in view: was moved to 8 with the tail white.
    assert_eq!(f.list.view_top(), 0.0);
    f.check("reveal");
}

#[cfg(debug_assertions)]
fn raised(list: ListState) -> bool {
    list.peek(|s| s.row_budget.raised).unwrap_or(false)
}

#[cfg(debug_assertions)]
#[test]
fn row_budget_fault_only_when_a_row_is_left_unbuilt() {
    // 3 px rows in a 1,000 px viewport, 24 px rows in a 7,000 px one: the
    // margins are cut at 256 rows, no row below a device pixel is left.
    let mut f = Fixture::new(&[(2_000, 3.0)], 1_000, None, 1.0);
    f.check("3 px");
    assert!(!raised(f.list));
    let g = Fixture::new(&[(1_000, 24.0)], 7_000, None, 1.0);
    assert!(!raised(g.list));
    // The 3 px list collapses: its viewport holds 2,000 empty rows.
    let rows: Vec<(u64, f32)> = (0..2_000).map(|k| (k, 0.0)).collect();
    let data = f.data;
    f.scene.act("collapse", || data.set(Rc::new(rows)));
    f.list.write(|s| {
        for i in 0..2_000 {
            super::super::super::measure_row(s, i, 0);
        }
    });
    f.scene.settle().unwrap();
    f.check("collapsed");
    assert!(raised(f.list), "a fault once rows are left unbuilt");
}

/// Codex r1: a 24 px first row, 1,024 zero rows, a last row, 24 px viewport.
fn tail_fixture(last: f32, prefetch: f32) -> Fixture {
    Fixture::coloured(
        &[(1, 24.0), (1_024, 0.0), (1, last)],
        24,
        Some(prefetch),
        1.0,
        Rc::new(|key| if key == 0 { Color::hex(0x00_80_ff) } else { Color::BLACK }),
    )
}

#[test]
fn end_command_shows_the_positive_tail_after_zero_run() {
    let mut f = tail_fixture(24.0, 0.0);
    let list = f.list;
    f.scene.act("end", || list.scroll_to_end());
    f.scene.settle().unwrap();
    assert!(f.list.is_at_end());
    assert_eq!(f.list.view_top(), 24.0);
    // Was white: rows 1..26 built, the black last row not.
    assert_eq!(f.scene.shot(false).unwrap().pixel(50, 12), Some([0, 0, 0, 255]));
    f.check("end");
}

#[test]
fn following_tail_growth_shows_the_new_positive_row() {
    let mut f = tail_fixture(0.0, 0.0);
    let list = f.list;
    f.scene.act("follow the end", || {
        list.follow_tail(true);
        list.scroll_to_end();
    });
    f.scene.settle().unwrap();
    f.set_height(1_025, 24.0);
    assert!(f.list.follows_tail() && f.list.is_at_end());
    assert_eq!(f.scene.shot(false).unwrap().pixel(50, 12), Some([0, 0, 0, 255]));
    f.check("grown");
}

#[test]
fn index_reveal_survives_a_resting_frame() {
    let mut f = tail_fixture(200.0, 24.0);
    f.scene.check_cold(true);
    let list = f.list;
    // Row 800 lies at y=24, on the viewport's bottom edge.
    f.scene.act("reveal row 800", || list.scroll_into_view(800));
    f.scene.settle().unwrap();
    for _ in 0..3 {
        f.scene.frame("rest").unwrap();
        // Was moved to 24 with 776..1026 mounted, and a cold mismatch.
        assert_eq!(f.list.view_top(), 0.0);
        f.check("rest");
    }
}

/// Codex r1 #1154: a 401 px row, 1,024 zero rows, a 500 px row.
const PROBE: &[(u64, f32)] = &[(1, 401.0), (1_024, 0.0), (1, 500.0)];

#[test]
fn zero_prefetch_1154_starts_with_only_the_visible_row() {
    let mut f = Fixture::new(PROBE, 400, Some(0.0), 1.0);
    // Was 257 mounted rows.
    assert_eq!(f.built(), [0]);
    f.check("open");
}

#[test]
fn zero_prefetch_1154_releases_prefetched_zero_rows() {
    let mut f = Fixture::new(PROBE, 400, Some(400.0), 1.0);
    f.check("prefetch 400");
    assert_eq!(f.built().len(), 257);
    let list = f.list;
    f.scene.act("no prefetch", || list.set_prefetch(0.0));
    f.scene.settle().unwrap();
    assert_eq!(f.built(), [0]);
    f.check("prefetch 0");
}

#[test]
fn scale_change_recomputes_the_visible_slice() {
    let mut f = Fixture::new(&[(1_026, 0.0)], 24, Some(0.0), 2.0);
    assert_eq!(f.built().len(), 49);
    f.check("2x");
    f.rescale(1.0);
    // Was 49 against a budget of 25.
    assert_eq!(f.built().len(), 25);
    f.check("1x");
    f.rescale(2.0);
    assert_eq!(f.built().len(), 49);
    f.check("2x again");
}

/// The shapes of the generator: a zero run longer than V with rows on both
/// sides; head and tail; a sub-pixel run (1 device px at 2x); the head
/// fixture.
const SHAPES: &[(&[(u64, f32)], u32)] = &[
    (CLAUDE, 400),
    (PROBE, 400),
    (HEAD, 25),
    (HALF, 100),
    (&[(1, 24.0), (1_024, 0.0), (1, 24.0)], 24),
];

const SCALES: [f32; 3] = [1.0, 1.5, 2.0];

fn generated(seed: u64) {
    let mut rng = crate::testing::Rng::new(seed);
    let (shape, vp) = SHAPES[rng.index(SHAPES.len())];
    let scale = SCALES[rng.index(SCALES.len())];
    let prefetch = rng.chance(0.5).then_some(0.0);
    let mut f = Fixture::new(shape, vp, prefetch, scale);
    f.check(&format!("seed {seed} open"));
    let list = f.list;
    for step in 0..12 {
        let n = f.len();
        let row = rng.index(n);
        let cause = match rng.below(11) {
            0 => {
                f.scene
                    .act("scroll_to_row", || list.scroll_to_row(u64::try_from(row).unwrap()));
                f.scene.settle().unwrap();
                let tops = f.tops();
                let room = f.extent().saturating_sub(units_of(f.vp));
                assert_eq!(f.top(), tops[row].min(room), "seed {seed}: row {row} lands at the top");
                "scroll_to_row"
            }
            1 => {
                // Index-only reveal at the exact bottom edge where it exists.
                let tops = f.tops();
                let end = f.top() + units_of(f.vp);
                let edge = (0..n).find(|&i| tops[i] == end).unwrap_or(row);
                let before = f.top();
                f.scene.act("scroll_into_view", || {
                    list.scroll_into_view(u64::try_from(edge).unwrap())
                });
                f.scene.settle().unwrap();
                let h = units_of(f.heights()[edge]);
                // A top held past the rows' end by a Stick::Row is let go.
                let natural = before <= f.extent().saturating_sub(units_of(f.vp));
                if natural && tops[edge] >= before && tops[edge] + h <= before + units_of(f.vp) {
                    assert_eq!(f.top(), before, "seed {seed}: row {edge} in view keeps the top");
                }
                "scroll_into_view"
            }
            2 => {
                f.scene.act("scroll_to", || {
                    list.scroll_to(Anchor::default().row(u64::try_from(row).unwrap()));
                });
                f.scene.settle().unwrap();
                "scroll_to"
            }
            3 => {
                f.scene.hover(50.0, f.vp / 2.0);
                let before = f.top();
                let dy = [24.0, -24.0, 7.0][rng.index(3)];
                f.scene.wheel(dy);
                f.scene.settle().unwrap();
                // Room held below the rows (a Stick::Row) can keep the top
                // past the rows' own end; a wheel never moves it further.
                let room = f.extent().saturating_sub(units_of(f.vp)).max(before);
                let want = before
                    .saturating_add_signed(crate::convert::f64_to_i64(f64::from(dy) * 64.0))
                    .min(room);
                assert_eq!(f.top(), want, "seed {seed}: a wheel step moves the view");
                "wheel"
            }
            4 => {
                f.scene.act("end", || list.scroll_to_end());
                f.scene.settle().unwrap();
                assert!(list.is_at_end(), "seed {seed}: end");
                "end"
            }
            5 => {
                f.scene.act("follow the end", || {
                    list.follow_tail(true);
                    list.scroll_to_end();
                });
                f.scene.settle().unwrap();
                let last = n - 1;
                let h = f.heights()[last];
                f.set_height(last, if h == 0.0 { 24.0 } else { 0.0 });
                assert!(list.is_at_end(), "seed {seed}: a followed end stays at the end");
                "follow-end growth"
            }
            6 => {
                // Into the rows a gap (or the zero run) holds.
                let at = (0..n)
                    .find(|&i| f.heights()[i] < 1.0)
                    .map_or(row, |z| z + rng.index(n - z).min(64));
                let h = [0.0, 24.0, 0.5][rng.index(3)];
                f.insert(at, 1 + rng.index(3), h);
                "insert"
            }
            7 => {
                let at = (0..n)
                    .find(|&i| f.heights()[i] < 1.0)
                    .map_or(row, |z| z + rng.index(n - z).min(64));
                f.set_height(at, [0.0, 24.0, 3.0][rng.index(3)]);
                "edit"
            }
            8 => {
                f.scene.act("stick to a row", || {
                    list.set_stick(Stick::Row {
                        row: u64::try_from(row).unwrap(),
                        key: None,
                        edge: Edge::Start,
                        margin: 0.0,
                        hold: Hold::WhileGrowing,
                        then_end: false,
                    });
                });
                f.scene.settle().unwrap();
                "Stick::Row"
            }
            9 => {
                f.scene
                    .act("pin a row", || list.set_active(Some(u64::try_from(row).unwrap())));
                f.scene.settle().unwrap();
                let mounted: Vec<usize> = f.mounted().into_iter().map(|(i, _, _)| i).collect();
                assert!(mounted.contains(&row), "seed {seed}: the active row {row} is built");
                "pin"
            }
            _ => {
                let next = SCALES[rng.index(SCALES.len())];
                f.rescale(next);
                "scale switch"
            }
        };
        f.check(&format!("seed {seed} step {step} {cause}"));
    }
}

#[test]
fn class64_seeded_zero_runs_choose_rows_from_geometry() {
    crate::testing::run_seeded(12, &[], generated);
}

/// Each broken selection is caught by a repro above.
fn caught(variant: Broken, repro: fn()) {
    BROKEN.set(Some(variant));
    let result = std::panic::catch_unwind(repro);
    BROKEN.set(None);
    assert!(result.is_err(), "{variant:?} was not caught");
}

#[test]
fn class64_broken_contiguous_cut_is_caught() {
    caught(Broken::ContiguousCut, row_budget_rows_past_a_long_zero_run_are_painted);
}

#[test]
fn class64_broken_choice_from_the_anchor_is_caught() {
    caught(Broken::FromAnchor, row_budget_every_wheel_step_moves_the_view);
}

#[test]
fn class64_broken_zero_margin_is_caught() {
    caught(
        Broken::ZeroMarginBuilds,
        zero_prefetch_1154_starts_with_only_the_visible_row,
    );
}

#[test]
fn class64_broken_cached_scale_is_caught() {
    caught(Broken::CachedScale, scale_change_recomputes_the_visible_slice);
}

#[test]
fn class64_broken_top_clamped_to_the_rows_built_is_caught() {
    caught(
        Broken::TopToBuilt,
        row_budget_sub_pixel_rows_leave_a_gap_of_their_height,
    );
}

/// D458: while the row budget binds, a window computation walks at most
/// 16,384 runs and retires at most 1,000,000 instructions (release). 100,000
/// rows alternating 1/64 and 2/64 px (every row its own run, none a device
/// pixel), viewports of 2,160 device px at 2x and 1,080 at 1x, default
/// prefetch: settle, 50 wheel steps of 100 px, a jump to row 60,000 and
/// back. Prints the max and median; plain and with `GUI_COLD_CHECK=1`.
#[test]
fn d458_visible_walk_stays_in_budget() {
    use crate::list::virtual_list::walk_probe;
    let shape: Vec<(u64, f32)> = (0..100_000)
        .map(|i| (1, if i % 2 == 0 { 1.0 / 64.0 } else { 2.0 / 64.0 }))
        .collect();
    for scale in [2.0, 1.0] {
        let mut f = Fixture::new(&shape, 1_080, None, scale);
        let list = f.list;
        walk_probe::start();
        f.scene.frame("settle").unwrap();
        f.scene.settle().unwrap();
        f.scene.hover(50.0, 540.0);
        for _ in 0..50 {
            f.scene.wheel(100.0);
            f.scene.settle().unwrap();
        }
        f.scene.act("jump", || list.scroll_to_row(60_000));
        f.scene.settle().unwrap();
        f.scene.act("back", || list.scroll_to_row(0));
        f.scene.settle().unwrap();
        let samples = walk_probe::take();
        let bound: Vec<_> = samples.iter().filter(|s| s.3).collect();
        let stat = |mut v: Vec<u64>| {
            v.sort_unstable();
            (v.last().copied().unwrap_or(0), v.get(v.len() / 2).copied().unwrap_or(0))
        };
        let (runs_max, runs_median) = stat(bound.iter().map(|s| s.0).collect());
        let (entries_max, entries_median) = stat(bound.iter().map(|s| s.1).collect());
        let instr: Vec<u64> = bound.iter().filter_map(|s| s.2).collect();
        let counted = instr.len();
        let (instr_max, instr_median) = stat(instr);
        eprintln!(
            "LIST-WALK scale {scale} cold {}: {} computations, {} bound; runs max {runs_max} median {runs_median}; \
             tree entries max {entries_max} median {entries_median}; \
             instructions ({counted} counted, {}) max {instr_max} median {instr_median}",
            crate::app::cold_check_asked(),
            samples.len(),
            bound.len(),
            if cfg!(debug_assertions) { "debug" } else { "release" },
        );
        assert!(!bound.is_empty(), "the budget binds in the probe");
        assert!(runs_max <= 16_384, "D458: {runs_max} runs in one window computation");
        // #1161: D458's limit counts ExtentTree entries, which a walk
        // through the tree visits whatever WALK counts.
        assert!(
            entries_max <= 16_384,
            "D458: {entries_max} tree entries in one window computation"
        );
        if !cfg!(debug_assertions) && counted > 0 {
            assert!(
                instr_max <= 1_000_000,
                "D458: {instr_max} instructions in one window computation"
            );
        }
    }
}

/// D457 NIT: an ordinary list, whose planned window already fits V and the
/// margin allowance, chooses its rows with no viewport seek; a list whose
/// window does not fit still makes them.
#[test]
fn an_ordinary_list_chooses_its_rows_without_a_seek() {
    use crate::list::virtual_list::SEEKS;
    let mut f = Fixture::new(&[(10_000, 24.0)], 400, None, 1.0);
    f.scene.hover(50.0, 200.0);
    let before = SEEKS.with(std::cell::Cell::get);
    for _ in 0..10 {
        f.scene.wheel(100.0);
        f.scene.settle().unwrap();
    }
    let list = f.list;
    f.scene.act("jump", || list.scroll_to_row(5_000));
    f.scene.settle().unwrap();
    let seeks = SEEKS.with(std::cell::Cell::get) - before;
    eprintln!("LIST-SEEKS ordinary 10 wheel steps and a jump: {seeks}");
    assert_eq!(seeks, 0, "seeks on an ordinary list");
    f.check("ordinary");
    // 3 px rows: the planned window holds more than the margin allowance.
    let mut g = Fixture::new(&[(10_000, 3.0)], 400, None, 1.0);
    let before = SEEKS.with(std::cell::Cell::get);
    let list = g.list;
    g.scene.act("jump", || list.scroll_to_row(5_000));
    g.scene.settle().unwrap();
    assert!(
        SEEKS.with(std::cell::Cell::get) > before,
        "a window past the allowance is cut by geometry"
    );
    g.check("dense");
}

/// D457 2: the generator, not a hand-picked repro, catches rows kept past
/// the allowance because they were built before.
#[test]
fn class64_broken_kept_rows_are_caught_by_the_generator() {
    caught(Broken::KeptRows, || {
        for seed in 0..12 {
            generated(seed);
        }
    });
}

/// D459 (amends D457 1): zero-height rows and a 24 px row start on the
/// viewport's bottom edge, then one zero row more, past the count V would
/// allow. Rows on the edge show nothing and spend no V; they head the side
/// below, so the 24 px row a 1 px scroll reveals is built on both sides of
/// the crossing, at a margin of 0 as exactly those rows; cold equal.
#[test]
fn row_budget_crossing_with_a_zero_row_at_the_bottom_edge() {
    for prefetch in [Some(0.0), None] {
        // vp 24: row 0 fills it; 23 zero rows and a 24 px row at y = 24.
        let mut f = Fixture::new(&[(1, 24.0), (23, 0.0), (1, 24.0), (40, 24.0)], 24, prefetch, 1.0);
        f.scene.check_cold(true);
        f.check("under V");
        let under = f.built();
        assert!(under.starts_with(&(0..25).collect::<Vec<_>>()), "{under:?}");
        f.insert(1, 1, 0.0);
        f.check("over V");
        let over = f.built();
        // V = 25 is spent on row 0 alone; the 24 zero rows and the 24 px
        // row 25 on the edge are the first rows of the side below.
        assert!(over.starts_with(&(0..26).collect::<Vec<_>>()), "{over:?}");
        if prefetch == Some(0.0) {
            assert_eq!(over, (0..26).collect::<Vec<_>>(), "the edge rows alone below");
        }
        f.insert(1, 1, 0.0);
        f.check("further over");
    }
}

/// D459: the edge row that spends V, as D457 1 had it, is caught.
#[test]
fn class64_broken_edge_row_spending_v_is_caught() {
    caught(
        Broken::EdgeSpendsV,
        row_budget_crossing_with_a_zero_row_at_the_bottom_edge,
    );
}
