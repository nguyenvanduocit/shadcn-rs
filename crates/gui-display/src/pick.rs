//! The system's choosers for files: for those the user hands the app,
//! macOS's open panel; for where to save one, macOS's save panel. On iOS the
//! first is the Files picker (`UIDocumentPickerViewController`, which
//! gives a copy of each file) or the Photos picker
//! (`PHPickerViewController`, each image in its most compatible form when
//! it has one, so a HEIC photo usually comes as JPEG). Either way the answer is paths the app may read;
//! on iOS they are copies in the app's temporary folder, which the system
//! clears.

use std::path::PathBuf;

/// Where the user chooses from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Any file: Finder's open panel, iOS's Files.
    Files,
    /// Images in the photo library. macOS has no separate chooser for them:
    /// the open panel shows.
    Photos,
}

/// The choosers this system has, the one people reach for first first: on
/// iOS the photo library and Files; elsewhere the open panel alone.
#[cfg(target_os = "ios")]
pub const SOURCES: &[Source] = &[Source::Photos, Source::Files];
/// The choosers this system has, the one people reach for first first: on
/// iOS the photo library and Files; elsewhere the open panel alone.
#[cfg(not(target_os = "ios"))]
pub const SOURCES: &[Source] = &[Source::Files];

/// What a chooser is shown for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Files to read, from a source.
    Files(Source),
    /// Where to save a file, with the name suggested for it. macOS only:
    /// iOS exports a file that is already written.
    Save(String),
}

/// The files chosen, as paths the app may read, in the order chosen, or the
/// one path to save to; empty when the user cancelled. `Err` when no chooser
/// could show, or a chosen photo could not be copied (iOS).
pub type Picked = Result<Vec<PathBuf>, String>;

/// Show the chooser for `ask`; `done` gets what was chosen once it closes,
/// on the main thread or (iOS Photos, which copies each image off it)
/// another. One chooser at a time: while one shows, another is refused.
/// Call it on the main thread.
pub fn pick(ask: Ask, done: impl FnOnce(Picked) + Send + 'static) {
    imp::pick(ask, Box::new(done));
}

/// The paths of `urls`; one that is not a file URL is left out.
#[cfg(any(target_os = "macos", target_os = "ios"))]
fn paths(urls: &objc2_foundation::NSArray<objc2_foundation::NSURL>) -> Vec<PathBuf> {
    urls.iter()
        .filter_map(|u| u.path().map(|p| PathBuf::from(p.to_string())))
        .collect()
}

type Done = Box<dyn FnOnce(Picked) + Send>;

/// Give `done` its answer. A panic in it is caught here: it runs inside a
/// system callback, which a panic must not unwind into.
#[cfg(any(target_os = "macos", target_os = "ios"))]
fn answer(done: Done, picked: Picked) {
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| done(picked))).is_err() {
        eprintln!("gui-display: a panic answering a file chooser");
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::Cell;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponse, NSModalResponseAbort, NSModalResponseOK, NSOpenPanel, NSSavePanel};
    use objc2_foundation::{NSArray, NSString};

    use super::{Ask, Done, Picked, answer, paths};

    thread_local! {
        /// A panel is showing (they are modeless: a second one could
        /// otherwise open beside it). Main thread only.
        static OPEN: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn pick(ask: Ask, done: Done) {
        let Some(mtm) = MainThreadMarker::new() else {
            return answer(
                done,
                Err("the file chooser was not opened on the main thread".to_owned()),
            );
        };
        if OPEN.get() {
            return answer(done, Err("a file chooser is already open".to_owned()));
        }
        OPEN.set(true);
        match ask {
            // One panel for both sources (`Source::Photos`).
            Ask::Files(_) => {
                let panel = NSOpenPanel::openPanel(mtm);
                panel.setCanChooseFiles(true);
                panel.setCanChooseDirectories(false);
                panel.setAllowsMultipleSelection(true);
                let chosen = panel.clone();
                show(&panel, done, move || Ok(paths(&chosen.URLs())));
            }
            Ask::Save(name) => {
                let panel = NSSavePanel::savePanel(mtm);
                panel.setNameFieldStringValue(&NSString::from_str(&name));
                let chosen = panel.clone();
                show(&panel, done, move || {
                    let to = chosen.URL().map(|url| paths(&NSArray::from_retained_slice(&[url])));
                    to.filter(|to| !to.is_empty())
                        .ok_or_else(|| "the save panel gave no path".to_owned())
                });
            }
        }
    }

    /// Show `panel` (an open panel is a save panel too), and answer once it
    /// closes: `chosen` reads what an OK chose.
    fn show(panel: &NSSavePanel, done: Done, chosen: impl Fn() -> Picked + 'static) {
        // AppKit calls the handler once; the cell lets a `Fn` block run the
        // `FnOnce` answer. The block holds the panel (`chosen`) to read its
        // choice and AppKit drops the block once it ran, which ends that cycle.
        let done = Cell::new(Some(done));
        let handler = RcBlock::new(move |response: NSModalResponse| {
            OPEN.set(false);
            if let Some(done) = done.take() {
                let picked = if response == NSModalResponseOK {
                    chosen()
                } else if response == NSModalResponseAbort {
                    Err("the file chooser could not show".to_owned())
                } else {
                    Ok(Vec::new())
                };
                answer(done, picked);
            }
        });
        panel.beginWithCompletionHandler(&handler);
    }
}

#[cfg(target_os = "ios")]
mod imp {
    use std::cell::RefCell;
    use std::io::Write as _;
    use std::path::{Component, Path, PathBuf};
    use std::sync::{Arc, Mutex, PoisonError};

    use block2::RcBlock;
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::NSObject;
    use objc2::{MainThreadMarker, MainThreadOnly, Message as _, define_class, extern_class, extern_methods};
    use objc2_foundation::{NSArray, NSError, NSItemProvider, NSString, NSURL};
    // Links PhotosUI, whose classes are declared below: the crate declares its picker for macOS only.
    use objc2_photos_ui as _;
    use objc2_ui_kit::{UIDocumentPickerViewController, UIResponder, UIViewController};
    use objc2_uniform_type_identifiers::UTType;

    use super::{Ask, Done, Picked, Source, answer, paths};

    /// The chooser on screen: its delegate, which the chooser holds only
    /// weakly, and its answer until it is given. A chooser that answered
    /// stays here until it has left the screen, so the next one is not
    /// presented over one going away.
    struct Showing {
        delegate: Retained<Delegate>,
        done: Option<Done>,
    }

    thread_local! {
        /// Main thread only.
        static SHOWING: RefCell<Option<Showing>> = const { RefCell::new(None) };
    }

    pub(super) fn pick(ask: Ask, done: Done) {
        let Ask::Files(source) = ask else {
            return answer(
                done,
                Err("choosing where to save is not supported on iOS yet".to_owned()),
            );
        };
        let Some(mtm) = MainThreadMarker::new() else {
            return answer(
                done,
                Err("the file chooser was not opened on the main thread".to_owned()),
            );
        };
        if SHOWING.with(|s| s.borrow().is_some()) {
            return answer(done, Err("a file chooser is already open".to_owned()));
        }
        let Some(presenter) = crate::ios::presenter(mtm) else {
            return answer(done, Err("no window to show the file chooser over".to_owned()));
        };
        // UIKit refuses to present over a controller that already presents (one
        // still going away), and says so nowhere. It is asked before: after the
        // call it may start a presentation later (the Photos picker), and
        // reports none until then.
        if presenter.presentedViewController().is_some() {
            return answer(done, Err("the file chooser could not show".to_owned()));
        }
        let delegate = Delegate::new(mtm);
        let chooser: Retained<UIViewController> = match source {
            Source::Files => {
                let Some(any) = UTType::typeWithIdentifier(&NSString::from_str("public.item")) else {
                    return answer(done, Err("the system knows no type for files".to_owned()));
                };
                let types = NSArray::from_retained_slice(&[any]);
                let picker =
                    UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(mtm.alloc(), &types, true);
                picker.setAllowsMultipleSelection(true);
                picker.into_super()
            }
            Source::Photos => PhotoPicker::init_with_configuration(mtm.alloc(), &photo_configuration()).into_super(),
        };
        set_delegate(&chooser, &delegate);
        // Closed by its Cancel button only: a swipe down would close it
        // without telling its delegate.
        chooser.setModalInPresentation(true);
        SHOWING.with(|s| {
            *s.borrow_mut() = Some(Showing {
                delegate,
                done: Some(done),
            });
        });
        presenter.presentViewController_animated_completion(&chooser, true, None);
    }

    /// Make `delegate` the delegate of `chooser`, either picker: each has a
    /// weak `delegate` property, and [`Delegate`] answers the methods of
    /// both pickers' protocols.
    #[expect(unsafe_code, reason = "sets a chooser's delegate (ADR-0029, site 43)")]
    fn set_delegate(chooser: &UIViewController, delegate: &Delegate) {
        // SAFETY: both `UIDocumentPickerViewController` and
        // `PHPickerViewController` declare `@property (weak) id<…Delegate>
        // delegate`, which takes one object and returns nothing; the picker
        // keeps it weakly, and `SHOWING` keeps it alive while the picker
        // shows.
        unsafe { objc2::msg_send![chooser, setDelegate: delegate] }
    }

    /// The answer of the chooser `delegate` serves, taken; `None` when that
    /// chooser is not the one showing (a late call), or already answered.
    fn take_answer(delegate: &Delegate) -> Option<Done> {
        SHOWING.with(|s| {
            s.borrow_mut()
                .as_mut()
                .filter(|showing| std::ptr::eq(&*showing.delegate, delegate))
                .and_then(|showing| showing.done.take())
        })
    }

    /// The chooser `delegate` serves has left the screen: the next may show.
    fn gone(delegate: &Delegate) {
        SHOWING.with(|s| {
            let mut s = s.borrow_mut();
            if s.as_ref()
                .is_some_and(|showing| std::ptr::eq(&*showing.delegate, delegate))
            {
                *s = None;
            }
        });
    }

    extern_class!(
        /// PhotosUI's `PHPickerViewController`. objc2-photos-ui declares it
        /// for macOS only, and its other classes with unaudited (`unsafe`)
        /// methods, so the four used here are declared with the methods
        /// called. ADR-0029 site 39: the `unsafe(...)` attributes of these
        /// declarations are objc2's macro syntax, which the `unsafe_code`
        /// lint does not see; each states its SAFETY here.
        // SAFETY: a `UIViewController` subclass (PhotosUI's PHPicker.h),
        // used on the main thread as UIKit's view controllers are.
        #[unsafe(super(UIViewController, UIResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "PHPickerViewController"]
        struct PhotoPicker;
    );

    extern_class!(
        /// PhotosUI's `PHPickerConfiguration` (site 39).
        // SAFETY: an `NSObject` subclass, PhotosUI's PHPicker.h.
        #[unsafe(super(NSObject))]
        #[name = "PHPickerConfiguration"]
        struct PhotoConfiguration;
    );

    extern_class!(
        /// PhotosUI's `PHPickerFilter` (site 39).
        // SAFETY: an `NSObject` subclass, PhotosUI's PHPicker.h.
        #[unsafe(super(NSObject))]
        #[name = "PHPickerFilter"]
        struct PhotoFilter;
    );

    extern_class!(
        /// PhotosUI's `PHPickerResult` (site 39).
        // SAFETY: an `NSObject` subclass, PhotosUI's PHPicker.h.
        #[unsafe(super(NSObject))]
        #[name = "PHPickerResult"]
        struct PhotoResult;
    );

    impl PhotoPicker {
        extern_methods!(
            // SAFETY: `- (instancetype)initWithConfiguration:(PHPickerConfiguration *)configuration`.
            #[unsafe(method(initWithConfiguration:))]
            #[unsafe(method_family = init)]
            fn init_with_configuration(this: Allocated<Self>, configuration: &PhotoConfiguration) -> Retained<Self>;
        );
    }

    impl PhotoConfiguration {
        extern_methods!(
            // SAFETY: `+new` of NSObject: a new configuration with the
            // defaults (one asset, any kind, the automatic representation).
            #[unsafe(method(new))]
            #[unsafe(method_family = new)]
            fn new() -> Retained<Self>;

            // SAFETY: `@property NSInteger selectionLimit`; 0 is no limit.
            #[unsafe(method(setSelectionLimit:))]
            #[unsafe(method_family = none)]
            fn set_selection_limit(&self, limit: isize);

            // SAFETY: `@property (copy, nullable) PHPickerFilter *filter`.
            #[unsafe(method(setFilter:))]
            #[unsafe(method_family = none)]
            fn set_filter(&self, filter: Option<&PhotoFilter>);

            // SAFETY: `@property PHPickerConfigurationAssetRepresentationMode
            // preferredAssetRepresentationMode`, an `NSInteger` enum.
            #[unsafe(method(setPreferredAssetRepresentationMode:))]
            #[unsafe(method_family = none)]
            fn set_preferred_asset_representation_mode(&self, mode: isize);
        );
    }

    impl PhotoFilter {
        extern_methods!(
            // SAFETY: `@property (class, readonly) PHPickerFilter *imagesFilter`.
            #[unsafe(method(imagesFilter))]
            #[unsafe(method_family = none)]
            fn images_filter() -> Retained<Self>;
        );
    }

    impl PhotoResult {
        extern_methods!(
            // SAFETY: `@property (readonly) NSItemProvider *itemProvider`.
            #[unsafe(method(itemProvider))]
            #[unsafe(method_family = none)]
            fn item_provider(&self) -> Retained<NSItemProvider>;
        );
    }

    /// `PHPickerConfigurationAssetRepresentationModeCompatible`: a HEIC
    /// photo comes as JPEG.
    const COMPATIBLE: isize = 2;

    /// Images only, as many as the user likes, each in its compatible form.
    fn photo_configuration() -> Retained<PhotoConfiguration> {
        let c = PhotoConfiguration::new();
        c.set_selection_limit(0);
        c.set_filter(Some(&PhotoFilter::images_filter()));
        c.set_preferred_asset_representation_mode(COMPATIBLE);
        c
    }

    /// Have `provider` write its image to a file and `then` handed its URL
    /// (or why not), on a queue of its own.
    #[expect(unsafe_code, reason = "loads a chosen photo's file (ADR-0029, site 40)")]
    fn load_image(provider: &NSItemProvider, then: &block2::DynBlock<dyn Fn(*mut NSURL, *mut NSError)>) {
        // SAFETY: the block must be sendable, since the provider calls it
        // on a queue of its own: it holds only an `Arc<Mutex<…>>` of `Send`
        // values and a `String`, and reads the URL only for the call, as
        // the file is deleted once it returns.
        let _progress = unsafe {
            provider
                .loadFileRepresentationForTypeIdentifier_completionHandler(&NSString::from_str("public.image"), then)
        };
    }

    /// What came of each chosen photo, in the order chosen, and the answer
    /// once all have.
    struct Gathering {
        copied: Vec<Option<Result<PathBuf, String>>>,
        done: Option<Done>,
    }

    /// Copies each chosen photo into a folder of its own in the app's
    /// temporary folder, then answers with all of them in the order chosen;
    /// with why when any could not be copied.
    fn gather(results: &NSArray<PhotoResult>, done: Done) {
        if results.is_empty() {
            return answer(done, Ok(Vec::new()));
        }
        let folder = std::env::temp_dir().join(format!("picked-{}", unique()));
        if let Err(e) = std::fs::create_dir_all(&folder) {
            return answer(done, Err(format!("could not make {}: {e}", folder.display())));
        }
        let all = Arc::new(Mutex::new(Gathering {
            copied: (0..results.len()).map(|_| None).collect(),
            done: Some(done),
        }));
        for (n, result) in results.iter().enumerate() {
            let provider = result.item_provider();
            let stem = provider
                .suggestedName()
                .and_then(|s| file_name(&s.to_string()))
                .unwrap_or_else(|| format!("photo-{}", n.saturating_add(1)));
            let (all, folder) = (Arc::clone(&all), folder.clone());
            let then = RcBlock::new(move |url: *mut NSURL, error: *mut NSError| {
                let copied = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    copy_loaded(url, error, &folder, &stem, n)
                }))
                .unwrap_or_else(|_| Err(format!("a panic copying {stem}")));
                let ready = {
                    let mut g = all.lock().unwrap_or_else(PoisonError::into_inner);
                    // The first word on a photo stands.
                    if let Some(slot @ None) = g.copied.get_mut(n) {
                        *slot = Some(copied);
                    }
                    if g.copied.iter().all(Option::is_some) {
                        g.done.take().map(|done| (done, std::mem::take(&mut g.copied)))
                    } else {
                        None
                    }
                };
                if let Some((done, copied)) = ready {
                    answer(done, all_copied(copied));
                }
            });
            load_image(&provider, &then);
        }
    }

    /// The paths of `copied` in order, or why some could not be copied.
    fn all_copied(copied: Vec<Option<Result<PathBuf, String>>>) -> Picked {
        let (mut files, mut failed) = (Vec::new(), Vec::new());
        for c in copied.into_iter().flatten() {
            match c {
                Ok(path) => files.push(path),
                Err(why) => failed.push(why),
            }
        }
        if failed.is_empty() {
            Ok(files)
        } else {
            Err(format!(
                "{} of {} photos could not be copied: {}",
                failed.len(),
                failed.len().saturating_add(files.len()),
                failed.join("; ")
            ))
        }
    }

    /// `name` when it is one plain file name (no folder, no `..`).
    fn file_name(name: &str) -> Option<String> {
        let mut parts = Path::new(name).components();
        match (parts.next(), parts.next()) {
            (Some(Component::Normal(one)), None) => Some(one.to_string_lossy().into_owned()),
            _ => None,
        }
    }

    /// The file a provider loaded at `url` copied into `folder` as `stem`
    /// with its extension (the `n`th photo, so two of one name stay apart).
    fn copy_loaded(
        url: *mut NSURL,
        error: *mut NSError,
        folder: &Path,
        stem: &str,
        n: usize,
    ) -> Result<PathBuf, String> {
        let Some(url) = loaded_url(url) else {
            return Err(loaded_error(error).map_or_else(
                || "a photo could not be read".to_owned(),
                |e| e.localizedDescription().to_string(),
            ));
        };
        let from = url
            .path()
            .map(|p| PathBuf::from(p.to_string()))
            .ok_or_else(|| "a photo came without a file".to_owned())?;
        let ext = from.extension().map(|e| e.to_string_lossy().into_owned());
        let name = match &ext {
            Some(ext) if !stem.ends_with(&format!(".{ext}")) => format!("{stem}.{ext}"),
            _ => stem.to_owned(),
        };
        let dir = folder.join(n.to_string());
        std::fs::create_dir_all(&dir).map_err(|e| format!("could not keep {name}: {e}"))?;
        let to = dir.join(&name);
        let kept = |e: std::io::Error| format!("could not keep {name}: {e}");
        let bytes = std::fs::read(&from).map_err(kept)?;
        let mut file = std::fs::File::create_new(&to).map_err(kept)?;
        file.write_all(&bytes).map_err(kept)?;
        Ok(to)
    }

    /// The URL a provider handed its completion block, retained.
    #[expect(unsafe_code, reason = "reads the URL a provider hands its block (ADR-0029, site 41)")]
    fn loaded_url(url: *mut NSURL) -> Option<Retained<NSURL>> {
        // SAFETY: the provider passes a URL that lives for the block's
        // call, or null; retaining it keeps it alive past that, and null
        // gives `None`.
        unsafe { Retained::retain(url) }
    }

    /// The error a provider handed its completion block, retained.
    #[expect(
        unsafe_code,
        reason = "reads the error a provider hands its block (ADR-0029, site 42)"
    )]
    fn loaded_error(error: *mut NSError) -> Option<Retained<NSError>> {
        // SAFETY: as `loaded_url`: an error alive for the call, or null.
        unsafe { Retained::retain(error) }
    }

    /// A name no other pick had, in this run or an earlier one.
    fn unique() -> String {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        format!("{since}-{}-{n}", std::process::id())
    }

    define_class!(
        /// The choosers' delegate: hands what was chosen to its answer. It
        /// answers both pickers' delegate methods without declaring their
        /// protocols, which UIKit calls by selector. ADR-0029 site 44: its
        /// `unsafe(...)` attributes are objc2's macro syntax, which the
        /// `unsafe_code` lint does not see; each states its SAFETY here.
        // SAFETY: NSObject has no subclassing requirements; the class has
        // no ivars and no `Drop`, and is used on the main thread, where
        // UIKit calls its delegates.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "GuiDisplayPickDelegate"]
        struct Delegate;

        impl Delegate {
            // SAFETY: `UIDocumentPickerDelegate`'s
            // `- (void)documentPicker:(UIDocumentPickerViewController *)controller
            // didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls`.
            #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
            fn did_pick(&self, _picker: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
                // The picker has closed itself.
                let done = take_answer(self);
                gone(self);
                if let Some(done) = done {
                    answer(done, Ok(paths(urls)));
                }
            }

            // SAFETY: `UIDocumentPickerDelegate`'s
            // `- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)controller`.
            #[unsafe(method(documentPickerWasCancelled:))]
            fn cancelled(&self, _picker: &UIDocumentPickerViewController) {
                let done = take_answer(self);
                gone(self);
                if let Some(done) = done {
                    answer(done, Ok(Vec::new()));
                }
            }

            // SAFETY: `PHPickerViewControllerDelegate`'s one method,
            // `- (void)picker:(PHPickerViewController *)picker
            // didFinishPicking:(NSArray<PHPickerResult *> *)results`, called
            // for a cancel too (no results). The picker does not close
            // itself.
            #[unsafe(method(picker:didFinishPicking:))]
            fn did_finish_picking(&self, picker: &PhotoPicker, results: &NSArray<PhotoResult>) {
                let Some(done) = take_answer(self) else {
                    return;
                };
                // Showing until it has left the screen.
                let this = self.retain();
                let left = RcBlock::new(move || gone(&this));
                picker.dismissViewControllerAnimated_completion(true, Some(&left));
                gather(results, done);
            }
        }
    );

    impl Delegate {
        extern_methods!(
            // SAFETY: `+new` of NSObject, which the class inherits: no
            // arguments, a new retained instance.
            #[unsafe(method(new))]
            #[unsafe(method_family = new)]
            fn new(mtm: MainThreadMarker) -> Retained<Self>;
        );
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
mod imp {
    use super::{Ask, Done};

    pub(super) fn pick(_ask: Ask, done: Done) {
        done(Err("choosing files is not supported on this system yet".to_owned()));
    }
}
