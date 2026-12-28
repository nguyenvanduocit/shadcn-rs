//! The iOS backend: UIKit's on-screen keyboard ([`crate::keyboard`]), the
//! tick of a selection that changed ([`crate::selection_haptic`]), the
//! magnifier over it ([`crate::Loupe`]) and dark mode ([`crate::dark_mode`]).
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
use objc2::runtime::{AnyClass, AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNotificationName, NSPoint, NSRect, NSSize, NSString, NSValue,
};
use objc2_ui_kit::{
    UIApplication, UIApplicationState, UIKeyboardFrameEndUserInfoKey, UIKeyboardWillChangeFrameNotification,
    UISceneActivationState, UISelectionFeedbackGenerator, UITextLoupeSession, UITraitCollection, UIUserInterfaceStyle,
    UIViewController, UIWindow, UIWindowScene,
};

/// The view controller on top of the key window of the scene in the
/// foreground: a chooser or a sheet presents over it. One being dismissed is
/// not presented over.
pub(crate) fn presenter(mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
    let mut top = key_window(mtm)?.rootViewController()?;
    while let Some(shown) = top.presentedViewController() {
        if shown.isBeingDismissed() {
            break;
        }
        top = shown;
    }
    Some(top)
}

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

/// Whether the app's scene is in dark mode; `false` off the main thread.
pub(crate) fn dark_mode() -> bool {
    MainThreadMarker::new().is_some_and(|mtm| {
        let scenes = UIApplication::sharedApplication(mtm).connectedScenes().allObjects();
        let scene = scenes.iter().find_map(|scene| scene.downcast::<UIWindowScene>().ok());
        scene.is_some_and(|scene| style(&scene.traitCollection()) == UIUserInterfaceStyle::Dark)
    })
}

/// Whether the app runs in the background; `false` off the main thread.
pub(crate) fn in_background() -> bool {
    MainThreadMarker::new()
        .is_some_and(|mtm| UIApplication::sharedApplication(mtm).applicationState() == UIApplicationState::Background)
}

/// The key window of the scene in the foreground.
pub(crate) fn key_window(mtm: MainThreadMarker) -> Option<Retained<UIWindow>> {
    let app = UIApplication::sharedApplication(mtm);
    app.connectedScenes()
        .allObjects()
        .iter()
        .filter(|scene| scene.activationState() == UISceneActivationState::ForegroundActive)
        .filter_map(|scene| scene.downcast::<UIWindowScene>().ok())
        .find_map(|scene| scene.windows().iter().find(|w| w.isKeyWindow()))
        .or_else(|| {
            #[expect(deprecated, reason = "an app without scenes has only the application's key window")]
            app.keyWindow()
        })
}

/// UIKit's text loupe ([`crate::Loupe`]): gone from the screen on drop.
#[derive(Debug)]
pub(crate) struct Loupe(Retained<UITextLoupeSession>);

impl Loupe {
    pub(crate) fn begin((x, y): (f64, f64)) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        // The class came with iOS 17: naming it on an older one would panic.
        AnyClass::get(c"UITextLoupeSession")?;
        let view = key_window(mtm)?.rootViewController()?.view()?;
        UITextLoupeSession::beginLoupeSessionAtPoint_fromSelectionWidgetView_inView(NSPoint { x, y }, None, &view)
            .map(Self)
    }

    pub(crate) fn follow(&self, (x, y): (f64, f64), caret: Option<[f64; 4]>) {
        let rect = |[x, y, width, height]: [f64; 4]| NSRect {
            origin: NSPoint { x, y },
            size: NSSize { width, height },
        };
        // `CGRectNull`: no caret shows.
        let none = [f64::INFINITY, f64::INFINITY, 0.0, 0.0];
        self.0
            .moveToPoint_withCaretRect_trackingCaret(NSPoint { x, y }, rect(caret.unwrap_or(none)), false);
    }
}

impl Drop for Loupe {
    fn drop(&mut self) {
        self.0.invalidate();
    }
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

/// Light or dark, as `traits` say.
#[expect(
    unsafe_code,
    reason = "reads a trait collection's interface style (ADR-0029, site 56)"
)]
fn style(traits: &UITraitCollection) -> UIUserInterfaceStyle {
    // SAFETY: a property getter with no argument. The header does not say
    // it is safe off the main thread; its one caller holds the main
    // thread's marker, and the scene that made `traits`.
    unsafe { traits.userInterfaceStyle() }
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
