//! The playhead that voice messages, read aloud and read along share. gui has no audio output, so a
//! [`MessageAudio`] is the typed player handle those elements take: an app with an audio backend drives it (it
//! calls [`MessageAudio::seek`] from its clock and [`MessageAudio::play`] / [`MessageAudio::pause`] as the device
//! does), and without one it plays a clock for its duration on `gui::clock`, which is what previews and tests use.
//! Every element on one handle stays in step: a voice message and a mini player, or read along on a shared clock.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::{Scope, Signal};

/// How often the playhead moves while playing.
pub const AUDIO_TICK: Duration = Duration::from_millis(50);

/// A playhead: position, duration, rate, playing. `Copy`; read it in bindings.
#[derive(Clone, Copy, Debug)]
pub struct MessageAudio {
    position: Signal<f32>,
    duration: Signal<f32>,
    playing: Signal<bool>,
    rate: Signal<f32>,
    /// When the current run started: clock nanoseconds and the position then.
    anchor: Signal<Option<(u64, f32)>>,
    timer: Signal<Option<TimerId>>,
    ended: Signal<u64>,
    scope: Scope,
}

/// A playhead `duration` seconds long, paused at the start. Make it in setup; it lives with the scope.
#[must_use]
pub fn use_message_audio(duration: f32) -> MessageAudio {
    let scope = Scope::new();
    scope.run(|| MessageAudio {
        position: Signal::new(0.0),
        duration: Signal::new(duration.max(0.0)),
        playing: Signal::new(false),
        rate: Signal::new(1.0),
        anchor: Signal::new(None),
        timer: Signal::new(None),
        ended: Signal::new(0),
        scope,
    })
}

impl MessageAudio {
    fn alive(self) -> bool {
        self.scope.is_alive() && self.position.is_alive()
    }

    /// The position, seconds (tracked).
    #[must_use]
    pub fn position(self) -> f32 {
        if self.alive() { self.position.get() } else { 0.0 }
    }

    /// The length, seconds (tracked).
    #[must_use]
    pub fn duration(self) -> f32 {
        if self.alive() { self.duration.get() } else { 0.0 }
    }

    /// Whether it plays (tracked).
    #[must_use]
    pub fn playing(self) -> bool {
        self.alive() && self.playing.get()
    }

    /// The speed (tracked).
    #[must_use]
    pub fn rate(self) -> f32 {
        if self.alive() { self.rate.get() } else { 1.0 }
    }

    /// The position, seconds, read without tracking (for handlers).
    #[must_use]
    pub fn position_untracked(self) -> f32 {
        if self.alive() {
            self.position.get_untracked()
        } else {
            0.0
        }
    }

    /// The length, seconds, read without tracking (for handlers).
    #[must_use]
    pub fn duration_untracked(self) -> f32 {
        if self.alive() {
            self.duration.get_untracked()
        } else {
            0.0
        }
    }

    /// Whether it plays, read without tracking (for handlers).
    #[must_use]
    pub fn playing_untracked(self) -> bool {
        self.alive() && self.playing.get_untracked()
    }

    /// The speed, read without tracking (for handlers).
    #[must_use]
    pub fn rate_untracked(self) -> f32 {
        if self.alive() { self.rate.get_untracked() } else { 1.0 }
    }

    /// How far it is, 0 to 1 (tracked).
    #[must_use]
    pub fn progress(self) -> f32 {
        let d = self.duration();
        if d > 0.0 {
            (self.position() / d).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// How many times it reached the end (tracked): watch it to hear the end.
    #[must_use]
    pub fn ends(self) -> u64 {
        if self.alive() { self.ended.get() } else { 0 }
    }

    /// Set the length, as a backend learns it.
    pub fn set_duration(self, seconds: f32) {
        if !self.alive() {
            return;
        }
        // Bring a running playhead up to the clock first, then keep it inside the new length: the position never
        // sits past the end, playing or paused.
        self.advance();
        let d = seconds.max(0.0);
        gui::batch(|| {
            self.duration.set(d);
            if self.position.get_untracked() > d {
                self.position.set(d);
                if self.playing.get_untracked() {
                    self.anchor.set(Some((clock::current_nanos(), d)));
                }
            }
        });
    }

    /// Play from where it is (from the start once it ended).
    pub fn play(self) {
        if !self.alive() || self.playing.get_untracked() {
            return;
        }
        let d = self.duration.get_untracked();
        if self.position.get_untracked() >= d {
            self.position.set(0.0);
        }
        gui::batch(|| {
            self.playing.set(true);
            self.anchor
                .set(Some((clock::current_nanos(), self.position.get_untracked())));
        });
        self.schedule();
    }

    /// Pause where it is.
    pub fn pause(self) {
        if !self.alive() || !self.playing.get_untracked() {
            return;
        }
        self.advance();
        self.cancel();
        gui::batch(|| {
            self.playing.set(false);
            self.anchor.set(None);
        });
    }

    /// Play or pause.
    pub fn toggle(self) {
        if self.alive() && self.playing.get_untracked() {
            self.pause();
        } else {
            self.play();
        }
    }

    /// Pause and go back to the start.
    pub fn stop(self) {
        self.pause();
        if self.alive() {
            self.position.set(0.0);
        }
    }

    /// Go to `seconds` (clamped to the length), playing on if it was.
    pub fn seek(self, seconds: f32) {
        if !self.alive() {
            return;
        }
        let to = seconds.clamp(0.0, self.duration.get_untracked());
        gui::batch(|| {
            self.position.set(to);
            if self.playing.get_untracked() {
                self.anchor.set(Some((clock::current_nanos(), to)));
            }
        });
    }

    /// Set the speed, keeping the position.
    pub fn set_rate(self, rate: f32) {
        if !self.alive() {
            return;
        }
        self.advance();
        gui::batch(|| {
            self.rate.set(rate.max(0.1));
            if self.playing.get_untracked() {
                self.anchor
                    .set(Some((clock::current_nanos(), self.position.get_untracked())));
            }
        });
    }

    /// Bring the position up to the clock.
    fn advance(self) {
        let Some((from, at)) = self.anchor.get_untracked() else {
            return;
        };
        let now = clock::current_nanos();
        let ran = Duration::from_nanos(now.saturating_sub(from)).as_secs_f32();
        let d = self.duration.get_untracked();
        let to = (at + ran * self.rate.get_untracked()).min(d);
        gui::batch(|| {
            self.position.set(to);
            self.anchor.set(Some((now, to)));
        });
        if to >= d && self.playing.get_untracked() {
            self.cancel();
            gui::batch(|| {
                self.playing.set(false);
                self.anchor.set(None);
                self.ended.update(|n| *n = n.wrapping_add(1));
            });
        }
    }

    fn cancel(self) {
        if let Some(t) = self.timer.get_untracked() {
            clock::cancel(t);
        }
        self.timer.set(None);
    }

    fn schedule(self) {
        self.cancel();
        let t = self.scope.run(|| {
            clock::after(AUDIO_TICK, move || {
                if !self.alive() {
                    return;
                }
                self.timer.set(None);
                self.advance();
                if self.playing.get_untracked() {
                    self.schedule();
                }
            })
        });
        self.timer.set(Some(t));
    }
}

/// `seconds` as m:ss.
#[must_use]
pub fn format_clock(seconds: f32) -> String {
    let whole = Duration::from_secs_f32(seconds.max(0.0)).as_secs();
    format!("{}:{:02}", whole / 60, whole % 60)
}
