//! Time since something started, in whole seconds, ticking once a second on `gui::clock`; and once it stops, how
//! long it ran. A tool call's "4s" while it runs and "1.2s" after.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::{Scope, Signal};

/// A running time. `Copy`; read it in bindings.
#[derive(Clone, Copy, Debug)]
pub struct Elapsed {
    /// When it started, clock nanoseconds; `None` before.
    started: Signal<Option<u64>>,
    /// Whole seconds since it started, while it runs.
    seconds: Signal<u64>,
    /// How long it ran, once stopped.
    took: Signal<Option<Duration>>,
    timer: Signal<Option<TimerId>>,
    scope: Scope,
}

/// Time `running`: it starts each time `running()` turns true and stops when it turns false. Make it in setup.
pub fn use_elapsed(running: impl Fn() -> bool + 'static) -> Elapsed {
    let scope = Scope::new();
    let e = scope.run(|| Elapsed {
        started: Signal::new(None),
        seconds: Signal::new(0),
        took: Signal::new(None),
        timer: Signal::new(None),
        scope,
    });
    if gui::untrack(&running) {
        e.start();
    }
    let _watch = gui::watch(running, move |on, _| if *on { e.start() } else { e.stop() });
    e
}

impl Elapsed {
    fn alive(self) -> bool {
        self.scope.is_alive() && self.seconds.is_alive()
    }

    /// Start from zero now.
    pub fn start(self) {
        if !self.alive() {
            return;
        }
        self.cancel();
        gui::batch(|| {
            self.started.set(Some(clock::current_nanos()));
            self.seconds.set(0);
            self.took.set(None);
        });
        self.tick_after();
    }

    /// Stop, keeping how long it ran.
    pub fn stop(self) {
        if !self.alive() {
            return;
        }
        self.cancel();
        if let Some(from) = self.started.get_untracked() {
            let took = clock::current_nanos().saturating_sub(from);
            self.took.set(Some(Duration::from_nanos(took)));
        }
    }

    fn cancel(self) {
        if let Some(t) = self.timer.get_untracked() {
            clock::cancel(t);
        }
        self.timer.set(None);
    }

    fn tick_after(self) {
        let t = self.scope.run(|| {
            clock::after(Duration::from_secs(1), move || {
                if !self.alive() {
                    return;
                }
                self.seconds.update(|s| *s = s.saturating_add(1));
                self.tick_after();
            })
        });
        self.timer.set(Some(t));
    }

    /// Whole seconds since it started while it runs; zero before (tracked).
    #[must_use]
    pub fn seconds(self) -> u64 {
        self.seconds.get()
    }

    /// How long it ran, once stopped (tracked).
    #[must_use]
    pub fn took(self) -> Option<Duration> {
        self.took.get()
    }

    /// Whether it runs (tracked).
    #[must_use]
    pub fn running(self) -> bool {
        self.started.get().is_some() && self.took.get().is_none()
    }
}

/// A duration as a label: `"0.4s"` under ten seconds, `"12s"` under a minute, `"2m 5s"` after.
#[must_use]
pub fn format_duration(d: Duration) -> String {
    let ms = d.as_millis();
    if ms < 10_000 {
        let tenths = ms / 100;
        format!("{}.{}s", tenths / 10, tenths % 10)
    } else if ms < 60_000 {
        format!("{}s", ms / 1000)
    } else {
        let s = ms / 1000;
        format!("{}m {}s", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::OnceCell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn it_ticks_once_a_second_and_keeps_its_duration() {
        let on = Rc::new(OnceCell::new());
        let keep = on.clone();
        let mut s = gui::Scenario::measuring(
            move || {
                gui::component::once::component(move || {
                    let running = Signal::new(true);
                    let e = use_elapsed(move || running.get());
                    on.get_or_init(|| (running, e));
                    gui::text_bound(move || format!("{}s", e.seconds()))
                })
            },
            100,
            40,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("mounted");
        let (running, e) = *keep.get().expect("made");
        s.wait(Duration::from_millis(999));
        assert_eq!(s.read(|| e.seconds()), 0, "not a second yet");
        s.wait(Duration::from_millis(2));
        assert_eq!(s.read(|| e.seconds()), 1, "one tick");
        s.wait(Duration::from_millis(2_200));
        assert_eq!(s.read(|| e.seconds()), 3, "three ticks");
        s.settle().expect("drawn");
        s.locate("3s").expect("the binding shows it");
        s.act("done", || running.set(false));
        assert!(!s.read(|| e.running()));
        assert_eq!(s.read(|| e.took()).map(|d| d.as_millis()), Some(3_201));
        s.wait(Duration::from_secs(5));
        assert_eq!(s.read(|| e.seconds()), 3, "no tick after it stopped");
    }

    #[test]
    fn durations_read_as_labels() {
        assert_eq!(format_duration(Duration::from_millis(1_240)), "1.2s");
        assert_eq!(format_duration(Duration::from_millis(12_900)), "12s");
        assert_eq!(format_duration(Duration::from_secs(125)), "2m 5s");
    }
}
