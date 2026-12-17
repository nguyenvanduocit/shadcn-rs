//! Opening a URL with the system's handler for it: a web page in the
//! default browser, `mailto:` in the mail app, a file URL in the app for its
//! type (macOS `NSWorkspace`, iOS `UIApplication`).

use objc2_foundation::{NSString, NSURL};

/// Hand `url` to the system to open; `done` gets how it went: `Err` when it
/// is not a URL or nothing opened it. macOS answers before this returns;
/// iOS once the open completes, on the main thread. Call it on the main
/// thread.
pub fn open_url(url: &str, done: impl FnOnce(Result<(), String>) + 'static) {
    match NSURL::URLWithString(&NSString::from_str(url)) {
        Some(parsed) => imp::open(&parsed, url, done),
        None => done(Err(format!("not a URL: {url}"))),
    }
}

/// Show the file at `path` selected in a Finder window. macOS only.
#[cfg(target_os = "macos")]
pub fn reveal(path: &std::path::Path) {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let urls = objc2_foundation::NSArray::from_retained_slice(&[url]);
    objc2_app_kit::NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&urls);
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSURL;

    pub(super) fn open(url: &NSURL, said: &str, done: impl FnOnce(Result<(), String>)) {
        done(if NSWorkspace::sharedWorkspace().openURL(url) {
            Ok(())
        } else {
            Err(format!("nothing opened {said}"))
        });
    }
}

#[cfg(target_os = "ios")]
mod imp {
    use std::cell::Cell;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::runtime::{AnyObject, Bool};
    use objc2_foundation::{NSDictionary, NSURL};
    use objc2_ui_kit::{UIApplication, UIApplicationOpenExternalURLOptionsKey};

    pub(super) fn open(url: &NSURL, said: &str, done: impl FnOnce(Result<(), String>) + 'static) {
        let Some(mtm) = MainThreadMarker::new() else {
            return done(Err(format!("{said} was not opened on the main thread")));
        };
        let said = said.to_owned();
        // UIKit calls the handler once; the cell lets a `Fn` block run the
        // `FnOnce` answer.
        let done = Cell::new(Some(done));
        let finished = RcBlock::new(move |opened: Bool| {
            if let Some(done) = done.take() {
                done(if opened.as_bool() {
                    Ok(())
                } else {
                    Err(format!("nothing opened {said}"))
                });
            }
        });
        open_with_defaults(&UIApplication::sharedApplication(mtm), url, &finished);
    }

    /// `openURL:options:completionHandler:` with no options (the synchronous
    /// `openURL:` does nothing since iOS 18).
    #[expect(
        unsafe_code,
        reason = "opens a URL with an empty options dictionary (ADR-0029, site 36)"
    )]
    fn open_with_defaults(app: &UIApplication, url: &NSURL, finished: &RcBlock<dyn Fn(Bool)>) {
        let none = NSDictionary::<UIApplicationOpenExternalURLOptionsKey, AnyObject>::new();
        // SAFETY: the binding is unsafe only because the options are an
        // untyped dictionary whose values must match their keys' types; it is
        // empty, so it holds no value of a wrong type. The completion block
        // has the declared `void (^)(BOOL)` type, and UIKit copies it, so it
        // may outlive this call.
        unsafe { app.openURL_options_completionHandler(url, &none, Some(&**finished)) }
    }
}
