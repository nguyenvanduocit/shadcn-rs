//! What the system does with a piece of text the user picked: its dictionary
//! ([`look_up`]), its share sheet ([`share`]) and, on macOS, a drag of it to
//! another app ([`drag`]). macOS shows both beside the
//! text (AppKit's definition popover and `NSSharingServicePicker`); iOS shows
//! a sheet over the app (`UIReferenceLibraryViewController`,
//! `UIActivityViewController`), and its keyboard is back once that closes.

/// Whether this system has them.
pub const SUPPORTED: bool = cfg!(any(target_os = "macos", target_os = "ios"));

/// Whether [`drag`] does anything here.
pub const DRAGS: bool = cfg!(target_os = "macos");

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

/// Take `text` along with the pointer, which is at `at` with its button held,
/// to where the user drops it: a copy of it, in any app that takes text. From
/// then on the system has the pointer, its release too. Nothing happens once
/// the button is up, and as for [`look_up`] otherwise.
pub fn drag(window: u64, text: &str, at: [f64; 2]) {
    #[cfg(target_os = "macos")]
    drag::drag(window, text, at);
    #[cfg(not(target_os = "macos"))]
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

#[cfg(target_os = "macos")]
mod drag {
    use objc2::rc::Retained;
    use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{AnyThread as _, MainThreadMarker, MainThreadOnly, define_class, extern_methods};
    use objc2_app_kit::{
        NSAppearanceCustomization as _, NSColor, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
        NSDraggingSource, NSEvent, NSEventModifierFlags, NSEventType, NSImage, NSLineBreakMode, NSTextField, NSView,
    };
    use objc2_foundation::{NSArray, NSPoint, NSProcessInfo, NSRect, NSSize, NSString};

    /// The most of the text the picture under the pointer shows.
    const LETTERS: usize = 200;
    const WIDEST: f64 = 280.0;
    /// How far the picture's start is to the left of the pointer.
    const LEFT: f64 = 12.0;

    /// The primary button in `NSEvent.pressedMouseButtons`.
    const PRIMARY: usize = 1;

    pub(super) fn drag(window: u64, text: &str, [x, y]: [f64; 2]) {
        // Asked on another thread than the pointer is on, it can come after
        // the button did: a drag begun then would hang on the pointer.
        if NSEvent::pressedMouseButtons() & PRIMARY == 0 {
            return;
        }
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(view) = crate::macos::content_view(window, mtm) else {
            return;
        };
        let Some(event) = moved(&view, NSPoint { x, y }) else {
            return;
        };
        let words = NSString::from_str(text);
        let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), ProtocolObject::from_ref(&*words));
        if let Some((picture, size)) = picture(&view, text, mtm) {
            let origin = NSPoint {
                x: x - LEFT,
                y: y - size.height / 2.0,
            };
            show(&item, NSRect { origin, size }, &picture);
        }
        let source = Source::new(mtm);
        // The session keeps its source until it ends.
        view.beginDraggingSessionWithItems_event_source(
            &NSArray::from_retained_slice(&[item]),
            &event,
            ProtocolObject::from_ref(&*source),
        );
    }

    /// The move of the held button to `at` in `view`, as AppKit would tell it:
    /// the one that asked for the drag was handled long ago.
    fn moved(view: &NSView, at: NSPoint) -> Option<Retained<NSEvent>> {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDragged,
            view.convertPoint_toView(at, None),
            NSEventModifierFlags::empty(),
            NSProcessInfo::processInfo().systemUptime(),
            view.window()?.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
    }

    /// The first line of `text` on a plate, in the colours `view`'s window has.
    fn picture(view: &NSView, text: &str, mtm: MainThreadMarker) -> Option<(Retained<NSImage>, NSSize)> {
        let first: String = text.trim().lines().next()?.chars().take(LETTERS).collect();
        let label = NSTextField::labelWithString(&NSString::from_str(&first), mtm);
        label.setAppearance(Some(&view.effectiveAppearance()));
        label.setDrawsBackground(true);
        label.setBackgroundColor(Some(&NSColor::textBackgroundColor()));
        label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        label.sizeToFit();
        let fits = label.frame().size;
        let size = NSSize {
            width: fits.width.min(WIDEST),
            ..fits
        };
        label.setFrameSize(size);
        let all = label.bounds();
        let drawn = label.bitmapImageRepForCachingDisplayInRect(all)?;
        label.cacheDisplayInRect_toBitmapImageRep(all, &drawn);
        let picture = NSImage::initWithSize(NSImage::alloc(), size);
        picture.addRepresentation(&drawn);
        Some((picture, size))
    }

    #[expect(unsafe_code, reason = "gives a dragged item its picture (ADR-0029, site 54)")]
    fn show(item: &NSDraggingItem, frame: NSRect, picture: &NSImage) {
        // SAFETY: the contents are of a type AppKit draws: its header names
        // `NSImage` as one.
        unsafe { item.setDraggingFrame_contents(frame, Some(picture)) }
    }

    define_class!(
        /// What AppKit asks about a drag of ours. ADR-0029 site 55: its
        /// `unsafe` is objc2's macro syntax, which the `unsafe_code` lint does
        /// not see; each states its SAFETY here.
        // SAFETY: NSObject has no subclassing requirements; the class has no
        // ivars and no `Drop`, and is used on the main thread alone.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "GuiDisplayDragSource"]
        struct Source;

        // SAFETY: NSObject has it all.
        unsafe impl NSObjectProtocol for Source {}

        // SAFETY: the one required method, with the signature objc2's trait
        // holds.
        unsafe impl NSDraggingSource for Source {
            #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
            fn allowed(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
                NSDragOperation::Copy
            }
        }
    );

    impl Source {
        extern_methods!(
            // SAFETY: `+new` of NSObject, which the class inherits: no
            // arguments, a new retained instance.
            #[unsafe(method(new))]
            #[unsafe(method_family = new)]
            fn new(mtm: MainThreadMarker) -> Retained<Self>;
        );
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
