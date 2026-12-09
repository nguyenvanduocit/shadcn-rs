//! Resize presentation rendezvous (ADR-0049).

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::clock;

pub(crate) fn bound(interval: Option<Duration>) -> Duration {
    interval
        .filter(|i| !i.is_zero())
        .unwrap_or(Duration::from_nanos(16_666_667))
        .saturating_mul(2)
        .clamp(Duration::from_millis(8), Duration::from_millis(34))
}

/// The native resize currently waiting for the matching present.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Request {
    number: u64,
    deadline: Duration,
}

pub(crate) enum Drawn {
    #[cfg(target_os = "macos")]
    Metal(wgpu::SurfaceTexture, wgpu::Queue),
    #[cfg(any(test, not(target_os = "macos")))]
    Presented((u32, u32)),
    #[cfg(feature = "testing")]
    Virtual(crate::testing::VirtualDrawable),
}

impl Drawn {
    pub(crate) fn present(self, in_resize: bool) -> (u32, u32) {
        let _ = in_resize;
        match self {
            #[cfg(target_os = "macos")]
            Self::Metal(texture, queue) => {
                let size = (texture.texture.width(), texture.texture.height());
                if in_resize {
                    queue.present(texture);
                } else {
                    gui_display::transaction(|| queue.present(texture));
                }
                size
            }
            #[cfg(any(test, not(target_os = "macos")))]
            Self::Presented(size) => size,
            #[cfg(feature = "testing")]
            Self::Virtual(drawable) => drawable.present(in_resize),
        }
    }
}

enum State {
    Idle,
    Waiting(Request),
    Ready(Request, Drawn),
    Deferred(Drawn),
    Declined(Request),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Wait {
    Presented((u32, u32)),
    PresentWouldOverrun,
    Unavailable,
}

impl Wait {
    pub(crate) fn presented(self) -> Option<(u32, u32)> {
        match self {
            Self::Presented(size) => Some(size),
            _ => None,
        }
    }
}

struct Slot {
    number: u64,
    state: State,
}

/// One slot per window. Main holds the lock until a handed drawable is
/// presented or dropped. Only render can publish a drawable, so checking
/// the slot before using the surface is sufficient. A check never waits
/// for main to consume a drawable that is still in the slot.
pub(crate) struct Sync {
    inner: Mutex<Slot>,
    changed: Condvar,
}

impl Sync {
    pub(crate) fn new() -> Self {
        Self {
            inner: Mutex::new(Slot {
                number: 0,
                state: State::Idle,
            }),
            changed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn arm(&self, deadline: Duration) -> Request {
        let mut slot = self.lock();
        slot.number = slot.number.saturating_add(1);
        let request = Request {
            number: slot.number,
            deadline,
        };
        slot.state = State::Waiting(request);
        request
    }

    pub(crate) fn surface_available(&self, accepted: Option<Request>) -> bool {
        let slot = self.lock();
        slot.number == accepted.map_or(0, |r| r.number) && !matches!(slot.state, State::Ready(..) | State::Deferred(_))
    }

    /// Return the drawable to render when the platform already timed out
    /// or when this draw belongs to an obsolete request.
    pub(crate) fn publish(&self, request: Request, drawn: &mut Option<Drawn>) -> bool {
        let mut slot = self.lock();
        if !matches!(slot.state, State::Waiting(waiting) if waiting == request)
            || clock::current_time() >= request.deadline
        {
            return false;
        }
        let Some(drawn) = drawn.take() else { return false };
        slot.state = State::Ready(request, drawn);
        self.changed.notify_one();
        true
    }

    /// Drop any handed drawable before releasing the surface. Called on
    /// shutdown and when device or surface recovery invalidates a request.
    pub(crate) fn decline(&self) {
        let mut slot = self.lock();
        if let State::Waiting(request) | State::Ready(request, _) = slot.state {
            slot.state = State::Declined(request);
            self.changed.notify_one();
        } else if matches!(slot.state, State::Deferred(_)) {
            slot.state = State::Idle;
        }
    }

    pub(crate) fn decline_request(&self, request: Request) {
        let mut slot = self.lock();
        if matches!(slot.state, State::Waiting(waiting) if waiting == request) {
            slot.state = State::Declined(request);
            self.changed.notify_one();
        }
    }

    pub(crate) fn clear(&self) {
        self.lock().state = State::Idle;
        self.changed.notify_one();
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn wait(&self, request: Request) -> Option<(u32, u32)> {
        self.wait_with(request, Duration::ZERO, &mut |drawn| drawn.present(true))
            .presented()
    }

    pub(crate) fn wait_with(
        &self,
        request: Request,
        expected_present: Duration,
        present: &mut dyn FnMut(Drawn) -> (u32, u32),
    ) -> Wait {
        let mut slot = self.lock();
        loop {
            match &slot.state {
                State::Ready(ready, _) if *ready == request => {
                    if let State::Ready(_, drawn) = std::mem::replace(&mut slot.state, State::Idle) {
                        let remaining = request.deadline.saturating_sub(clock::current_time());
                        if remaining.is_zero() || expected_present > remaining {
                            slot.state = State::Deferred(drawn);
                            return if remaining.is_zero() {
                                Wait::Unavailable
                            } else {
                                Wait::PresentWouldOverrun
                            };
                        }
                        return Wait::Presented(present(drawn));
                    }
                }
                State::Declined(declined) if *declined == request => {
                    slot.state = State::Idle;
                    return Wait::Unavailable;
                }
                State::Waiting(waiting) if *waiting == request => {
                    let remaining = request.deadline.saturating_sub(clock::current_time());
                    if remaining.is_zero() {
                        slot.state = State::Idle;
                        return Wait::Unavailable;
                    }
                    let (next, timed) = self
                        .changed
                        .wait_timeout(slot, remaining)
                        .unwrap_or_else(PoisonError::into_inner);
                    slot = next;
                    if timed.timed_out() && matches!(slot.state, State::Waiting(waiting) if waiting == request) {
                        slot.state = State::Idle;
                        return Wait::Unavailable;
                    }
                }
                _ => return Wait::Unavailable,
            }
        }
    }

    /// Drain a drawable that could not fit in the resize handler's budget.
    /// A newer resize replaces the slot before this wake can use it.
    #[cfg(any(target_os = "macos", windows, test, feature = "testing"))]
    pub(crate) fn present_late(&self) -> Option<(u32, u32)> {
        let mut slot = self.lock();
        if matches!(slot.state, State::Deferred(_))
            && let State::Deferred(drawn) = std::mem::replace(&mut slot.state, State::Idle)
        {
            return Some(drawn.present(false));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_drawable_that_cannot_fit_is_deferred() {
        clock::script(Duration::ZERO);
        let slot = Sync::new();
        let request = slot.arm(Duration::from_millis(33));
        clock::advance_to(Duration::from_millis(25));
        assert!(slot.publish(request, &mut Some(Drawn::Presented((96, 80)))));
        let expected_present = Duration::from_millis(13);
        assert_eq!(
            slot.wait_with(request, expected_present, &mut |drawn| drawn.present(true)),
            Wait::PresentWouldOverrun
        );
        assert!(!slot.surface_available(Some(request)));
        assert_eq!(slot.present_late(), Some((96, 80)));
        assert!(slot.surface_available(Some(request)));
    }

    #[test]
    fn expired_ready_drawable_is_declined() {
        clock::script(Duration::ZERO);
        let slot = Sync::new();
        let request = slot.arm(Duration::from_millis(33));
        assert!(slot.publish(request, &mut Some(Drawn::Presented((96, 80)))));
        clock::advance_to(Duration::from_millis(34));
        assert_eq!(slot.wait(request), None);
        assert!(!slot.surface_available(Some(request)));
        assert_eq!(slot.present_late(), Some((96, 80)));
        assert!(slot.surface_available(Some(request)));
    }

    #[test]
    fn resize_sync_slot_transition_permutations() {
        // Resolve all ordered crossings of submission, the platform finishing
        // its wait, and teardown. A platform finishing before submission has
        // reached its deadline by construction.
        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let slot = Sync::new();
            let request = slot.arm(clock::current_time().saturating_add(Duration::from_secs(60)));
            let mut handed = false;
            let mut shown = false;
            for point in order {
                match point {
                    0 => {
                        handed = slot.publish(request, &mut Some(Drawn::Presented((96, 80))));
                        assert_eq!(slot.surface_available(Some(request)), !handed, "{order:?}");
                    }
                    1 if handed => shown = slot.wait(request).is_some(),
                    1 => slot.clear(),
                    _ => slot.decline(),
                }
            }
            assert!(slot.surface_available(Some(request)), "{order:?}");
            assert_eq!(shown, order == [0, 1, 2], "{order:?}");
        }
        let slot = Sync::new();
        let expired = slot.arm(clock::current_time());
        assert_eq!(slot.wait(expired), None);
    }
}
