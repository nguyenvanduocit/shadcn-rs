//! Reference interpolation from the published declaration. No live sample
//! or playback phase is used. Missing property endpoints are the own value.
use super::{CurvePlay, Curves, Easing, Mix, Moment, Pose, Run};
use crate::style::Transform;

/// Independent implementation of the specified binary64 inversion in
/// docs/research-2026-12-03-gui-motion-text.md. Operation order is observable.
fn ease(easing: Easing, x: f32) -> f32 {
    let Easing::CubicBezier(x1, y1, x2, y2) = easing else {
        return x;
    };
    if x <= 0.0 || x >= 1.0 {
        return x;
    }
    let cubic = |t: f64, p: f32, q: f32| {
        let u = 1.0 - t;
        let first = 3.0 * u * u * t * f64::from(p);
        let second = 3.0 * u * t * t * f64::from(q);
        first + second + t * t * t
    };
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..48 {
        let t = f64::midpoint(lo, hi);
        let abscissa = cubic(t, x1, x2);
        if abscissa == f64::from(x) {
            return crate::convert::f64_to_f32(cubic(t, y1, y2));
        }
        if abscissa < f64::from(x) {
            lo = t;
        } else {
            hi = t;
        }
    }
    crate::convert::f64_to_f32(cubic(f64::midpoint(lo, hi), y1, y2))
}

fn fraction(play: &CurvePlay, now: u64) -> Option<f32> {
    let elapsed = play.start.map_or(f32::INFINITY, |start| {
        crate::clock::span(start, now) - play.animation.delay
    });
    if play
        .start
        .is_some_and(|start| now < crate::clock::shifted(start, play.animation.delay))
    {
        return None;
    }
    let iterations = play.animation.iterations;
    let position = if play.duration <= 0.0 || iterations.is_some_and(|n| elapsed >= play.duration * n) {
        if !play.retained_exit {
            return None;
        }
        let end = iterations?.fract();
        if end == 0.0 { 1.0 } else { end }
    } else if play.hold && iterations.is_none() {
        0.0
    } else {
        (elapsed.max(0.0) / play.duration).fract()
    };
    Some(if play.animation.reverse {
        1.0 - position
    } else {
        position
    })
}

fn run_value<T: Mix>(r: &Run<T>, now: u64) -> T {
    let elapsed = i128::from(now).saturating_sub(r.start);
    if elapsed < 0 || (elapsed == 0 && r.duration > 0.0) {
        return r.from.clone();
    }
    let t = crate::clock::seconds_of(u64::try_from(elapsed).unwrap_or(u64::MAX)) / r.duration;
    if r.duration <= 0.0 || t >= 1.0 {
        r.to.clone()
    } else {
        r.from.mix(&r.to, ease(r.easing, t))
    }
}

/// An inherited colour can change only a descendant's glyph chunk. The
/// provider's own painted box need not have any visible change at all.
pub(super) fn paint_changed(state: &super::NodeState, before: u64, after: u64) -> bool {
    fn changed<T: Mix>(track: &Option<super::Track<T>>, before: u64, after: u64) -> bool {
        track
            .as_ref()
            .and_then(|t| t.run.as_deref())
            .is_some_and(|r| run_value(r, before) != run_value(r, after))
    }
    macro_rules! changes {
        ($($field:ident),+) => {$(changed(&state.$field, before, after))||+};
    }
    changes!(
        background, border, color, shadows, ring, width, height, margin, padding, inset
    )
}

fn property<T: Mix + Copy>(
    own: T,
    run: Option<&Run<T>>,
    play: Option<&CurvePlay>,
    now: u64,
    get: impl Fn(&Pose) -> Option<T>,
) -> T {
    let base = run.map_or(own, |r| run_value(r, now));
    let Some((p, t)) = play.and_then(|p| Some((p, fraction(p, now)?))) else {
        return base;
    };
    let mut left = (0.0, base);
    let mut right = (1.0, base);
    for key in &p.animation.keyframes {
        if let Some(value) = get(&key.pose) {
            if key.at <= t {
                left = (key.at, value);
            }
            if key.at >= t {
                right = (key.at, value);
                break;
            }
        }
    }
    if left.0 == right.0 || left.0 == t {
        return left.1;
    }
    if right.0 == t {
        return right.1;
    }
    left.1.mix(&right.1, ease(p.easing, (t - left.0) / (right.0 - left.0)))
}

/// Lay out the previous UI state with its already-declared runs advanced.
/// No timer, callback, transition restart or live animation sampler participates.
pub(super) fn ui(s: &super::NodeState, style: &mut super::Style, now: u64, hold: bool) -> super::Sampled {
    let play = s.playing.as_ref().and_then(|p| {
        let (duration, easing) = p.animation.timing(style.motion.as_deref()?);
        Some(CurvePlay {
            animation: std::sync::Arc::new((*p.animation).clone()),
            start: p.start,
            retained_exit: p.retained_exit,
            duration,
            easing,
            hold,
        })
    });
    fn run<T>(track: &Option<super::Track<T>>) -> Option<&Run<T>> {
        track.as_ref()?.run.as_deref()
    }
    macro_rules! apply_run {
        ($($field:ident),+) => {$(if let Some(r) = run(&s.$field) {
            style.$field = run_value(r, now);
        })+};
    }
    apply_run!(background, ring, shadows, width, height, margin, padding, inset);
    if let Some(r) = run(&s.border) {
        style.border_color = run_value(r, now);
    }
    if let Some(r) = run(&s.color) {
        style.content.color = Some(run_value(r, now));
    }
    let p = play.as_ref();
    style.opacity = property(style.opacity, run(&s.opacity), p, now, |k| k.opacity);
    if p.is_some_and(|p| p.animation.blurs()) {
        let base = style.effects.filters.blur().unwrap_or(0.0);
        style.effects.filters.set_blur(property(base, None, p, now, |k| k.blur));
    }
    let t = &mut style.transform;
    t.translate[0] = property(t.translate[0], run(&s.translate_x), p, now, |k| k.translate_x);
    t.translate[1] = property(t.translate[1], run(&s.translate_y), p, now, |k| k.translate_y);
    t.toward_anchor = property(t.toward_anchor, None, p, now, |k| k.toward_anchor);
    t.scale = property(t.scale, run(&s.scale), p, now, |k| k.scale);
    if let Some(r) = run(&s.axis_scale[0]) {
        t.scale_x = run_value(r, now);
    }
    if let Some(r) = run(&s.axis_scale[1]) {
        t.scale_y = run_value(r, now);
    }
    t.rotate = property(t.rotate, run(&s.rotate), p, now, |k| k.rotate);
    if let Some(image) = &mut style.effects.background_image {
        let x = &mut image.position[0];
        *x = property(*x, None, p, now, |k| k.background_x.map(super::Calc::fraction));
    }
    if let Some(p) =
        p.filter(|p| fraction(p, now).is_some() && p.animation.keyframes.iter().any(|k| k.pose.height.is_some()))
    {
        let natural = if let super::Length::Px(h) = style.height {
            Some(h)
        } else {
            s.natural
        };
        if let Some(h) = natural.or_else(|| (!p.animation.reads_natural_height()).then_some(0.0)) {
            style.height = super::Length::Px(property(h, None, Some(p), now, |k| {
                k.height.map(|v| match v {
                    super::Extent::Px(v) => v,
                    super::Extent::Natural => h,
                })
            }));
        }
    }
    // A UI paint records still geometry after the last composited record
    // ends. The separate frozen-commit projection retains its old geometry.
    let playing = p.is_some_and(|p| {
        p.start.is_some_and(|start| {
            let elapsed = crate::clock::span(start, now) - p.animation.delay;
            elapsed < 0.0 || (p.duration > 0.0 && p.animation.iterations.is_none_or(|n| elapsed < n * p.duration))
        })
    });
    let transform_track = [run(&s.translate_x), run(&s.translate_y)]
        .into_iter()
        .flatten()
        .any(|r| now < r.end())
        || [run(&s.rotate), run(&s.scale)]
            .into_iter()
            .chain(s.axis_scale.iter().map(run))
            .flatten()
            .any(|r| now < r.end());
    let curves = s
        .curves
        .clone()
        .filter(|_| playing || transform_track || run(&s.opacity).is_some_and(|r| now < r.end()));
    let transform_space = transform_track
        || (playing
            && p.is_some_and(|p| {
                p.animation.keyframes.iter().any(|k| {
                    let v = &k.pose;
                    v.scale.is_some()
                        || v.rotate.is_some()
                        || v.translate_x.is_some()
                        || v.translate_y.is_some()
                        || v.toward_anchor.is_some()
                })
            }));
    super::Sampled {
        translating: transform_space && curves.is_some(),
        curves,
        kept: true,
        measures: false,
    }
}

pub(crate) fn declared(c: &Curves, transform: Transform, now: u64) -> Moment {
    let p = c.playing.as_ref();
    Moment {
        opacity: property(c.own.opacity, c.opacity.as_ref(), p, now, |v| v.opacity),
        blur: c
            .own
            .blur
            .map(|base| crate::style::blur_sigma(property(base, None, p, now, |v| v.blur))),
        transform: Transform {
            translate: [
                property(c.own.translate[0], c.translate_x.as_ref(), p, now, |v| v.translate_x),
                property(c.own.translate[1], c.translate_y.as_ref(), p, now, |v| v.translate_y),
            ],
            toward_anchor: property(c.own.toward_anchor, None, p, now, |v| v.toward_anchor),
            scale: property(c.own.scale, c.scale.as_ref(), p, now, |v| v.scale),
            scale_x: property(c.own.axis_scale[0], c.axis_scale[0].as_ref(), None, now, |_| None),
            scale_y: property(c.own.axis_scale[1], c.axis_scale[1].as_ref(), None, now, |_| None),
            rotate: property(c.own.rotate, c.rotate.as_ref(), p, now, |v| v.rotate),
            ..transform
        },
        slide: c
            .own
            .background_x
            .filter(|_| c.slides())
            .map(|own| property(own, None, p, now, |v| v.background_x)),
    }
}

#[cfg(test)]
mod tests {
    use super::{Easing, ease};

    #[test]
    fn seeded_cubic_progress_matches_playback_bits() {
        let stationary = Easing::CubicBezier(1.0, 0.0, 0.0, 1.0);
        let steep = Easing::CubicBezier(0.9, 0.0, 0.1, 1.0);
        let mut rng = crate::random::Rng::new(352);
        for _ in 0..128 {
            let curve = Easing::CubicBezier(rng.unit(), rng.unit() * 4.0 - 1.5, rng.unit(), rng.unit() * 4.0 - 1.5);
            for x in [0.5, 0.5_f32.next_down(), 0.5_f32.next_up(), rng.unit(), 0.0, 1.0] {
                for easing in [stationary, steep, curve] {
                    assert_eq!(easing.at(x).to_bits(), ease(easing, x).to_bits(), "{easing:?} at {x}");
                }
            }
        }
        assert_eq!(stationary.at(0.5).to_bits(), 0.5_f32.to_bits());
    }
}
