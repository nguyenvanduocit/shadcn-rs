//! What the system does with a piece of text the user picked: its dictionary
//! ([`look_up`]) and its share sheet ([`share`]). macOS shows both beside the
//! text (AppKit's definition popover and `NSSharingServicePicker`); iOS shows
//! a sheet over the app (`UIReferenceLibraryViewController`,
//! `UIActivityViewController`), and its keyboard is back once that closes.

/// Whether this system has them.
pub const SUPPORTED: bool = cfg!(any(target_os = "macos", target_os = "ios"));

/// Show what the system knows of `text`, which stands in the box `at` (its
/// corner and its size, in points from the corner of the window's content).
/// `window` is winit's id of the window; iOS uses the key window. Nothing
/// happens off the main thread or with no such window.
pub fn look_up(window: u64, text: &str, at: [f64; 4]) {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    imp::look_up(window, text, at);
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    let _elsewhere = (window, text, at);
}

/// Let the user send `text` on with the system's share sheet, beside the box
/// `at`. As [`look_up`] otherwise.
pub fn share(window: u64, text: &str, at: [f64; 4]) {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    imp::share(window, text, at);
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    let _elsewhere = (window, text, at);
}

/// The box `at` as Foundation has it.
#[cfg(any(target_os = "macos", target_os = "ios"))]
fn rect([x, y, width, height]: [f64; 4]) -> objc2_foundation::NSRect {
    objc2_foundation::NSRect {
        origin: objc2_foundation::NSPoint { x, y },
        size: objc2_foundation::NSSize { width, height },
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::{AnyThread as _, runtime::AnyObject};
    use objc2_app_kit::NSSharingServicePicker;
    use objc2_foundation::{NSArray, NSAttributedString, NSPoint, NSRectEdge, NSString};

    /// How far down a line its baseline is, of the line's height.
    const BASELINE: f64 = 0.75;

    pub(super) fn look_up(window: u64, text: &str, [x, y, _, height]: [f64; 4]) {
        let view = MainThreadMarker::new().and_then(|mtm| crate::macos::content_view(window, mtm));
        if let Some(view) = view {
            let text = NSAttributedString::from_nsstring(&NSString::from_str(text));
            let baseline = NSPoint {
                x,
                y: y + height * BASELINE,
            };
            view.showDefinitionForAttributedString_atPoint(Some(&text), baseline);
        }
    }

    pub(super) fn share(window: u64, text: &str, at: [f64; 4]) {
        let view = MainThreadMarker::new().and_then(|mtm| crate::macos::content_view(window, mtm));
        if let Some(view) = view {
            // winit's view counts down from its top: its greatest y is below.
            picker(text).showRelativeToRect_ofView_preferredEdge(super::rect(at), &view, NSRectEdge::MaxY);
        }
    }

    #[expect(unsafe_code, reason = "makes a share picker for a string (ADR-0029, site 52)")]
    fn picker(text: &str) -> Retained<NSSharingServicePicker> {
        let items: Retained<NSArray<AnyObject>> = NSArray::from_retained_slice(&[NSString::from_str(text).into()]);
        // SAFETY: the items must be of a kind AppKit can put on a pasteboard;
        // the one there is an `NSString`, which its header names as such.
        unsafe { NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items) }
    }
}

#[cfg(target_os = "ios")]
mod imp {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, MainThreadOnly as _};
    use objc2_foundation::{NSArray, NSString};
    use objc2_ui_kit::{UIActivityViewController, UIReferenceLibraryViewController};

    pub(super) fn look_up(_window: u64, text: &str, _at: [f64; 4]) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(over) = crate::ios::presenter(mtm) else { return };
        // Not asked first whether a dictionary has it: with none installed
        // the sheet still offers to search the web.
        let sheet = UIReferenceLibraryViewController::initWithTerm(
            UIReferenceLibraryViewController::alloc(mtm),
            &NSString::from_str(text),
        );
        over.presentViewController_animated_completion(&sheet, true, None);
    }

    pub(super) fn share(_window: u64, text: &str, at: [f64; 4]) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(over) = crate::ios::presenter(mtm) else { return };
        let sheet = activities(mtm, text);
        // An iPad shows it as a popover, and raises when that has no place.
        if let Some(popover) = sheet.popoverPresentationController() {
            popover.setSourceView(over.view().as_deref());
            popover.setSourceRect(super::rect(at));
        }
        over.presentViewController_animated_completion(&sheet, true, None);
    }

    #[expect(unsafe_code, reason = "makes a share sheet for a string (ADR-0029, site 53)")]
    fn activities(mtm: MainThreadMarker, text: &str) -> Retained<UIActivityViewController> {
        let items: Retained<NSArray<AnyObject>> = NSArray::from_retained_slice(&[NSString::from_str(text).into()]);
        // SAFETY: an item may be any object; a string is shared as text.
        // There are no activities of the app's own.
        unsafe {
            UIActivityViewController::initWithActivityItems_applicationActivities(
                UIActivityViewController::alloc(mtm),
                &items,
                None,
            )
        }
    }
}
