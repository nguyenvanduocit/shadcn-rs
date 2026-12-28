//! The application as the OS tells it apart from its windows: whether it
//! is the active application, and the user asking it to reopen.
//!
//! **Active.** On macOS a window can be the key window of an application
//! that is not active: one launched in the background (`open -g`) still
//! has its window made key as it shows, and the system tells the window it
//! became key though the user types elsewhere. Whether the user works in
//! the window is the window being key *and* the application being active;
//! [`app_active`] reads the second, [`watch_activity`] tells each change
//! (`NSApplicationDidBecomeActiveNotification` and its resign twin).
//!
//! **Reopen.** A click on the Dock icon of a running application asks it
//! to reopen (the `rapp` Apple Event, which AppKit turns into the
//! delegate's `applicationShouldHandleReopen:hasVisibleWindows:`). The
//! toolkit owns the application's delegate, so [`on_reopen`] takes the
//! event itself, from the Apple Event manager: once installed, the handler
//! stays for the life of the process, and AppKit's own reopen (bringing a
//! minimized window back) is no longer done, so the caller does it.
//!
//! Elsewhere there is no application apart from its windows: a window's
//! focus is the whole of it, and nothing asks to reopen; the functions say
//! `None`.

/// Changes of whether the application is active, told while this lives
/// ([`watch_activity`]).
pub struct AppActivity {
    #[cfg(target_os = "macos")]
    _observers: crate::macos::Activity,
}

/// Whether the application is the active one (macOS: `NSApp.isActive`).
/// `None` off the main thread, and where the OS has no application
/// activity apart from its windows' focus (everywhere but macOS).
#[must_use]
pub fn app_active() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::app_active()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Whether iOS shows the app in dark mode (its scene's
/// `userInterfaceStyle`). `false` off the main thread.
#[cfg(target_os = "ios")]
#[must_use]
pub fn dark_mode() -> bool {
    crate::ios::dark_mode()
}

/// Whether iOS runs the app in the background (`applicationState`), where it
/// may also launch it. `false` off the main thread.
#[cfg(target_os = "ios")]
#[must_use]
pub fn in_background() -> bool {
    crate::ios::in_background()
}

/// How soon a press follows the last to be a double click, as the user set
/// it for the system (macOS: `NSEvent.doubleClickInterval`). `None` where it
/// is not read.
#[must_use]
pub fn double_click_time() -> Option<std::time::Duration> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::double_click_time()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Tell the input method to let go of what it is composing, on the main
/// thread (macOS: `NSTextInputContext.discardMarkedText`): the app typed or
/// dropped it itself. Nothing elsewhere.
pub fn discard_marked_text() {
    #[cfg(target_os = "macos")]
    crate::macos::discard_marked_text();
}

/// Whether an input in `window` (by the key winit's `WindowId` has) takes
/// text from the system, on the main thread. While one does, what macOS
/// types apart from keys goes to it: dictation, the emoji panel. Told again
/// for each window that opens; until then, and elsewhere, nothing changes.
pub fn takes_text(window: u64, takes: bool) {
    #[cfg(target_os = "macos")]
    crate::system_text::takes(window, takes);
    #[cfg(not(target_os = "macos"))]
    let _elsewhere = (window, takes);
}

/// Play the device's tick for a selection that changed (iOS:
/// `UISelectionFeedbackGenerator`), on the main thread. Nothing elsewhere.
pub fn selection_haptic() {
    #[cfg(target_os = "ios")]
    crate::ios::selection_haptic();
}

/// Tell `on` each time the application becomes active (`true`) or stops
/// being active (`false`), on the main thread, while the returned value
/// lives. `None` where there is nothing to watch (as [`app_active`]).
#[must_use]
pub fn watch_activity(on: impl Fn(bool) + Send + Sync + 'static) -> Option<AppActivity> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::watch_activity(std::sync::Arc::new(on)).map(|o| AppActivity { _observers: o })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = on;
        None
    }
}

/// Reopen requests (a click on the Dock icon) go to its handler while this
/// lives ([`on_reopen`]); dropped, they do nothing.
pub struct Reopen {
    #[cfg(target_os = "macos")]
    _handler: crate::macos::Reopen,
}

/// Call `on` on the main thread each time the user asks the running
/// application to reopen (macOS: a click on its Dock icon, `open` of it
/// again), while the returned value lives; the latest one made gets them.
/// Called on the main thread once the application has finished launching
/// (AppKit installs its own handler as it launches). `None` off the main
/// thread and where nothing asks to reopen (everywhere but macOS).
#[must_use]
pub fn on_reopen(on: impl Fn() + 'static) -> Option<Reopen> {
    #[cfg(target_os = "macos")]
    {
        crate::macos::on_reopen(std::rc::Rc::new(on)).map(|h| Reopen { _handler: h })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = on;
        None
    }
}
