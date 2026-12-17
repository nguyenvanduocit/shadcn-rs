//! The on-screen keyboard. On a phone or tablet the system draws its
//! keyboard over the app's window when a text field takes the input; the
//! app keeps what is typed into in sight by leaving free what it covers.
//! [`watch_keyboard`] tells where the keyboard is on the screen each time
//! that changes (iOS: `UIKeyboardWillChangeFrameNotification`, which comes
//! as it shows, hides, changes height, docks and floats); what of a window
//! it covers is the window's to work out from its own frame.
//!
//! Elsewhere the keyboard is a device apart from the screen: there is
//! nothing to watch, and the function says `None`.

/// Where the on-screen keyboard is: its edges in points, in the screen's
/// coordinate space (y down from the screen's top). Hidden, it lies below
/// the screen; floating or undocked (an iPad's), its bottom is above the
/// screen's, and it may lie beside a window rather than over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyboardFrame {
    /// The keyboard's left edge.
    pub left: f64,
    /// The keyboard's top edge.
    pub top: f64,
    /// The keyboard's right edge.
    pub right: f64,
    /// The keyboard's bottom edge.
    pub bottom: f64,
}

/// Changes of the on-screen keyboard, told while this lives
/// ([`watch_keyboard`]).
pub struct KeyboardWatch {
    #[cfg(target_os = "ios")]
    _observer: crate::ios::Keyboard,
}

/// Tell `on` the on-screen keyboard's frame each time it changes, on the
/// main thread, while the returned value lives. `None` off the main thread
/// and where no keyboard is drawn over the window (everywhere but iOS).
#[must_use]
pub fn watch_keyboard(on: impl Fn(KeyboardFrame) + Send + Sync + 'static) -> Option<KeyboardWatch> {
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
