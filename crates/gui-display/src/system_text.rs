//! What macOS types into winit's view apart from keys: dictation, the emoji
//! panel ([`crate::takes_text`]).
//!
//! winit 0.30's view tells the system that it has nowhere to insert text, so
//! dictation does not start, and drops text inserted with nothing composed.
//! After text inserted outside a key press it waits for the key that would
//! have confirmed it, and swallows the next one (winit #4666, #3342). Four
//! methods of its class are wrapped, once per process:
//!
//! - `keyDown:` notes that a key press is running;
//! - `selectedRange` gives a caret, outside a key press, while an input takes
//!   text. Within one it is winit's own answer, none: with a caret there, a
//!   held letter opens the accent menu in place of repeating;
//! - `insertText:replacementRange:`, outside a key press and while an input
//!   takes text, goes through winit's own methods as a composition of that
//!   text, confirmed and cleared, so the events keep winit's order;
//! - `setMarkedText:selectedRange:replacementRange:` notes what is composed.
//!   Where the app ends a composition it types the text itself, and an input
//!   method that commits the same text late does not type it twice.
//!
//! Within a key press winit's methods run as they are. The caret is the end
//! of what is composed: the text around it is not told (ADR-0029, #1236).

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyClass, AnyObject, Method, MethodImplementation as _, Sel};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{NSEvent, NSView};
use objc2_foundation::{NSAttributedString, NSNotFound, NSRange, NSString, ns_string};

thread_local! {
    /// Whether the view is handling a key press.
    static PRESSED: Cell<bool> = const { Cell::new(false) };
    /// The views whose window has an input that takes text.
    static TAKING: RefCell<Vec<Weak<NSView>>> = const { RefCell::new(Vec::new()) };
    /// What the input method last composed.
    static COMPOSED: RefCell<String> = const { RefCell::new(String::new()) };
    /// The composition the app ended, until a key or another composition.
    static ENDED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Whether an input in `window` takes text ([`crate::takes_text`]).
pub(crate) fn takes(window: u64, takes: bool) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(view) = crate::macos::content_view(window, mtm) else {
        return;
    };
    if !wrapped(mtm) {
        return;
    }
    let mut taking: Vec<_> = TAKING.take();
    taking.retain(|v| v.load().is_some_and(|v| !std::ptr::eq(&raw const *v, &raw const *view)));
    if takes {
        taking.push(Weak::from_retained(&view));
    } else if composed(&view) > 0 {
        ENDED.set(Some(COMPOSED.take()));
    }
    TAKING.set(taking);
}

/// Whether text from the system goes to an input in `view` now: it takes
/// text, its window is there, and no key press is running.
fn takes_now(view: &AnyObject) -> bool {
    let taking = |v: &Weak<NSView>| {
        v.load()
            .is_some_and(|v| std::ptr::addr_eq(Retained::as_ptr(&v), view) && v.window().is_some())
    };
    !PRESSED.get() && TAKING.with_borrow(|views| views.iter().any(taking))
}

/// Wrap the four methods of winit's view class, once per process. Whether
/// they are: not where the class or one of its methods is missing or has
/// another signature (another winit), which is then as it was.
fn wrapped(_: MainThreadMarker) -> bool {
    static WRAPPED: OnceLock<bool> = OnceLock::new();
    *WRAPPED.get_or_init(|| AnyClass::get(c"WinitView").is_some_and(wrap))
}

fn wrap(class: &AnyClass) -> bool {
    let (press, caret) = (sel!(keyDown:), sel!(selectedRange));
    let insert = sel!(insertText:replacementRange:);
    let mark = sel!(setMarkedText:selectedRange:replacementRange:);
    // The class's own methods alone: `keyDown:` found on NSResponder is every view's.
    let own = |sel: Sel| class.instance_methods().iter().any(|m| m.name() == sel);
    let as_known = [press, caret, insert, mark].into_iter().all(own)
        && class.verify_sel::<(&NSEvent,), ()>(press).is_ok()
        && class.verify_sel::<(), NSRange>(caret).is_ok()
        && class.verify_sel::<(&AnyObject, NSRange), ()>(insert).is_ok()
        && class.verify_sel::<(&AnyObject, NSRange, NSRange), ()>(mark).is_ok()
        && class.verify_sel::<(), NSRange>(sel!(markedRange)).is_ok();
    if !as_known {
        return false;
    }
    let key_down: extern "C-unwind" fn(&'static AnyObject, Sel, &'static NSEvent) = key_down;
    let selected_range: extern "C-unwind" fn(&'static AnyObject, Sel) -> NSRange = selected_range;
    let insert_text: extern "C-unwind" fn(&'static AnyObject, Sel, &'static AnyObject, NSRange) = insert_text;
    let set_marked: extern "C-unwind" fn(&'static AnyObject, Sel, &'static AnyObject, NSRange, NSRange) = set_marked;
    // Each goes in under a name of ours, then trades places with winit's.
    let wraps = [
        (press, sel!(guiDisplayKeyDown:), key_down.__imp(), c"v@:@"),
        (
            caret,
            sel!(guiDisplaySelectedRange),
            selected_range.__imp(),
            c"{_NSRange=QQ}@:",
        ),
        (
            insert,
            sel!(guiDisplayInsertText:replacementRange:),
            insert_text.__imp(),
            c"v@:@{_NSRange=QQ}",
        ),
        (
            mark,
            sel!(guiDisplaySetMarkedText:selectedRange:replacementRange:),
            set_marked.__imp(),
            c"v@:@{_NSRange=QQ}{_NSRange=QQ}",
        ),
    ];
    let added = wraps
        .iter()
        .all(|(_, ours, imp, types)| crate::macos::add_method(class, *ours, *imp, types));
    let pairs = wraps.map(|(theirs, ours, ..)| class.instance_method(theirs).zip(class.instance_method(ours)));
    if !added || pairs.iter().any(Option::is_none) {
        return false;
    }
    for (theirs, ours) in pairs.into_iter().flatten() {
        trade(theirs, ours);
    }
    true
}

#[expect(unsafe_code, reason = "wraps a method of winit's view class (ADR-0029, site 57)")]
fn trade(theirs: &Method, ours: &Method) {
    // SAFETY: both are methods of the one class with the same signature:
    // `wrap` verified winit's, and added ours with it. Ours keeps the
    // contract of winit's: it calls it, or answers what NSTextInputClient
    // allows, a range or a text left out.
    unsafe { theirs.exchange_implementation(ours) };
}

/// winit's view's `keyDown:`: its own, noted as running.
extern "C-unwind" fn key_down(view: &AnyObject, _: Sel, event: &NSEvent) {
    /// Restores what was noted, as winit's `keyDown:` returns or unwinds.
    struct Before(bool);
    impl Drop for Before {
        fn drop(&mut self) {
            PRESSED.set(self.0);
        }
    }
    let _before = Before(PRESSED.replace(true));
    ENDED.set(None);
    winit_key_down(view, event);
}

/// winit's view's `selectedRange`: a caret where the system may insert text.
extern "C-unwind" fn selected_range(view: &AnyObject, _: Sel) -> NSRange {
    if takes_now(view) {
        NSRange::new(composed(view), 0)
    } else {
        winit_selected_range(view)
    }
}

/// winit's view's `setMarkedText:selectedRange:replacementRange:`: its own,
/// what is composed noted.
extern "C-unwind" fn set_marked(view: &AnyObject, _: Sel, text: &AnyObject, selected: NSRange, over: NSRange) {
    let composed = plain(text);
    if !composed.is_empty() {
        ENDED.set(None);
    }
    COMPOSED.set(composed);
    winit_set_marked_text(view, text, selected, over);
}

/// winit's view's `insertText:replacementRange:`: text the system inserts
/// outside a key press, as a composition of it that is confirmed.
extern "C-unwind" fn insert_text(view: &AnyObject, _: Sel, text: &AnyObject, over: NSRange) {
    if !takes_now(view) {
        return winit_insert_text(view, text, over);
    }
    let inserted = plain(text);
    // The app typed it as it ended the composition.
    let late = ENDED.take().is_some_and(|ended| ended == inserted);
    // winit's view drops a text that begins with a control character whole:
    // a line break said before the words is lost, the words are not.
    let words = inserted.trim_start_matches(char::is_control);
    if !late && !words.is_empty() {
        let words = NSString::from_str(words);
        // Always marked first: winit takes no text without, nor once the
        // input source changed under a composition.
        mark(view, &words);
        winit_insert_text(view, &words, over);
    }
    // winit's view waits for the key that confirmed it: there is none.
    mark(view, ns_string!(""));
}

/// The characters of a string or an attributed string.
fn plain(text: &AnyObject) -> String {
    let string = text.downcast_ref::<NSString>().map(ToString::to_string);
    let attributed = || Some(text.downcast_ref::<NSAttributedString>()?.string().to_string());
    string.or_else(attributed).unwrap_or_default()
}

/// The length of what `view` composes, in UTF-16 units.
fn composed(view: &AnyObject) -> usize {
    marked_range(view).length
}

/// Compose `text` in `view`, the caret at its start.
fn mark(view: &AnyObject, text: &NSString) {
    let nowhere = NSRange::new(usize::try_from(NSNotFound).unwrap_or(usize::MAX), 0);
    winit_set_marked_text(view, text, NSRange::new(0, 0), nowhere);
}

#[expect(
    unsafe_code,
    reason = "calls winit's own keyDown: from its wrapper (ADR-0029, site 58)"
)]
fn winit_key_down(view: &AnyObject, event: &NSEvent) {
    // SAFETY: winit's `keyDown:`, under our name since `trade`; `view` is
    // the receiver AppKit called with this event, on the main thread.
    unsafe { msg_send![view, guiDisplayKeyDown: event] }
}

#[expect(
    unsafe_code,
    reason = "calls winit's own selectedRange from its wrapper (ADR-0029, site 59)"
)]
fn winit_selected_range(view: &AnyObject) -> NSRange {
    // SAFETY: as site 58; no argument, an NSRange returned.
    unsafe { msg_send![view, guiDisplaySelectedRange] }
}

#[expect(
    unsafe_code,
    reason = "calls winit's own insertText: from the wrappers (ADR-0029, site 60)"
)]
fn winit_insert_text(view: &AnyObject, text: &AnyObject, over: NSRange) {
    // SAFETY: as site 58; `text` is an NSString, or the string or
    // attributed string AppKit gave the wrapper.
    unsafe { msg_send![view, guiDisplayInsertText: text, replacementRange: over] }
}

#[expect(
    unsafe_code,
    reason = "calls winit's own setMarkedText: from the wrappers (ADR-0029, site 61)"
)]
fn winit_set_marked_text(view: &AnyObject, text: &AnyObject, selected: NSRange, over: NSRange) {
    // SAFETY: as site 60.
    unsafe { msg_send![view, guiDisplaySetMarkedText: text, selectedRange: selected, replacementRange: over] }
}

#[expect(unsafe_code, reason = "reads what winit's view composes (ADR-0029, site 62)")]
fn marked_range(view: &AnyObject) -> NSRange {
    // SAFETY: `view` is winit's, whose method has this signature (`wrap`).
    unsafe { msg_send![view, markedRange] }
}
