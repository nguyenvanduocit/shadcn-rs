//! The on-screen keyboard. On a phone or tablet the system draws its
//! keyboard over the bottom of the app's window when a text field takes
//! the input; the app keeps what is typed into in sight by leaving that
//! much of the window free. [`watch_keyboard`] tells how far the keyboard
//! reaches up from the bottom of the screen each time that changes (iOS:
//! `UIKeyboardWillChangeFrameNotification`, which comes as it shows, hides
//! and changes height).
//!
//! Elsewhere the keyboard is a device apart from the screen: there is
//! nothing to watch, and the function says `None`.

/// Changes of the on-screen keyboard, told while this lives
/// ([`watch_keyboard`]).
pub struct KeyboardWatch {
    #[cfg(target_os = "ios")]
    _observer: crate::ios::Keyboard,
}

/// Tell `on` how many points of the screen the on-screen keyboard covers
/// from its bottom edge, each time that changes (0 once it hides), on the
/// main thread, while the returned value lives. `None` off the main thread
/// and where no keyboard is drawn over the window (everywhere but iOS).
#[must_use]
pub fn watch_keyboard(on: impl Fn(f64) + Send + Sync + 'static) -> Option<KeyboardWatch> {
    #[cfg(target_os = "ios")]
    {
        crate::ios::watch_keyboard(std::sync::Arc::new(on)).map(|o| KeyboardWatch { _observer: o })
    }
    #[cfg(not(target_os = "ios"))]
    {
        let _ = on;
        None
    }
}
