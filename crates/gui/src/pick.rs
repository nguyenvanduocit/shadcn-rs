//! Choosing files with the system's chooser ([`files`]: macOS's open panel;
//! on iOS the Files picker or the Photos picker, [`Source`]), and where to
//! save one ([`save`]: macOS's save panel). An effect with an outcome, as an
//! open is ([`crate::open`]): the chooser shows from the platform thread,
//! which it is handed with the frame's other requests ([`take_pending`]),
//! and the answer comes in a later turn ([`answered`]) through a port with
//! the caller's context.

use std::path::{Path, PathBuf};

pub(crate) use gui_display::pick::Ask;
pub use gui_display::pick::{Picked, SOURCES, Source};

use crate::port::Port;

/// Where the user chose to save a file; `None` when they cancelled. `Err`
/// when no chooser could show.
pub type Saved = Result<Option<PathBuf>, String>;

/// What a handed-on pick's caller is given once it ends.
type Answer = Box<dyn FnOnce(Picked)>;

static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("pick");

// A chooser waiting to be handed on is one plain value to its drain.
crate::engine::parts_whole!(Ask);

crate::engine::engine_local! {
    /// Choosers to show, with the id their answer comes back under, handed
    /// to the platform thread as the frame's requests are.
    [Fresh] static PENDING: std::cell::RefCell<Vec<(u64, Ask)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The answer each handed-on chooser waits for, by id.
    [Fresh] static WAITING: std::cell::RefCell<std::collections::BTreeMap<u64, Answer>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// Show the system's chooser for `source`; `answer` gets the paths chosen
/// (none when the user cancelled) with `context` once it closes. The paths
/// may be read; on iOS they are copies in the app's temporary folder. Inside
/// a fork (a check), under a closed window and in a replay no chooser shows
/// and no answer comes. macOS, iOS and a browser; elsewhere the answer says it is
/// not supported.
pub fn files<C: 'static>(source: Source, context: C, answer: Port<(Picked, C)>) {
    ask(
        Ask::Files(source),
        Box::new(move |picked| answer.post((picked, context))),
    );
}

/// Ask the user where to save a file, with `name` suggested for it (with its
/// extension); `answer` gets the path chosen (`None` when they cancelled)
/// with `context` once the chooser closes. Writing the file is the app's: the
/// chooser has already asked before a file there is replaced. Inside a fork (a
/// check), under a closed window and in a replay no chooser shows and no
/// answer comes. macOS, and a browser, which chooses the
/// folder itself; elsewhere the answer says it is not supported.
pub fn save<C: 'static>(name: impl Into<String>, context: C, answer: Port<(Saved, C)>) {
    ask(
        Ask::Save(name.into()),
        Box::new(move |picked| {
            let saved = picked.map(|paths| paths.into_iter().next());
            answer.post((saved, context));
        }),
    );
}

/// How long the file at `path` is, which the user handed the app: chosen here, dropped or pasted. A folder is an error.
///
/// # Errors
/// Where the file cannot be looked at.
pub fn len(path: &Path) -> std::io::Result<u64> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let known = std::fs::metadata(path)?;
        if known.is_file() {
            Ok(known.len())
        } else {
            Err(std::io::ErrorKind::IsADirectory.into())
        }
    }
    #[cfg(target_arch = "wasm32")]
    crate::web::files::len(path)
}

/// The bytes of the file at `path`, which the user handed the app: chosen here, dropped or pasted. Blocks on the disk.
/// A browser gives a page the file alone, no path: the page holds it under one of its own until it is read, once.
///
/// # Errors
/// Where the file cannot be read.
pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read(path)
    }
    #[cfg(target_arch = "wasm32")]
    crate::web::files::read(path)
}

/// Write `bytes` where [`save`] said. Blocks on the disk. In a browser it is a download with that name.
///
/// # Errors
/// Where the file cannot be written.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::write(path, bytes)
    }
    #[cfg(target_arch = "wasm32")]
    crate::web::files::write(path, bytes)
}

/// Have the platform thread show the chooser for `ask`, and `answer` given
/// what it gave.
fn ask(ask: Ask, answer: Answer) {
    if crate::engine::forking()
        || matches!(crate::engine::admit(), crate::engine::Admission::Refuse)
        || crate::field::replay::active()
    {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let id = crate::engine::unique_id(&NEXT);
        WAITING.with(|w| w.borrow_mut().insert(id, answer));
        PENDING.with(|p| p.borrow_mut().push((id, ask)));
    }
    // A browser shows a chooser only while the page answers a press.
    #[cfg(target_arch = "wasm32")]
    {
        let mut once = Some(answer);
        let tx = crate::mailbox(move |picked| {
            if let Some(answer) = once.take() {
                answer(picked);
            }
        });
        crate::web::files::pick(ask, move |picked| {
            tx.send(picked).ok();
        });
    }
}

/// The choosers the platform thread is to be handed, oldest first, each
/// with the id to answer it under.
pub(crate) fn take_pending() -> Vec<(u64, Ask)> {
    PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

/// The platform says what the chooser handed on under `id` gave: its answer
/// is given. One already answered, or unknown, is ignored.
pub(crate) fn answered(id: u64, picked: Picked) {
    if let Some(answer) = WAITING.with(|w| w.borrow_mut().remove(&id)) {
        answer(picked);
    }
}
