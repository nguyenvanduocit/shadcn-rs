//! The system pasteboard on Apple platforms (macOS `NSPasteboard`, iOS
//! `UIPasteboard`, each the general one), read and written as typed data:
//! text as `public.utf8-plain-text`, images as an encoded file,
//! `public.png` or (iOS) `public.jpeg`, the MIME types a browser's clipboard
//! offers. Writing text replaces what the pasteboard held, as a copy does.
//!
//! iOS asks the user before an app reads what another app copied (iOS 16+),
//! so a read belongs to a paste the user asked for.

use objc2_foundation::NSString;

const TEXT: &str = "public.utf8-plain-text";
const PNG: &str = "public.png";

/// The pasteboard's text, if it holds any.
#[must_use]
pub fn text() -> Option<String> {
    imp::text()
}

/// Put `text` on the pasteboard, in place of what it held; `false` when the
/// pasteboard refused it.
pub fn set_text(text: &str) -> bool {
    imp::set_text(text)
}

/// The pasteboard's image as an encoded file and its MIME type
/// (`image/png`, or `image/jpeg` on iOS), if it holds one.
#[must_use]
pub fn image() -> Option<(Vec<u8>, &'static str)> {
    imp::image()
}

/// The files on the pasteboard (what Finder copies), as paths, in order, if
/// it holds any. macOS only; `None` on iOS, whose pasteboard holds data, not
/// files.
#[must_use]
pub fn files() -> Option<Vec<std::path::PathBuf>> {
    imp::files()
}

fn kind(uti: &str) -> objc2::rc::Retained<NSString> {
    NSString::from_str(uti)
}

#[cfg(target_os = "ios")]
mod imp {
    use objc2_foundation::NSData;
    use objc2_ui_kit::UIPasteboard;

    use super::{PNG, TEXT, kind};

    fn data(uti: &str) -> Option<Vec<u8>> {
        UIPasteboard::generalPasteboard()
            .dataForPasteboardType(&kind(uti))
            .map(|d| d.to_vec())
    }

    pub(super) fn text() -> Option<String> {
        data(TEXT).and_then(|bytes| String::from_utf8(bytes).ok())
    }

    pub(super) fn set_text(text: &str) -> bool {
        UIPasteboard::generalPasteboard().setData_forPasteboardType(&NSData::with_bytes(text.as_bytes()), &kind(TEXT));
        true
    }

    /// PNG first, else JPEG (what Photos copies), as the pasteboard holds it.
    pub(super) fn image() -> Option<(Vec<u8>, &'static str)> {
        [(PNG, "image/png"), ("public.jpeg", "image/jpeg")]
            .into_iter()
            .find_map(|(uti, mime)| data(uti).map(|bytes| (bytes, mime)))
    }

    pub(super) fn files() -> Option<Vec<std::path::PathBuf>> {
        None
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::Retained;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSBitmapImageRepPropertyKey, NSPasteboard};
    use objc2_foundation::{NSData, NSDictionary};

    use super::{PNG, TEXT, kind};

    pub(super) fn text() -> Option<String> {
        NSPasteboard::generalPasteboard()
            .stringForType(&kind(TEXT))
            .map(|s| s.to_string())
    }

    pub(super) fn set_text(text: &str) -> bool {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        board.setString_forType(&objc2_foundation::NSString::from_str(text), &kind(TEXT))
    }

    /// PNG as the pasteboard holds it, else its TIFF (what AppKit apps copy)
    /// turned into PNG by AppKit.
    pub(super) fn image() -> Option<(Vec<u8>, &'static str)> {
        let board = NSPasteboard::generalPasteboard();
        if let Some(png) = board.dataForType(&kind(PNG)) {
            return Some((png.to_vec(), "image/png"));
        }
        let tiff = board.dataForType(&kind("public.tiff"))?;
        let rep = NSBitmapImageRep::imageRepWithData(&tiff)?;
        Some((png_of(&rep)?.to_vec(), "image/png"))
    }

    /// Each item's `public.file-url` (`file:///…`) as the path it names.
    pub(super) fn files() -> Option<Vec<std::path::PathBuf>> {
        let items = NSPasteboard::generalPasteboard().pasteboardItems()?;
        let files: Vec<std::path::PathBuf> = items
            .iter()
            .filter_map(|item| {
                let url = item.stringForType(&kind("public.file-url"))?;
                let path = objc2_foundation::NSURL::URLWithString(&url)?.path()?;
                Some(std::path::PathBuf::from(path.to_string()))
            })
            .collect();
        (!files.is_empty()).then_some(files)
    }

    /// `rep` encoded as PNG with AppKit's default settings.
    #[expect(
        unsafe_code,
        reason = "encodes a bitmap as PNG with an empty property dictionary (ADR-0029, site 35)"
    )]
    fn png_of(rep: &NSBitmapImageRep) -> Option<Retained<NSData>> {
        let none = NSDictionary::<NSBitmapImageRepPropertyKey, objc2::runtime::AnyObject>::new();
        // SAFETY: the binding is unsafe only because the properties are an
        // untyped dictionary whose values must match their keys' types; it is
        // empty, so it holds no value of a wrong type. `rep` is a live bitmap
        // the caller holds for the call.
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &none) }
    }
}
