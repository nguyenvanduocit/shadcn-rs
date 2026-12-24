//! The system's magnifier over text a finger selects ([`Loupe`]).

/// The magnifier, on screen while this lives (iOS 17: `UITextLoupeSession`).
/// It belongs to the main thread.
#[derive(Debug)]
pub struct Loupe {
    #[cfg(target_os = "ios")]
    session: crate::ios::Loupe,
}

impl Loupe {
    /// Show it for a finger at `at`, in points from the corner of the key
    /// window. `None` off the main thread, with no such window, and where the
    /// system has none (everywhere but iOS 17 and later).
    #[must_use]
    pub fn begin(at: (f64, f64)) -> Option<Self> {
        #[cfg(target_os = "ios")]
        {
            crate::ios::Loupe::begin(at).map(|session| Self { session })
        }
        #[cfg(not(target_os = "ios"))]
        {
            let _elsewhere = at;
            None
        }
    }

    /// The finger is at `at`, and what it moves at `caret` (its corner and
    /// its size), if that shows.
    pub fn follow(&self, at: (f64, f64), caret: Option<[f64; 4]>) {
        #[cfg(target_os = "ios")]
        self.session.follow(at, caret);
        #[cfg(not(target_os = "ios"))]
        let _elsewhere = (at, caret);
    }
}
