//! The iOS backend: UIKit's on-screen keyboard ([`crate::keyboard`]).
//!
//! UIKit posts its keyboard notifications on the main thread; the block
//! observing them reads the keyboard's final frame from the notification
//! and tells the caller how much of the screen it covers.

use std::ptr::NonNull;
use std::sync::Arc;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName, NSString, NSValue};
use objc2_ui_kit::{
    NSValueUIGeometryExtensions as _, UIKeyboardFrameEndUserInfoKey, UIKeyboardWillChangeFrameNotification, UIScreen,
};

/// The keyboard observer: removed from the notification centre on drop.
pub(crate) struct Keyboard {
    observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        unobserve(&NSNotificationCenter::defaultCenter(), &self.observer);
    }
}

/// Observe the keyboard's frame changes, telling `on` how many points it
/// covers from the bottom of the screen. `None` off the main thread.
pub(crate) fn watch_keyboard(on: Arc<dyn Fn(f64) + Send + Sync>) -> Option<Keyboard> {
    MainThreadMarker::new()?;
    let block = RcBlock::new(move |note: NonNull<NSNotification>| {
        let note: &NSNotification = unsafe_ref(note);
        if let Some(covered) = covered(note) {
            on(covered);
        }
    });
    let centre = NSNotificationCenter::defaultCenter();
    let observer = observe(&centre, will_change_frame(), &block);
    Some(Keyboard { observer })
}

/// How many points the keyboard covers from the bottom of the main screen
/// once the change `note` tells of is done: the screen's height above the
/// top of the keyboard's final frame, none when that frame is below it.
fn covered(note: &NSNotification) -> Option<f64> {
    let mtm = MainThreadMarker::new()?;
    let info = note.userInfo()?;
    let end = info.objectForKey(frame_end_key())?;
    let end = end.downcast::<NSValue>().ok()?;
    let frame = rect_of(&end);
    #[expect(deprecated, reason = "the keyboard's frame is in the main screen's coordinates")]
    let screen = UIScreen::mainScreen(mtm).bounds();
    let top = frame.origin.y;
    let height = screen.size.height;
    Some(if top >= height {
        0.0
    } else {
        (height - top.max(0.0)).max(0.0)
    })
}

/// The rectangle a keyboard frame value boxes.
#[expect(
    unsafe_code,
    reason = "unboxes the keyboard's frame from its NSValue (ADR-0029, site 34)"
)]
fn rect_of(value: &NSValue) -> CGRect {
    // SAFETY: UIKit boxes the keyboard frame keys' values as `CGRect`s
    // (`valueWithCGRect:`), the type `CGRectValue` reads back.
    unsafe { value.CGRectValue() }
}

/// A notification the block observing it is handed, as a reference for the call.
#[expect(
    unsafe_code,
    reason = "dereferences the notification the centre hands a block (ADR-0029, site 29)"
)]
fn unsafe_ref<'a>(note: NonNull<NSNotification>) -> &'a NSNotification {
    // SAFETY: the notification centre calls the block with a non-null
    // pointer to a notification it keeps alive for the call; the reference
    // is used only within it.
    unsafe { note.as_ref() }
}

/// `UIKeyboardWillChangeFrameNotification`.
#[expect(unsafe_code, reason = "reads UIKit's keyboard notification name (ADR-0029, site 30)")]
fn will_change_frame() -> &'static NSNotificationName {
    // SAFETY: an immutable constant UIKit exports, set before any code runs.
    unsafe { UIKeyboardWillChangeFrameNotification }
}

/// `UIKeyboardFrameEndUserInfoKey`.
#[expect(unsafe_code, reason = "reads UIKit's keyboard frame key (ADR-0029, site 31)")]
fn frame_end_key() -> &'static NSString {
    // SAFETY: an immutable constant UIKit exports, set before any code runs.
    unsafe { UIKeyboardFrameEndUserInfoKey }
}

/// Have `block` called for every notification named `name`, on the thread
/// that posts it.
#[expect(
    unsafe_code,
    reason = "registers a block with the notification centre (ADR-0029, site 32)"
)]
fn observe(
    centre: &NSNotificationCenter,
    name: &NSNotificationName,
    block: &block2::DynBlock<dyn Fn(NonNull<NSNotification>)>,
) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
    // SAFETY: the block captures only an `Arc<dyn Fn(f64) + Send + Sync>`,
    // so it may run on whatever thread posts; no object is filtered on and
    // no queue given, so neither has a type or a threading rule to keep.
    // The centre copies the block and keeps it until the observer is removed.
    unsafe { centre.addObserverForName_object_queue_usingBlock(Some(name), None, None, block) }
}

/// Remove an observer [`observe`] returned.
#[expect(
    unsafe_code,
    reason = "removes the observer from the notification centre (ADR-0029, site 33)"
)]
fn unobserve(centre: &NSNotificationCenter, observer: &ProtocolObject<dyn NSObjectProtocol>) {
    let observer: &AnyObject = observer.as_ref();
    // SAFETY: `observer` is the token `addObserverForName:…` returned from
    // this centre, the type `removeObserver:` takes for a block observer.
    unsafe { centre.removeObserver(observer) }
}
