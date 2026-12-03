//! Copy to the clipboard with a confirmation: [`Copier::copy`] writes, and once the system says it wrote,
//! [`Copier::copied`] holds for two seconds (a copy button's check mark and its "Copied" name).

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::{Port, Scope, Signal};

/// How long the confirmation holds.
pub const COPIED_FOR: Duration = Duration::from_secs(2);

/// A clipboard writer with its confirmation. `Copy`.
#[derive(Clone, Copy, Debug)]
pub struct Copier {
    copied: Signal<bool>,
    reset: Signal<Option<TimerId>>,
    answer: Port<(gui::clipboard::Wrote, ())>,
    scope: Scope,
}

/// A copier owned by the instance in setup.
#[must_use]
pub fn use_copy() -> Copier {
    let scope = Scope::new();
    let copied = scope.run(|| Signal::labeled("chatcn copied", false));
    let reset: Signal<Option<TimerId>> = scope.run(|| Signal::new(None));
    // The confirmation shows on the clipboard's answer (ADR-0028: confirm, then act).
    let answer = scope.run(|| {
        gui::port(move |(wrote, ()): (gui::clipboard::Wrote, ())| {
            if wrote.is_ok() {
                confirm(scope, copied, reset);
            }
        })
    });
    Copier {
        copied,
        reset,
        answer,
        scope,
    }
}

fn confirm(scope: Scope, copied: Signal<bool>, reset: Signal<Option<TimerId>>) {
    if !scope.is_alive() {
        return;
    }
    if let Some(t) = reset.get_untracked() {
        clock::cancel(t);
    }
    copied.set(true);
    let timer = scope.run(|| clock::after(COPIED_FOR, move || copied.set(false)));
    reset.set(Some(timer));
}

impl Copier {
    /// Put `text` on the clipboard.
    pub fn copy(self, text: String) {
        if self.scope.is_alive() {
            gui::clipboard::write(text, (), self.answer);
        }
    }

    /// Whether a copy was confirmed in the last two seconds (tracked).
    #[must_use]
    pub fn copied(self) -> bool {
        self.copied.is_alive() && self.copied.get()
    }

    /// Show the confirmation as a confirmed write does (a caller that copied another way).
    pub fn confirm(self) {
        confirm(self.scope, self.copied, self.reset);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::OnceCell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn the_confirmation_holds_two_seconds_and_a_second_copy_restarts_it() {
        let slot = Rc::new(OnceCell::new());
        let keep = slot.clone();
        let mut s = gui::Scenario::measuring(
            move || {
                gui::component::once::component(move || {
                    let c = use_copy();
                    slot.get_or_init(|| c);
                    gui::text_bound(move || (if c.copied() { "Copied" } else { "Copy" }).to_owned())
                })
            },
            100,
            40,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("mounted");
        let c = *keep.get().expect("made");
        s.act("copy", || c.confirm());
        assert!(s.read(|| c.copied()), "confirmed");
        s.settle().expect("drawn");
        s.locate("Copied").expect("the binding shows it");
        s.wait(Duration::from_millis(1_500));
        s.act("copy again", || c.confirm());
        s.wait(Duration::from_millis(1_500));
        assert!(s.read(|| c.copied()), "the second copy restarted it");
        s.wait(Duration::from_millis(600));
        assert!(!s.read(|| c.copied()), "two seconds after the last copy");
    }
}
