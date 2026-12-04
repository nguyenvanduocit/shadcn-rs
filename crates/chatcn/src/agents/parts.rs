//! What the Agents elements share: the step clock (time since a step started, ticking on whole seconds counted
//! from its start, and how long it took once it stops), a props source read at call time, the letter tile of a
//! source, a polite announcer, and the glyph layer a status swap crossfades in.

use std::rc::Rc;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::prelude::*;
use gui::{Div, ImageSource, Live, Role, Scope, Signal, div, image, text_bound};

use crate::motion;
use crate::theme::ChatcnHandle;

/// An element's props source, read at call time: a handler reads its callback from here, never from a `Computed`
/// over the props (a `Callback` compares equal, so a `Computed` would keep the first handler).
pub(crate) struct Latest<T: 'static>(Signal<gui::value::Value<T>>);

impl<T: 'static> Clone for Latest<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Latest<T> {}

impl<T: Clone + 'static> Latest<T> {
    /// Keep `props`. Make it in the element's setup.
    pub(crate) fn new(props: gui::value::Value<T>) -> Self {
        Self(Signal::new(props))
    }

    /// What the props hold now, untracked.
    pub(crate) fn now<R>(self, f: impl FnOnce(&T) -> R) -> R {
        let v = self.0.with_untracked(Clone::clone);
        gui::untrack(|| f(&crate::read(&v)))
    }
}

/// A step's time on `gui::clock`. `Copy`; read it in bindings.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StepClock {
    /// The clock time it counts from, once it ran.
    start: Signal<Option<Duration>>,
    /// Whole seconds since the start, while it runs.
    seconds: Signal<u64>,
    /// How long it ran, once it stopped.
    took: Signal<Option<Duration>>,
    timer: Signal<Option<TimerId>>,
    scope: Scope,
}

/// Time a step: it runs while `running()` is true, counting from `started_at()` (a clock time) or from when it
/// started running when that is `None`. A tick lands on each whole second after the start, so the counter turns
/// over exactly at 1 s, 2 s, 3 s. Make it in setup; its timer is the instance's.
pub(crate) fn use_step_clock(
    running: impl Fn() -> bool + 'static,
    started_at: impl Fn() -> Option<Duration> + 'static,
) -> StepClock {
    let scope = Scope::new();
    let t = scope.run(|| StepClock {
        start: Signal::new(None),
        seconds: Signal::new(0),
        took: Signal::new(None),
        timer: Signal::new(None),
        scope,
    });
    let source = move || (running(), started_at());
    // The first value runs the action once at mount (a watch calls back for changes only).
    let (on, at) = gui::untrack(&source);
    if on {
        t.begin(at);
    }
    let _watch = gui::watch(source, move |(on, at), _| {
        if *on {
            if !t.ticking() || t.start.get_untracked() != at.map(|a| a.min(clock::current_time())) {
                t.begin(*at);
            }
        } else if t.ticking() {
            t.end();
        }
    });
    t
}

impl StepClock {
    fn alive(self) -> bool {
        self.scope.is_alive() && self.seconds.is_alive()
    }

    fn ticking(self) -> bool {
        self.start.get_untracked().is_some() && self.took.get_untracked().is_none()
    }

    fn begin(self, at: Option<Duration>) {
        if !self.alive() {
            return;
        }
        self.cancel();
        let now = clock::current_time();
        let start = at.map_or(now, |a| a.min(now));
        gui::batch(|| {
            self.start.set(Some(start));
            self.seconds.set(now.saturating_sub(start).as_secs());
            self.took.set(None);
        });
        self.schedule();
    }

    fn end(self) {
        if !self.alive() {
            return;
        }
        self.cancel();
        if let Some(start) = self.start.get_untracked() {
            self.took.set(Some(clock::current_time().saturating_sub(start)));
        }
    }

    fn cancel(self) {
        if let Some(t) = self.timer.get_untracked() {
            clock::cancel(t);
        }
        self.timer.set(None);
    }

    /// The next tick, on the next whole second after the start.
    fn schedule(self) {
        let Some(start) = self.start.get_untracked() else {
            return;
        };
        let since = clock::current_time().saturating_sub(start);
        let next = Duration::from_secs(since.as_secs().saturating_add(1));
        let t = self.scope.run(|| {
            clock::after(next.saturating_sub(since), move || {
                if !self.alive() || !self.ticking() {
                    return;
                }
                if let Some(start) = self.start.get_untracked() {
                    self.seconds.set(clock::current_time().saturating_sub(start).as_secs());
                }
                self.schedule();
            })
        });
        self.timer.set(Some(t));
    }

    /// Whole seconds since the start while it runs (tracked).
    pub(crate) fn seconds(self) -> u64 {
        self.seconds.get()
    }

    /// How long it ran, once it stopped (tracked).
    pub(crate) fn took(self) -> Option<Duration> {
        self.took.get()
    }
}

/// Keep `kept` (per-row state by id: the rows open) to the ids `ids()` reads now (tracked): an id that leaves the
/// data drops out, so a row that comes back under that id starts fresh. Make it in setup.
pub(crate) fn prune_by_id(kept: Signal<Vec<String>>, ids: impl Fn() -> Vec<String> + 'static) {
    gui::watch(ids, move |now, _| {
        if kept.with_untracked(|k| k.iter().any(|id| !now.contains(id))) {
            kept.update(|k| k.retain(|id| now.contains(id)));
        }
    });
}

/// The clock time, read again every `period` while `active()` is true (tracked); it stops ticking while
/// `active()` is false and holds the last time. Make it in setup; its timer is the instance's.
pub(crate) fn use_now(period: Duration, active: impl Fn() -> bool + 'static) -> Signal<Duration> {
    let scope = Scope::new();
    let now = scope.run(|| Signal::new(clock::current_time()));
    let timer: Signal<Option<TimerId>> = scope.run(|| Signal::new(None));
    let active = Rc::new(active);
    if gui::untrack(|| active()) {
        schedule(scope, now, timer, period);
    }
    let _watch = gui::watch(
        move || active(),
        move |on, _| {
            if *on {
                now.set(clock::current_time());
                schedule(scope, now, timer, period);
            } else if let Some(t) = timer.get_untracked() {
                clock::cancel(t);
                timer.set(None);
            }
        },
    );
    now
}

/// The next tick of [`use_now`], `period` from now; the one before is cancelled.
fn schedule(scope: Scope, now: Signal<Duration>, timer: Signal<Option<TimerId>>, period: Duration) {
    if let Some(t) = timer.get_untracked() {
        clock::cancel(t);
    }
    let t = scope.run(|| {
        clock::after(period, move || {
            if scope.is_alive() && now.is_alive() {
                now.set(clock::current_time());
                schedule(scope, now, timer, period);
            }
        })
    });
    timer.set(Some(t));
}

/// An arc of the circle at (`cx`, `cy`) of radius `r`, clockwise from the top: `from` and `to` are shares of a
/// turn (0 to 1). Line segments a few degrees apart, fine at the sizes a ring is drawn.
pub(crate) fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> gui::PathBuilder {
    let (from, to) = (from.clamp(0.0, 1.0), to.clamp(0.0, 1.0).max(from.clamp(0.0, 1.0)));
    let point = |share: f32| {
        let t = share * std::f32::consts::TAU;
        (cx + r * t.sin(), cy - r * t.cos())
    };
    let (x0, y0) = point(from);
    (1..=64_u16).fold(gui::Path::builder().move_to(x0, y0), |path, k| {
        let (x, y) = point(from + (to - from) * f32::from(k) / 64.0);
        path.line_to(x, y)
    })
}

/// A token count in compact form: `240`, `1K`, `5.2K`, `32.8K`, `1.2M`.
#[must_use]
pub fn format_tokens_compact(n: u64) -> String {
    let short = |v: u64, unit: u64, suffix: &str| {
        let tenths = v
            .saturating_mul(10)
            .saturating_add(unit / 2)
            .checked_div(unit)
            .unwrap_or(0);
        if tenths.is_multiple_of(10) {
            format!("{}{suffix}", tenths / 10)
        } else {
            format!("{}.{}{suffix}", tenths / 10, tenths % 10)
        }
    };
    if n < 1_000 {
        n.to_string()
    } else if n < 999_950 {
        short(n, 1_000, "K")
    } else {
        short(n, 1_000_000, "M")
    }
}

/// A count with thousands separated: `5,243`.
#[must_use]
pub fn format_count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len().saturating_add(digits.len() / 3));
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len().saturating_sub(i)) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// A duration as the Agents elements write it: `84 ms` under a second, `1.3 s` under ten (`1 s` when not
/// `precise`), `12 s` under a minute, `2 m 4 s` after.
#[must_use]
pub fn format_step_duration(d: Duration, precise: bool) -> String {
    let ms = d.as_millis();
    if ms < 1_000 {
        format!("{ms} ms")
    } else if ms < 10_000 && precise {
        let tenths = ms / 100;
        format!("{}.{} s", tenths / 10, tenths % 10)
    } else if ms < 60_000 {
        format!("{} s", ms / 1000)
    } else {
        let s = ms / 1000;
        format!("{} m {} s", s / 60, s % 60)
    }
}

/// Whole seconds as a live counter shows them: `4 s`, `2 m 4 s`.
pub(crate) fn live_seconds(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} m {} s", seconds / 60, seconds % 60)
    }
}

/// The first letter of a domain (`www.` skipped), upper case, for a source's tile.
pub(crate) fn initial(domain: &str) -> String {
    let d = domain.trim_start_matches("www.");
    d.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "·".to_owned())
}

/// A favicon as a key: two are the same image when their pixels are shared.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pic(pub(crate) Option<ImageSource>);

impl Eq for Pic {}

/// A source's 16 px tile: the domain's first letter on gray, or its favicon when given. Decorative: hidden from
/// readers, as the row names the source.
pub(crate) fn letter_tile(
    c: ChatcnHandle,
    letter: impl Fn() -> String + 'static,
    favicon: impl Fn() -> Option<ImageSource> + 'static,
) -> Div {
    let letter = Rc::new(letter);
    div()
        .named("source-tile")
        .aria_hidden(true)
        .size(16.0)
        .flex_shrink(0.0)
        .radius(move || c.get().radius.xs)
        .overflow(Overflow::Hidden)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .background(move || c.get().fill_active)
        .text_color(move || c.get().fg_muted)
        .text_size(10.0)
        .font_weight(600)
        .child(gui::component::dynamic_view(
            move || Pic(favicon()),
            move |pic: &Pic| match &pic.0 {
                Some(src) => image(src.clone()).size(16.0).into_element(),
                None => {
                    let letter = letter.clone();
                    text_bound(move || letter()).into_element()
                }
            },
        ))
}

/// A polite live region off screen: it says `words()` when they change (empty says nothing).
pub(crate) fn announcer(name: &'static str, words: impl Fn() -> Option<String> + 'static) -> Div {
    div()
        .named(name)
        .role(Role::Status)
        .aria_live(Live::Polite)
        .aria_label(words)
        .position(Position::Absolute)
        .size(1.0)
        .overflow(Overflow::Hidden)
        .opacity(0.0)
}

/// The layer a status glyph sits in, over the glyph box, so a swap crossfades in place; it animates in only when
/// `animate` (the status changed on screen), so what mounts finished is still.
pub(crate) fn glyph_layer(name: &'static str, animate: bool) -> Div {
    let layer = div()
        .named(name)
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .exit_animation(motion::exit(motion::exit_of(motion::FAST)));
    if animate {
        layer.animation(motion::swap_in(0.9))
    } else {
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_durations_read_as_the_table_says() {
        assert_eq!(format_step_duration(Duration::from_millis(84), true), "84 ms");
        assert_eq!(format_step_duration(Duration::from_millis(1_320), true), "1.3 s");
        assert_eq!(format_step_duration(Duration::from_millis(1_320), false), "1 s");
        assert_eq!(format_step_duration(Duration::from_millis(12_400), true), "12 s");
        assert_eq!(format_step_duration(Duration::from_secs(124), true), "2 m 4 s");
        assert_eq!(live_seconds(124), "2 m 4 s");
        assert_eq!(initial("www.nextjs.org"), "N");
    }
}
