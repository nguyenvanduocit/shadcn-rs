//! Files on a page. A browser gives a page no paths, only the files its
//! reader hands it: chosen, dropped or pasted. Each is read when it comes
//! and held under a path of its own, for [`crate::pick::read`]; a file the
//! app writes becomes a download.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use js_sys::{Array, Uint8Array};
use wasm_bindgen::prelude::*;
use web_sys::{Blob, File, HtmlAnchorElement, HtmlInputElement, Url};

use gui_display::pick::{Ask, Picked, Source};

/// The largest file a page takes into its memory.
const MOST: u32 = 64 * 1024 * 1024;
/// How long a download may take to begin before what it is of is let go.
const BEGINS: i32 = 60_000;

enum Given {
    Whole(Vec<u8>),
    /// Longer than [`MOST`]: not read, only measured.
    TooLarge(u64),
}

static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("given");

// A path and a file are each one plain value to their drain.
crate::engine::parts_whole!(PathBuf, Given);

crate::engine::engine_local! {
    /// The files handed to the page and not read by the app yet.
    [Fresh] static GIVEN: RefCell<BTreeMap<PathBuf, Given>> = const { RefCell::new(BTreeMap::new()) };
}

fn missing() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "the page has no such file")
}

pub(crate) fn len(path: &Path) -> io::Result<u64> {
    GIVEN.with(|given| match given.borrow().get(path) {
        Some(Given::Whole(bytes)) => Ok(u64::try_from(bytes.len()).unwrap_or(u64::MAX)),
        Some(Given::TooLarge(len)) => Ok(*len),
        None => Err(missing()),
    })
}

pub(crate) fn read(path: &Path) -> io::Result<Vec<u8>> {
    GIVEN.with(|given| match given.borrow_mut().remove(path) {
        Some(Given::Whole(bytes)) => Ok(bytes),
        Some(Given::TooLarge(_)) => Err(io::Error::new(
            io::ErrorKind::FileTooLarge,
            "too large for a page to read",
        )),
        None => Err(missing()),
    })
}

/// Take `files` in; their paths, in order.
pub(super) async fn take(files: Vec<File>) -> Picked {
    let mut paths = Vec::new();
    for file in files {
        // A name, not a path: the page may not choose where it is held.
        let name = file.name().replace(['/', '\\'], "_");
        let path = PathBuf::from(format!("/given/{}/{name}", crate::engine::unique_id(&NEXT)));
        let size = file.size();
        let given = if size > f64::from(MOST) {
            Given::TooLarge(crate::convert::f64_to_u64(size))
        } else {
            let bytes = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await;
            let bytes = bytes.map_err(|_| format!("{name} could not be read"))?;
            Given::Whole(Uint8Array::new(&bytes).to_vec())
        };
        GIVEN.with(|held| held.borrow_mut().insert(path.clone(), given));
        paths.push(path);
    }
    Ok(paths)
}

/// Show the browser's chooser for `ask`. It opens only while the page
/// answers a press. The browser itself asks where a download goes, or
/// knows: the name stands for the place.
pub(crate) fn pick(ask: Ask, done: impl FnOnce(Picked) + 'static) {
    let source = match ask {
        Ask::Save(name) => return done(Ok(vec![PathBuf::from(name)])),
        Ask::Files(source) => source,
    };
    let Some(input) = element::<HtmlInputElement>("input") else {
        return done(Err("this page cannot choose files".to_owned()));
    };
    input.set_type("file");
    input.set_multiple(true);
    input.set_hidden(true);
    if source == Source::Photos {
        input.set_accept("image/*");
    }
    let chosen = input.clone();
    // Told once: of a choice or of none.
    let told = Closure::once_into_js(move || {
        let list = chosen.files();
        let files = list
            .iter()
            .flat_map(|l| (0..l.length()).filter_map(|i| l.get(i)))
            .collect();
        chosen.remove();
        wasm_bindgen_futures::spawn_local(async move { done(take(files).await) });
    });
    input.set_onchange(Some(told.unchecked_ref()));
    input.set_oncancel(Some(told.unchecked_ref()));
    input.click();
}

/// Give the reader `bytes` as a download with the name of `path`.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let refused = |_| io::Error::other("the browser refused the download");
    let name = path
        .file_name()
        .map_or_else(|| "download".into(), |n| n.to_string_lossy());
    let blob = Blob::new_with_u8_array_sequence(&Array::of1(&Uint8Array::from(bytes))).map_err(refused)?;
    let url = Url::create_object_url_with_blob(&blob).map_err(refused)?;
    let link = element::<HtmlAnchorElement>("a").ok_or_else(|| refused(JsValue::NULL))?;
    link.set_href(&url);
    link.set_download(&name);
    link.set_hidden(true);
    link.click();
    link.remove();
    let over = Closure::once_into_js(move || drop(Url::revoke_object_url(&url)));
    if let Some(window) = web_sys::window() {
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(over.unchecked_ref(), BEGINS)
            .ok();
    }
    Ok(())
}

/// A new element of the page, at the end of it.
fn element<T: JsCast>(name: &str) -> Option<T> {
    let document = web_sys::window()?.document()?;
    let made = document.create_element(name).ok()?;
    document.body()?.append_child(&made).ok()?;
    made.dyn_into().ok()
}
