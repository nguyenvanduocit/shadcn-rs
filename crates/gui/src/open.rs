//! Opening a URL with the system's handler for it: a web page in the
//! default browser, `mailto:` in the mail app (ADR-0028, "The outbox"). An
//! effect with an outcome, as a clipboard write is: the answer comes back
//! through a port with the caller's context.
//!
//! macOS opens it from the UI thread (`NSWorkspace` is thread-safe) and
//! answers at once. iOS opens URLs from the main thread only: the URL is
//! handed to the platform thread with the frame's other requests
//! ([`take_pending`]), and the answer comes in a later turn, once UIKit says
//! how the open went ([`answered`]).

use crate::port::Port;

/// How an open ended: `Ok`, or why it did not, said.
pub type Opened = Result<(), String>;

/// What a handed-on open's caller is given once it ends.
#[cfg(target_os = "ios")]
type Answer = Box<dyn FnOnce(Opened)>;

#[cfg(target_os = "ios")]
static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("open");

#[cfg(target_os = "ios")]
crate::engine::engine_local! {
    /// URLs to open, with the id their answer comes back under, handed to
    /// the platform thread as the frame's requests are.
    [Fresh] static PENDING: std::cell::RefCell<Vec<(u64, String)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The answer each handed-on URL waits for, by id.
    [Fresh] static WAITING: std::cell::RefCell<std::collections::BTreeMap<u64, Answer>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// Open `url` with the system's handler for it; `answer` gets how it ended
/// with `context`. Inside a fork (a check), under a closed window and in a
/// replay nothing is opened and no answer comes. macOS, iOS and a browser; elsewhere
/// the answer says it is not supported.
pub fn url<C: 'static>(url: String, context: C, answer: Port<(Opened, C)>) {
    if crate::engine::forking()
        || matches!(crate::engine::admit(), crate::engine::Admission::Refuse)
        || crate::field::replay::active()
    {
        return;
    }
    platform(url, move |opened| answer.post((opened, context)));
}

/// Show the file at `path` selected in the system's file manager (the
/// Finder); `answer` gets how it ended with `context`. The same rules as
/// [`url`]: nothing is shown inside a fork, under a closed window or in a
/// replay. macOS only; elsewhere the answer says it is not supported.
pub fn reveal<C: 'static>(path: std::path::PathBuf, context: C, answer: Port<(Opened, C)>) {
    if crate::engine::forking()
        || matches!(crate::engine::admit(), crate::engine::Admission::Refuse)
        || crate::field::replay::active()
    {
        return;
    }
    #[cfg(target_os = "macos")]
    let opened = {
        gui_display::reveal(&path);
        Ok(())
    };
    #[cfg(not(target_os = "macos"))]
    let opened = Err(format!(
        "showing {} is not supported on this system yet",
        path.display()
    ));
    answer.post((opened, context));
}

/// The URLs to open the platform thread is to be handed, oldest first, each
/// with the id to answer it under.
pub(crate) fn take_pending() -> Vec<(u64, String)> {
    #[cfg(target_os = "ios")]
    {
        PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()))
    }
    #[cfg(not(target_os = "ios"))]
    {
        Vec::new()
    }
}

/// The platform says how the open handed on under `id` went: its answer is
/// given. One already answered, or unknown, is ignored.
pub(crate) fn answered(id: u64, opened: Opened) {
    #[cfg(target_os = "ios")]
    if let Some(answer) = WAITING.with(|w| w.borrow_mut().remove(&id)) {
        answer(opened);
    }
    #[cfg(not(target_os = "ios"))]
    drop((id, opened));
}

#[cfg(target_os = "macos")]
fn platform(url: String, answer: impl FnOnce(Opened) + 'static) {
    gui_display::open_url(&url, answer);
}

#[cfg(target_os = "ios")]
fn platform(url: String, answer: impl FnOnce(Opened) + 'static) {
    let id = crate::engine::unique_id(&NEXT);
    WAITING.with(|w| w.borrow_mut().insert(id, Box::new(answer)));
    PENDING.with(|p| p.borrow_mut().push((id, url)));
}

/// A browser opens it only while the page answers a press, and tells a page nothing of what it opened.
#[cfg(target_arch = "wasm32")]
fn platform(url: String, answer: impl FnOnce(Opened) + 'static) {
    let opened = web_sys::window()
        .ok_or_else(|| "missing browser window".to_owned())
        .and_then(|w| {
            w.open_with_url_and_target_and_features(&url, "_blank", "noopener,noreferrer")
                .map_err(|e| format!("the browser refused {url}: {e:?}"))
        });
    answer(opened.map(drop));
}

#[cfg(not(any(target_os = "macos", target_os = "ios", target_arch = "wasm32")))]
fn platform(url: String, answer: impl FnOnce(Opened) + 'static) {
    answer(Err(format!("opening {url} is not supported on this system yet")));
}
