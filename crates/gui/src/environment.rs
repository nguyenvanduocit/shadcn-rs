//! What the platform says of where the app shows, as signals the UI thread
//! reads (tracked): whether its window can be seen (`visibilitychange`),
//! its size, whether the user asked for reduced motion
//! (`prefers-reduced-motion`; a carousel pauses its rotation by it), and
//! whether the system is in dark mode (`prefers-color-scheme`).
//! A window's size and visibility are its own (the current window's,
//! `crate::focus::window_signals`); reduced motion and dark mode are the
//! user's, one for the app. The engine owns them: each is written in a commit step
//! (`engine::commit`), never by hand, and a step is part of a turn
//! (`engine::Turn`): the platform's writes go through its window's turn
//! (`Pipeline::told`); the public setters, a test's, open one of the
//! current window when none runs.

use crate::engine::{Owned, Turn, commit, in_turn};

crate::engine::engine_local! {
    [Shared("a handle made live; the value is the reactive arena's, which forks")] static REDUCED: Owned<bool> = Owned::labeled("reduced motion", false);
    [Shared("a handle made live; the value is the reactive arena's, which forks")] static DARK: Owned<bool> = Owned::labeled("dark mode", false);
    [Shared("a handle made live; the value is the reactive arena's, which forks")] static TOUCH: Owned<bool> = Owned::labeled("touch primary", cfg!(any(target_os = "ios", target_os = "android")));
}

/// The device is pointed at with a finger first (a phone or a tablet), as
/// CSS `pointer: coarse` and Android's `Configuration.touchscreen` tell.
/// Focusing a text field there raises the on-screen keyboard over the
/// window, so an app leaves fields unfocused until they are tapped
/// (tracked).
#[must_use]
pub fn touch_primary() -> bool {
    TOUCH.with(|t| t.get())
}

/// The app runs as on a device pointed at with a finger first (or not), for
/// a test or a preview of a phone on a desktop: part of the turn under way,
/// or a turn of its own.
pub fn set_touch_primary(touch: bool) {
    let owned = TOUCH.with(|t| *t);
    in_turn(|t| commit(t, |c| owned.put(touch, c)));
}

/// The current window's size in logical pixels, once the platform has
/// said (tracked): what a node's box is on screen within.
#[must_use]
pub fn window_size() -> Option<(f32, f32)> {
    crate::focus::window_signals().size.get()
}

/// The current window is `size` logical pixels: part of the turn under
/// way, or a turn of its own.
pub fn set_window_size(size: (f32, f32)) {
    in_turn(|t| put_window_size(t, size));
}

/// The current window is `size` logical pixels, in the turn `t`.
pub(crate) fn put_window_size(t: &Turn, size: (f32, f32)) {
    // Under a closed window's code after its close, no window (D083).
    let Some(s) = crate::focus::window_signals_to_write() else {
        return;
    };
    commit(t, |c| s.size.put(Some(size), c));
}

/// Whether the current window can be seen: not minimised or covered
/// (tracked).
#[must_use]
pub fn window_visible() -> bool {
    crate::focus::window_signals().visible.get()
}

/// Where the current window's close, minimize and zoom buttons are over the
/// app, in logical pixels from its top-left corner (tracked): only under a
/// transparent title bar ([`crate::window::TitleBar`]), and not in full
/// screen. A header that runs up beside them starts after their right edge
/// and centres on their line.
#[must_use]
pub fn window_buttons() -> Option<crate::Bounds> {
    crate::focus::window_signals().window_buttons.get()
}

/// The current window's buttons are at `at` (or it shows none over the
/// app), in the turn `t`.
pub(crate) fn put_window_buttons(t: &Turn, at: Option<crate::Bounds>) {
    // Under a closed window's code after its close, no window (D083).
    let Some(s) = crate::focus::window_signals_to_write() else {
        return;
    };
    commit(t, |c| s.window_buttons.put(at, c));
}

/// What of the current window the system draws over, in logical pixels
/// from each edge (tracked): a phone's status bar, notch and home
/// indicator. `None` where nothing is; content that must stay readable and
/// pressable is padded by it, as CSS `env(safe-area-inset-*)`. While the
/// on-screen keyboard shows, the window is laid out above it and the
/// bottom inset is what the keyboard leaves of it, `max(0, inset -
/// keyboard)` (Flutter's `MediaQueryData.padding`): usually none.
#[must_use]
pub fn safe_area() -> Option<crate::Edges<f32>> {
    crate::focus::window_signals().safe_area.get()
}

/// The system draws over the current window's `insets`, in the turn `t`.
pub(crate) fn put_safe_area(t: &Turn, insets: Option<crate::Edges<f32>>) {
    // Under a closed window's code after its close, no window (D083).
    let Some(s) = crate::focus::window_signals_to_write() else {
        return;
    };
    commit(t, |c| s.safe_area.put(insets, c));
}

/// Points of the window's bottom the on-screen keyboard covers (tracked):
/// 0 while it is hidden and where there is none. The window is already laid
/// out above it, so content needs it only to know the keyboard is there
/// (as Flutter's `MediaQueryData.viewInsets`).
#[must_use]
pub fn keyboard_inset() -> f32 {
    crate::focus::window_signals().keyboard.get()
}

/// The on-screen keyboard covers `points` of the current window's bottom,
/// in the turn `t`.
pub(crate) fn put_keyboard_inset(t: &Turn, points: f32) {
    // Under a closed window's code after its close, no window (D083).
    let Some(s) = crate::focus::window_signals_to_write() else {
        return;
    };
    commit(t, |c| s.keyboard.put(points, c));
}

/// Files another app drags are over the current window (tracked), from
/// when they come over it until they are dropped or taken away: a drop
/// target can show it takes them ([`crate::Div::on_drop_files`]). The
/// platform tells no place while they are dragged, only at the drop.
#[must_use]
pub fn files_hovering() -> bool {
    crate::focus::window_signals().files.get()
}

/// Files are (or are no longer) dragged over the current window: part of
/// the turn under way, or a turn of its own.
pub(crate) fn set_files_hovering(on: bool) {
    in_turn(|t| put_files_hovering(t, on));
}

/// Files are (or are no longer) dragged over the current window, in the
/// turn `t`.
fn put_files_hovering(t: &Turn, on: bool) {
    // Under a closed window's code after its close, no window (D083).
    let Some(s) = crate::focus::window_signals_to_write() else {
        return;
    };
    commit(t, |c| s.files.put(on, c));
}

/// Whether motion is reduced (tracked).
#[must_use]
pub fn reduced_motion() -> bool {
    REDUCED.with(|r| r.get())
}

/// Whether the system is in dark mode, as CSS `prefers-color-scheme: dark`
/// (tracked). macOS, iOS and Windows say; elsewhere it is `false`. The
/// platform tells it before the first frame, after the app's own setup ran:
/// a binding reads it right, a read made once in the setup does not.
#[must_use]
pub fn dark_mode() -> bool {
    DARK.with(|d| d.get())
}

/// The system is in dark mode (or not): part of the turn under way, or a
/// turn of its own.
pub fn set_dark_mode(dark: bool) {
    in_turn(|t| put_dark_mode(t, dark));
}

/// The system is in dark mode (or not), in the turn `t`.
pub(crate) fn put_dark_mode(t: &Turn, dark: bool) {
    let d = DARK.with(|d| *d);
    commit(t, |c| d.put(dark, c));
}

/// The platform told the current window can (or cannot) be seen: part of
/// the turn under way, or a turn of its own.
pub fn set_window_visible(visible: bool) {
    in_turn(|t| put_window_visible(t, visible));
}

/// The current window can (or cannot) be seen, in the turn `t`.
pub(crate) fn put_window_visible(t: &Turn, visible: bool) {
    // Under a closed window's code after its close, no window (D083).
    let Some(s) = crate::focus::window_signals_to_write() else {
        return;
    };
    commit(t, |c| s.visible.put(visible, c));
}

/// The app runs with motion reduced (or not): part of the turn under way,
/// or a turn of its own.
pub fn set_reduced_motion(reduced: bool) {
    in_turn(|t| put_reduced_motion(t, reduced));
}

/// The app runs with motion reduced (or not), in the turn `t`.
pub(crate) fn put_reduced_motion(t: &Turn, reduced: bool) {
    let r = REDUCED.with(|r| *r);
    commit(t, |c| r.put(reduced, c));
}
