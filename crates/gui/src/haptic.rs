//! What a finger feels as it selects: the phone's own tick (iOS's
//! `UISelectionFeedbackGenerator`), asked for here and played by the platform
//! thread with the frame's other requests ([`take_pending`]). Where a device
//! has none, nothing happens.

crate::engine::engine_local! {
    /// Whether a tick is due: several in one frame are felt as one.
    [Fresh] static PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Tick once: what the finger selects has changed.
pub(crate) fn selection() {
    PENDING.with(|p| p.set(true));
}

/// Whether the platform thread is to tick now.
pub(crate) fn take_pending() -> bool {
    PENDING.with(|p| p.replace(false))
}
