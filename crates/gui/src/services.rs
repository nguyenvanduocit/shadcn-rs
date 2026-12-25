//! What the system is asked to do with what is selected: look it up or share
//! it, from the text menu, or let it be dragged out
//! (`gui_display::services`). An effect with no outcome: the
//! system shows its own panel, from the platform thread, which is handed what
//! is asked with the frame's other requests ([`take_pending`]).

use crate::geometry::Bounds;

/// What to do with the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    /// Show what the dictionary has of it.
    LookUp,
    /// Let the user send it on.
    Share,
    /// Take it along with the pointer, to where it is dropped.
    Drag,
}

/// One thing asked of the system.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct Asked {
    /// What to do with it.
    pub service: Service,
    /// The text; with nothing blank around it, but for a drag.
    pub text: String,
    /// Where it stands in the window.
    pub at: Bounds,
}

impl std::fmt::Debug for Asked {
    /// Without the text: it is the user's.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asked")
            .field("service", &self.service)
            .field("bytes", &self.text.len())
            .field("at", &self.at)
            .finish()
    }
}

// One request is one plain value to its drain.
crate::engine::parts_whole!(Asked);

crate::engine::engine_local! {
    /// What is asked since the platform thread was last handed it.
    [Fresh] static PENDING: std::cell::RefCell<Vec<Asked>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Ask `service` for `text`, which stands at `at`. Nothing is asked inside a
/// fork (a check), under a closed window or in a replay.
pub(crate) fn ask(service: Service, text: &str, at: Bounds) {
    if crate::engine::forking()
        || matches!(crate::engine::admit(), crate::engine::Admission::Refuse)
        || crate::field::replay::active()
    {
        return;
    }
    let text = if service == Service::Drag { text } else { text.trim() };
    let text = text.to_owned();
    PENDING.with(|p| p.borrow_mut().push(Asked { service, text, at }));
}

/// What the platform thread is to ask the system, oldest first.
pub(crate) fn take_pending() -> Vec<Asked> {
    PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()))
}
