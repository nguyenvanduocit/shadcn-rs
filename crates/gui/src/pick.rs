//! Choosing files with the system's chooser: macOS's open panel; on iOS the
//! Files picker or the Photos picker ([`Source`]). An effect with an
//! outcome, as an open is ([`crate::open`]): the chooser shows from the
//! platform thread, which it is handed with the frame's other requests
//! ([`take_pending`]), and the answer comes in a later turn ([`answered`])
//! through a port with the caller's context.

pub use gui_display::pick::{Picked, SOURCES, Source};

use crate::port::Port;

/// What a handed-on pick's caller is given once it ends.
type Answer = Box<dyn FnOnce(Picked)>;

static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("pick");

// A chooser waiting to be handed on is one plain value to its drain.
crate::engine::parts_whole!(Source);

crate::engine::engine_local! {
    /// Choosers to show, with the id their answer comes back under, handed
    /// to the platform thread as the frame's requests are.
    [Fresh] static PENDING: std::cell::RefCell<Vec<(u64, Source)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The answer each handed-on chooser waits for, by id.
    [Fresh] static WAITING: std::cell::RefCell<std::collections::BTreeMap<u64, Answer>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// Show the system's chooser for `source`; `answer` gets the paths chosen
/// (none when the user cancelled) with `context` once it closes. The paths
/// may be read; on iOS they are copies in the app's temporary folder. Inside
/// a fork (a check), under a closed window and in a replay no chooser shows
/// and no answer comes. macOS and iOS; elsewhere the answer says it is not
/// supported.
pub fn files<C: 'static>(source: Source, context: C, answer: Port<(Picked, C)>) {
    if crate::engine::forking()
        || matches!(crate::engine::admit(), crate::engine::Admission::Refuse)
        || crate::field::replay::active()
    {
        return;
    }
    let id = crate::engine::unique_id(&NEXT);
    WAITING.with(|w| {
        w.borrow_mut()
            .insert(id, Box::new(move |picked| answer.post((picked, context))))
    });
    PENDING.with(|p| p.borrow_mut().push((id, source)));
}

/// The choosers the platform thread is to be handed, oldest first, each
/// with the id to answer it under.
pub(crate) fn take_pending() -> Vec<(u64, Source)> {
    PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

/// The platform says what the chooser handed on under `id` gave: its answer
/// is given. One already answered, or unknown, is ignored.
pub(crate) fn answered(id: u64, picked: Picked) {
    if let Some(answer) = WAITING.with(|w| w.borrow_mut().remove(&id)) {
        answer(picked);
    }
}
