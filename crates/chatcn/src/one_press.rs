/// One answer per press or per state. A decision (Allow, Ignore) uses [`OnePress::take`]: its first press goes through
/// and later ones wait until the state it decides changes, so one pause gets one answer. An action the app answers
/// (Run, Retry, Compact) uses [`OnePress::run`], held only while the app's callback runs.
#[derive(Clone, Copy)]
pub(crate) struct OnePress {
    pressed: gui::Signal<bool>,
}

impl OnePress {
    /// A guard lifted each time `state` changes.
    pub(crate) fn new<K: PartialEq + 'static>(state: impl Fn() -> K + 'static) -> Self {
        let pressed = gui::Signal::new(false);
        let _ = gui::watch(state, move |_, _| {
            if pressed.get_untracked() {
                pressed.set(false);
            }
        });
        Self { pressed }
    }

    /// Whether this press goes through; it holds the guard until the state changes.
    pub(crate) fn take(self) -> bool {
        if self.pressed.get_untracked() {
            false
        } else {
            self.pressed.set(true);
            true
        }
    }

    /// An action the app answers (Run, Retry, Compact): the guard holds while `f` (the app's callback) runs, so a
    /// press re-entered from it is dropped, and lifts once it returns. The app's answer may leave the state as it was
    /// (the same error again); the next press must still reach it, so this never waits on a change of value.
    pub(crate) fn run(self, f: impl FnOnce()) {
        if self.take() {
            f();
            self.pressed.set(false);
        }
    }

    #[cfg(feature = "evals")]
    /// Whether an answer is waiting on the state to change (read reactively).
    pub(crate) fn held(self) -> bool {
        self.pressed.get()
    }
}
