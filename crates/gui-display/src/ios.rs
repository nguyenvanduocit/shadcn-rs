//! The iOS backend: UIKit's on-screen keyboard ([`crate::keyboard`]) and the
//! tick of a selection that changed ([`crate::selection_haptic`]).
//!
//! UIKit posts its keyboard notifications on the main thread; the block
//! observing them reads the keyboard's final frame from the notification
//! and tells the caller where it is on the screen.

use std::ptr::NonNull;
use std::sync::Arc;

use block2::RcBlock;

use crate::KeyboardFrame;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName, NSString, NSValue};
use objc2_ui_kit::{
    UIKeyboardFrameEndUserInfoKey, UIKeyboardWillChangeFrameNotification, UISelectionFeedbackGenerator,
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

/// Observe the keyboard's frame changes, telling `on` its final frame.
/// `None` off the main thread.
pub(crate) fn watch_keyboard(on: Arc<dyn Fn(KeyboardFrame) + Send + Sync>) -> Option<Keyboard> {
    MainThreadMarker::new()?;
    let block = RcBlock::new(move |note: NonNull<NSNotification>| {
        let note: &NSNotification = unsafe_ref(note);
        if let Some(frame) = end_frame(note) {
            on(frame);
        }
    });
    let centre = NSNotificationCenter::defaultCenter();
    let observer = observe(&centre, will_change_frame(), &block);
    Some(Keyboard { observer })
}

/// The keyboard's frame once the change `note` tells of is done, in the
/// screen's coordinate space; `None` when the notification holds no
/// rectangle for it (`get_rect` checks the boxed value's type).
fn end_frame(note: &NSNotification) -> Option<KeyboardFrame> {
    let info = note.userInfo()?;
    let end = info.objectForKey(frame_end_key())?;
    let frame = end.downcast::<NSValue>().ok()?.get_rect()?;
    Some(KeyboardFrame {
        left: frame.origin.x,
        top: frame.origin.y,
        right: frame.origin.x + frame.size.width,
        bottom: frame.origin.y + frame.size.height,
    })
}

/// Play the tick of a selection that changed. Nothing off the main thread.
pub(crate) fn selection_haptic() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    UISelectionFeedbackGenerator::new(mtm).selectionChanged();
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
    // SAFETY: the block captures only an `Arc<dyn Fn(KeyboardFrame) + Send + Sync>`,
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
