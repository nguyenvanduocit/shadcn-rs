//! What a frame must redraw (ADR-0016): the rectangles that changed,
//! merged while the area a merge wastes stays small, as iced groups its
//! damage (`graphics/src/damage.rs`, 20 000 px²). At capacity merge the
//! pair adding the fewest pixels.

/// A rectangle of physical pixels, `x0, y0` in, `x1, y1` out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

/// How much area a merge may waste before two rectangles stay apart.
const WASTE: i64 = 20_000;
/// The most rectangles a frame redraws.
const MOST: usize = 8;

impl Rect {
    /// The whole pixels `r` (x0, y0, x1, y1) touches.
    pub(crate) fn covering(r: [f32; 4]) -> Option<Self> {
        if !(r[2] > r[0] && r[3] > r[1]) || r.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let v = |x: f32| crate::convert::f32_to_i32(x.clamp(-1e9, 1e9));
        Some(Self {
            x0: v(r[0].floor()),
            y0: v(r[1].floor()),
            x1: v(r[2].ceil()),
            y1: v(r[3].ceil()),
        })
    }

    pub(crate) fn area(&self) -> i64 {
        i64::from(self.x1.saturating_sub(self.x0).max(0))
            .saturating_mul(i64::from(self.y1.saturating_sub(self.y0).max(0)))
    }

    /// It as a target whose corner is at `corner` has it.
    pub(crate) fn within(&self, corner: (i32, i32)) -> Self {
        Self {
            x0: self.x0.saturating_sub(corner.0),
            y0: self.y0.saturating_sub(corner.1),
            x1: self.x1.saturating_sub(corner.0),
            y1: self.y1.saturating_sub(corner.1),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    pub(crate) fn union(&self, o: &Self) -> Self {
        Self {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    pub(crate) fn intersect(&self, o: &Self) -> Self {
        Self {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }
}

/// `rects` grown so that each of `boxes` one of them meets lies whole inside
/// one: what is drawn there reads all of its box.
pub(crate) fn hold(boxes: &[Rect], mut rects: Vec<Rect>, screen: Rect) -> Vec<Rect> {
    // A growing rectangle can reach an earlier dependency. A long
    // chain may use the whole canvas once it spends the scan budget.
    for _ in 0..64 {
        let mut grown = false;
        for b in boxes {
            let meets: Vec<usize> = (0..rects.len())
                .filter(|&j| rects.get(j).is_some_and(|r| !r.intersect(b).is_empty()))
                .collect();
            let held = meets.len() == 1
                && meets
                    .first()
                    .and_then(|&j| rects.get(j))
                    .is_some_and(|r| r.union(b) == *r);
            if meets.is_empty() || held {
                continue;
            }
            let mut joined = *b;
            for &j in meets.iter().rev() {
                joined = joined.union(&rects.remove(j));
            }
            rects.push(joined);
            grown = true;
        }
        if !grown {
            return rects;
        }
    }
    rects.clear();
    rects.push(screen);
    rects
}

/// `damage` inside `bounds`, merged: sorted by distance from the origin, a
/// rectangle joins the one before while the union wastes at most [`WASTE`]
/// pixels. Keep at most [`MOST`]. Merged in the list it is given,
/// which it returns (a frame's damage allocates nothing once it has room).
pub(crate) fn group(mut rects: Vec<Rect>, bounds: Rect) -> Vec<Rect> {
    for r in &mut rects {
        *r = r.intersect(&bounds);
    }
    rects.retain(|r| !r.is_empty());
    let centre = |r: &Rect| {
        let x = i64::from(r.x0).saturating_add(i64::from(r.x1));
        let y = i64::from(r.y0).saturating_add(i64::from(r.y1));
        x.saturating_mul(x).saturating_add(y.saturating_mul(y))
    };
    rects.sort_by_key(centre);
    // The first `kept` are the merged ones so far.
    let mut kept = 0_usize;
    for k in 0..rects.len() {
        let Some(r) = rects.get(k).copied() else { break };
        if let Some(last) = kept.checked_sub(1).and_then(|l| rects.get_mut(l)) {
            let u = last.union(&r);
            let waste = u.area().saturating_sub(last.area()).saturating_sub(r.area());
            if waste <= WASTE {
                *last = u;
                continue;
            }
        }
        if let Some(slot) = rects.get_mut(kept) {
            *slot = r;
        }
        kept = kept.saturating_add(1);
        if kept > MOST
            && let Some(batch) = rects.get_mut(..kept)
        {
            let mut best: Option<(i64, usize, usize, Rect)> = None;
            for (i, a) in batch.iter().enumerate() {
                for (j, b) in batch.iter().enumerate().skip(i.saturating_add(1)) {
                    let union = a.union(b);
                    let waste = union
                        .area()
                        .saturating_sub(a.area())
                        .saturating_sub(b.area())
                        .saturating_add(a.intersect(b).area());
                    if best.is_none_or(|(cost, ..)| waste < cost) {
                        best = Some((waste, i, j, union));
                    }
                }
            }
            if let Some((_, i, j, union)) = best
                && let Some(a) = batch.get_mut(i)
            {
                *a = union;
                kept = kept.saturating_sub(1);
                batch.copy_within(j.saturating_add(1).., j);
            }
        }
    }
    rects.truncate(kept);
    let out = &mut rects;
    // A merge may now overlap a rectangle merged earlier.
    let mut merged = true;
    while merged {
        merged = false;
        'outer: for i in 0..out.len() {
            for j in i.saturating_add(1)..out.len() {
                let (Some(a), Some(b)) = (out.get(i).copied(), out.get(j).copied()) else {
                    continue;
                };
                if a.intersect(&b).area() > 0 {
                    if let Some(x) = out.get_mut(i) {
                        *x = a.union(&b);
                    }
                    out.remove(j);
                    merged = true;
                    break 'outer;
                }
            }
        }
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    #[test]
    fn near_rectangles_merge_and_far_ones_do_not() {
        let screen = r(0, 0, 2000, 2000);
        let near = group(vec![r(0, 0, 100, 100), r(110, 0, 200, 100)], screen);
        assert_eq!(near, vec![r(0, 0, 200, 100)]);
        let far = group(vec![r(0, 0, 100, 100), r(1500, 1500, 1600, 1600)], screen);
        assert_eq!(far.len(), 2);
    }

    #[test]
    fn sparse_damage_stays_bounded_and_none_leave_the_screen() {
        let screen = r(0, 0, 4000, 4000);
        let many: Vec<Rect> = (0..20)
            .map(|i| r(i * 300, i * 300, i * 300 + 10, i * 300 + 10))
            .collect();
        let grouped = group(many.clone(), screen);
        assert!((2..=MOST).contains(&grouped.len()));
        assert!(
            many.iter()
                .map(|a| a.intersect(&screen))
                .filter(|a| !a.is_empty())
                .all(|a| grouped.iter().any(|b| a.intersect(b) == a))
        );
        for (i, a) in grouped.iter().enumerate() {
            assert!(grouped.iter().skip(i + 1).all(|b| a.intersect(b).is_empty()));
        }
        assert_eq!(
            group(vec![r(-50, -50, 10, 10)], r(0, 0, 100, 100)),
            vec![r(0, 0, 10, 10)]
        );
        assert!(group(vec![r(200, 200, 300, 300)], r(0, 0, 100, 100)).is_empty());
    }
}
