//! Resize presentation rendezvous (ADR-0049).

use std::sync::atomic::{AtomicU64, Ordering};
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

#[cfg(target_os = "macos")]
pub(crate) fn present_metal(in_transaction: bool, present: impl FnOnce()) {
    if in_transaction {
        gui_display::transaction(present);
    } else {
        present();
    }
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
                present_metal(!in_resize, || queue.present(texture));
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
    #[cfg(any(target_os = "macos", windows, test, feature = "testing"))]
    Deferred(Drawn),
    Declined(Request),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Wait {
    Presented((u32, u32)),
    PresentWouldOverrun,
    TimedOut,
    Unavailable,
}

impl Wait {
    pub(crate) fn presented(self) -> Option<(u32, u32)> {
        match self {
            Self::Presented(size) => Some(size),
            _ => None,
        }
    }

    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn cleanup_sample(self, request: Request, woke: Duration, returned: Duration) -> Duration {
        let start = if self == Self::TimedOut { request.deadline } else { woke };
        returned.saturating_sub(start)
    }
}

struct Slot {
    number: u64,
    state: State,
}

// The low bits track the native handler and drawable independently.
// Only the slot's lock holder writes them.
const HANDLER: u64 = 1;
const DRAWABLE: u64 = 2;
const FLAGS: u64 = HANDLER | DRAWABLE;

/// One slot per window. Main holds the lock until a handed drawable is
/// presented or dropped. Only render can publish a drawable, so it can
/// check the generation and drawable bit before using the surface.
pub(crate) struct Sync {
    inner: Mutex<Slot>,
    changed: Condvar,
    status: AtomicU64,
    #[cfg(test)]
    now: fn() -> Duration,
}

impl Sync {
    pub(crate) fn new() -> Self {
        Self {
            inner: Mutex::new(Slot {
                number: 0,
                state: State::Idle,
            }),
            changed: Condvar::new(),
            status: AtomicU64::new(0),
            #[cfg(test)]
            now: || clock::start().elapsed(),
        }
    }

    #[cfg(test)]
    fn scripted() -> Self {
        clock::script_fresh(Duration::ZERO);
        Self {
            now: clock::current_time,
            ..Self::new()
        }
    }

    fn now(&self) -> Duration {
        #[cfg(test)]
        return (self.now)();
        #[cfg(not(test))]
        clock::start().elapsed()
    }

    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn arm(&self, deadline: Duration, expected_cleanup: Duration) -> Request {
        let mut slot = self.lock();
        slot.number = slot.number.saturating_add(4) & !FLAGS;
        let request = Request {
            number: slot.number,
            deadline: deadline.saturating_sub(expected_cleanup),
        };
        slot.state = State::Waiting(request);
        self.status.store(slot.number | HANDLER, Ordering::Release);
        request
    }

    pub(crate) fn surface_available(&self, accepted: Option<Request>) -> bool {
        self.status.load(Ordering::Acquire) & !HANDLER == accepted.map_or(0, |r| r.number)
    }

    #[cfg(all(target_os = "macos", feature = "testing"))]
    pub(crate) fn surface_available_locked(&self) -> bool {
        let slot = self.lock();
        slot.number == 0 && !matches!(slot.state, State::Ready(..) | State::Deferred(..))
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn acquisition_stamp(&self) -> u64 {
        self.status.load(Ordering::Acquire)
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn transaction_acquire(&self, before: u64) -> bool {
        // Metal samples the flag inside acquire. An arm crossing that call
        // may have reset the flag by the time acquire returns.
        before & HANDLER != 0 || self.acquisition_stamp() != before
    }

    pub(crate) fn finish(&self, request: Request) {
        let slot = self.lock();
        if slot.number == request.number {
            self.status.fetch_and(!HANDLER, Ordering::Release);
        }
    }

    /// Return the drawable to render when the platform already timed out
    /// or when this draw belongs to an obsolete request.
    pub(crate) fn publish(&self, request: Request, drawn: &mut Option<Drawn>) -> bool {
        let mut slot = self.lock();
        if !matches!(slot.state, State::Waiting(waiting) if waiting == request) || self.now() >= request.deadline {
            return false;
        }
        let Some(drawn) = drawn.take() else { return false };
        self.status.fetch_or(DRAWABLE, Ordering::Release);
        slot.state = State::Ready(request, drawn);
        self.changed.notify_one();
        true
    }

    /// Drop any handed drawable before releasing the surface. Called on
    /// shutdown and when device or surface recovery invalidates a request.
    pub(crate) fn decline(&self) {
        let mut slot = self.lock();
        match slot.state {
            State::Waiting(request) | State::Ready(request, _) => {
                slot.state = State::Declined(request);
                self.changed.notify_one();
            }
            #[cfg(any(target_os = "macos", windows, test, feature = "testing"))]
            State::Deferred(_) => slot.state = State::Idle,
            _ => {}
        }
        self.status.fetch_and(!DRAWABLE, Ordering::Release);
    }

    pub(crate) fn decline_request(&self, request: Request) {
        let mut slot = self.lock();
        if matches!(slot.state, State::Waiting(waiting) if waiting == request) {
            slot.state = State::Declined(request);
            self.changed.notify_one();
        }
    }

    pub(crate) fn clear(&self) {
        let mut slot = self.lock();
        slot.state = State::Idle;
        self.status.fetch_and(!DRAWABLE, Ordering::Release);
        self.changed.notify_one();
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn wait(&self, request: Request) -> Option<(u32, u32)> {
        let result = self.wait_with(request, Duration::ZERO, &mut |drawn| drawn.present(true));
        self.finish(request);
        result.presented()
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
                        let remaining = request.deadline.saturating_sub(self.now());
                        if remaining.is_zero() || expected_present > remaining {
                            #[cfg(any(target_os = "macos", windows, test, feature = "testing"))]
                            {
                                slot.state = State::Deferred(drawn);
                            }
                            #[cfg(not(any(target_os = "macos", windows, test, feature = "testing")))]
                            {
                                let _ = drawn;
                                self.status.fetch_and(!DRAWABLE, Ordering::Release);
                            }
                            return if remaining.is_zero() {
                                Wait::TimedOut
                            } else {
                                Wait::PresentWouldOverrun
                            };
                        }
                        let size = present(drawn);
                        self.status.fetch_and(!DRAWABLE, Ordering::Release);
                        return Wait::Presented(size);
                    }
                }
                State::Declined(declined) if *declined == request => {
                    slot.state = State::Idle;
                    return Wait::Unavailable;
                }
                State::Waiting(waiting) if *waiting == request => {
                    let remaining = request.deadline.saturating_sub(self.now());
                    if remaining.is_zero() {
                        slot.state = State::Idle;
                        return Wait::TimedOut;
                    }
                    let (next, timed) = self
                        .changed
                        .wait_timeout(slot, remaining)
                        .unwrap_or_else(PoisonError::into_inner);
                    slot = next;
                    if timed.timed_out() && matches!(slot.state, State::Waiting(waiting) if waiting == request) {
                        slot.state = State::Idle;
                        return Wait::TimedOut;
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
            let size = drawn.present(false);
            self.status.fetch_and(!DRAWABLE, Ordering::Release);
            return Some(size);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_surface_check_does_not_lock() {
        let slot = Sync::new();
        std::thread::scope(|scope| {
            let held = slot.lock();
            let (send, receive) = std::sync::mpsc::channel();
            let sync = &slot;
            scope.spawn(move || send.send(sync.surface_available(None)).expect("send availability"));
            let available = receive.recv_timeout(Duration::from_millis(250));
            drop(held);
            assert_eq!(available, Ok(true));
        });
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn transaction_acquire_covers_an_entire_crossing_handler() {
        let slot = Sync::new();
        let steady = slot.acquisition_stamp();
        assert!(!slot.transaction_acquire(steady));
        let request = slot.arm(Duration::MAX, Duration::ZERO);
        let during = slot.acquisition_stamp();
        slot.finish(request);
        assert!(slot.transaction_acquire(steady));
        assert!(slot.transaction_acquire(during));
        assert!(!slot.transaction_acquire(slot.acquisition_stamp()));
    }

    #[test]
    fn ready_drawable_that_cannot_fit_is_deferred() {
        let slot = Sync::scripted();
        let request = slot.arm(Duration::from_millis(33), Duration::ZERO);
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
    fn timeout_leaves_room_for_handler_cleanup() {
        let slot = Sync::scripted();
        let request = slot.arm(Duration::from_millis(33), Duration::from_millis(2));
        clock::advance_to(Duration::from_millis(31));
        assert!(!slot.publish(request, &mut Some(Drawn::Presented((96, 80)))));
        assert_eq!(slot.wait(request), None);
        assert!(slot.surface_available(Some(request)));
    }

    #[test]
    fn cleanup_reserve_learns_a_late_timeout_wake() {
        let slot = Sync::scripted();
        let request = slot.arm(Duration::from_millis(33), Duration::from_millis(2));
        clock::advance_to(Duration::from_millis(35));
        let result = slot.wait_with(request, Duration::ZERO, &mut |drawn| drawn.present(true));
        let woke = slot.now();
        clock::advance_to(Duration::from_millis(36));
        let sample = result.cleanup_sample(request, woke, slot.now());
        let next = slot.arm(Duration::from_millis(69), sample.max(Duration::from_millis(2)));
        assert_eq!(next.deadline, Duration::from_millis(64));
    }

    #[test]
    fn expired_ready_drawable_is_declined() {
        let slot = Sync::scripted();
        let request = slot.arm(Duration::from_millis(33), Duration::ZERO);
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
            let request = slot.arm(slot.now().saturating_add(Duration::from_secs(60)), Duration::ZERO);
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
        let expired = slot.arm(slot.now(), Duration::ZERO);
        assert_eq!(slot.wait(expired), None);
    }
}
