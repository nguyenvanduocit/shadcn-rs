//! The system clipboard, for text and pasted images (ADR-0028, "The
//! outbox"): on macOS and iOS the system pasteboard (`gui_display::
//! pasteboard`), web uses browser text events and the Clipboard API, elsewhere arboard.
//!
//! Writing is an effect with an outcome, so it is confirm-then-act: the
//! answer comes back through a port with the caller's context, and nothing
//! depends on a returned `bool` (a cut deletes only what the answer says was
//! copied, and only if it is still there). Reading is an input, not an
//! effect: [`paste`] stays a synchronous read.

use crate::port::Port;

/// How a write ended: `Ok`, or the system's error, said.
pub type Wrote = Result<(), String>;

/// Put `text` on the clipboard; `answer` gets how it ended with `context`
/// (live, in the same turn). Inside a fork (a check) nothing is written and
/// no answer comes: a check has no effect on the outside world.
pub fn write<C: 'static>(text: String, context: C, answer: Port<(Wrote, C)>) {
    answered(text, context, move |wrote, context| answer.post((wrote, context)));
}

/// [`write`], its answer given to `answer` rather than posted: the engine's
/// own text field (copy and cut, `interact.rs`), which has no scope to own
/// a port. The same rule: inside a fork nothing is written and no answer
/// comes; the browser answers on completion, native platforms during the call.
pub(crate) fn answered<C: 'static>(text: String, context: C, answer: impl FnOnce(Wrote, C) + 'static) {
    // Refused too (D083): a closed window's code after its close writes
    // nothing to the outside world, and no answer comes.
    if crate::engine::forking() || matches!(crate::engine::admit(), crate::engine::Admission::Refuse) {
        return;
    }
    if crate::field::replay::active() {
        answer(Ok(()), context);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    answer(platform::set_text(text), context);
    #[cfg(target_arch = "wasm32")]
    {
        // Cut must only delete after writeText resolves, in the owning window.
        let mut once = Some((answer, context));
        let tx = crate::mailbox(move |result| {
            if let Some((answer, context)) = once.take() {
                answer(result, context);
            }
        });
        wasm_bindgen_futures::spawn_local(async move {
            tx.send(platform::set_text(text).await).ok();
        });
    }
}

/// The clipboard's text, if it holds any: an input read.
#[must_use]
pub fn paste() -> Option<String> {
    if let Some(text) = crate::field::replay::read_paste() {
        return text;
    }
    let text = platform::text();
    crate::field::paste(text.as_deref());
    text
}

/// An image on the clipboard: an encoded file and its MIME type, the types
/// a browser's clipboard offers (`image/png`, and on iOS `image/jpeg` as
/// Photos copies it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// The encoded file.
    pub bytes: Vec<u8>,
    /// Its MIME type.
    pub mime: &'static str,
}

/// The clipboard's image, if it holds one: an input read, as [`paste`].
/// iOS asks the user before an app reads what another app copied, so call
/// it for a paste the user asked for. macOS and iOS only; `None` elsewhere.
#[must_use]
pub fn paste_image() -> Option<Image> {
    if let Some(image) = crate::field::replay::read_paste_image() {
        return image;
    }
    let image = platform::image();
    crate::field::paste_image(image.as_ref());
    image
}

/// The files on the clipboard (what Finder copies), as paths, if it holds
/// any: an input read, as [`paste`]. A copied file also puts its icon and
/// name on the clipboard, so read this before [`paste_image`] and [`paste`].
/// macOS only; `None` elsewhere.
#[must_use]
pub fn paste_files() -> Option<Vec<std::path::PathBuf>> {
    if let Some(files) = crate::field::replay::read_paste_files() {
        return files;
    }
    let files = platform::files();
    crate::field::paste_files(files.as_deref());
    files
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod platform {
    use gui_display::pasteboard;

    pub(super) fn set_text(text: String) -> super::Wrote {
        if pasteboard::set_text(&text) {
            Ok(())
        } else {
            Err("the pasteboard refused the text".to_owned())
        }
    }

    pub(super) fn text() -> Option<String> {
        pasteboard::text()
    }

    pub(super) fn image() -> Option<super::Image> {
        pasteboard::image().map(|(bytes, mime)| super::Image { bytes, mime })
    }

    pub(super) fn files() -> Option<Vec<std::path::PathBuf>> {
        pasteboard::files()
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios", target_arch = "wasm32")))]
mod platform {
    pub(super) fn set_text(text: String) -> super::Wrote {
        arboard::Clipboard::new()
            .and_then(|mut c| c.set_text(text))
            .map_err(|e| e.to_string())
    }

    pub(super) fn text() -> Option<String> {
        arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok()
    }

    /// Not read here yet: arboard reads images only through the `image`
    /// crate, a weight no app on these systems has asked for.
    pub(super) fn image() -> Option<super::Image> {
        None
    }

    pub(super) fn files() -> Option<Vec<std::path::PathBuf>> {
        None
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) mod platform {
    crate::engine::engine_local! {
        [Fresh] pub(crate) static PASTE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
        [Fresh] pub(crate) static FILES: std::cell::RefCell<Option<Vec<std::path::PathBuf>>> = const { std::cell::RefCell::new(None) };
    }
    pub(super) fn text() -> Option<String> {
        PASTE.with(|value| value.borrow().clone())
    }
    pub(super) async fn set_text(text: String) -> super::Wrote {
        let window = web_sys::window().ok_or("missing browser window")?;
        let clipboard = window.navigator().clipboard();
        if wasm_bindgen::JsValue::from(clipboard.clone()).is_falsy() {
            return Err("clipboard unavailable".into());
        }
        wasm_bindgen_futures::JsFuture::from(clipboard.write_text(&text))
            .await
            .map(|_| ())
            .map_err(|e| format!("clipboard write refused: {e:?}"))
    }
    pub(super) fn image() -> Option<super::Image> {
        None
    }
    pub(super) fn files() -> Option<Vec<std::path::PathBuf>> {
        FILES.with(|value| value.borrow().clone())
    }
}
