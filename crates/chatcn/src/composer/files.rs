//! Files a composer takes in: what one is, where it came from, the rules it must pass (`accept`, size, count) and
//! why one was refused. Shared by prompt input, drop zone, attachment, upload queue and the multimodal tray.
//!
//! `gui` reads no OS file drag, file picker or clipboard image (filed under CHATCN-B03), so a file comes in as a
//! typed value: the app turns its platform's drop, picker answer or pasted image into [`ComposerFile`]s and hands
//! them to a [`FileDrop`]. The composer applies the rules and shows the overlay; dragging is never the only way in.

use gui::{Icon, ImageSource, Signal};

/// A file a composer was given.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ComposerFile {
    /// Its name, with its extension (`schema.prisma`).
    pub name: String,
    /// Its MIME type (`image/png`); empty when unknown.
    pub media_type: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its text, when it is text the composer made (a long paste).
    pub text: Option<String>,
    /// A decoded thumbnail, for images.
    pub preview: Option<ImageSource>,
}

// The preview compares by identity (the same decoded pixels), which is an equivalence.
impl Eq for ComposerFile {}

impl ComposerFile {
    /// A file named `name` of type `media_type` and `size` bytes.
    #[must_use]
    pub fn new(name: impl Into<String>, media_type: impl Into<String>, size: u64) -> Self {
        Self {
            name: name.into(),
            media_type: media_type.into(),
            size,
            text: None,
            preview: None,
        }
    }

    /// A text file holding `text` (`Pasted text.txt`).
    #[must_use]
    pub fn text(name: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        let size = u64::try_from(text.len()).unwrap_or(u64::MAX);
        Self {
            name: name.into(),
            media_type: "text/plain".to_owned(),
            size,
            text: Some(text),
            preview: None,
        }
    }

    /// With a decoded thumbnail.
    #[must_use]
    pub fn with_preview(mut self, preview: ImageSource) -> Self {
        self.preview = Some(preview);
        self
    }

    /// Whether it is an image (its type, or its extension).
    #[must_use]
    pub fn is_image(&self) -> bool {
        self.media_type.starts_with("image/")
            || matches!(
                extension(&self.name).as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "svg" | "heic"
            )
    }
}

/// Where files came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileSource {
    /// Pasted (an image, or text past the long-paste limit).
    Paste,
    /// Dropped on the composer.
    Drop,
    /// Chosen in a picker.
    Picker,
}

/// Why a file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RejectReason {
    /// Its type is not accepted.
    Type,
    /// It is larger than the limit.
    Size,
    /// It is past the number of files allowed.
    Count,
}

/// A refused file and why.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FileRejection {
    /// The file.
    pub file: ComposerFile,
    /// Why.
    pub reason: RejectReason,
}

/// What files are accepted, in the syntax of `<input accept>`: `image/*,.pdf,text/plain`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Accept(Vec<String>);

impl Accept {
    /// Read `spec`; an empty one accepts everything.
    #[must_use]
    pub fn parse(spec: &str) -> Self {
        Self(
            spec.split(',')
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
        )
    }

    /// Whether `file` passes.
    #[must_use]
    pub fn accepts(&self, file: &ComposerFile) -> bool {
        if self.0.is_empty() {
            return true;
        }
        let media = file.media_type.to_lowercase();
        let ext = extension(&file.name);
        let name = file.name.to_lowercase();
        self.0.iter().any(|rule| {
            if rule.starts_with('.') {
                // An explicit suffix is the app's own rule: the whole of it, of any length or with inner dots
                // (`.markdown`, `.tar.gz`), after a non-empty stem. `extension` is only a guess for glyphs.
                name.strip_suffix(rule.as_str()).is_some_and(|stem| !stem.is_empty())
            } else if let Some(group) = rule.strip_suffix("/*") {
                media.split('/').next() == Some(group)
                    || (group == "image" && file.is_image())
                    || (group == "text" && matches!(ext.as_str(), "txt" | "md" | "csv"))
            } else {
                media == *rule
            }
        })
    }

    /// The rules in words: `images and PDFs`.
    #[must_use]
    pub fn describe(&self) -> String {
        let words: Vec<String> = self
            .0
            .iter()
            .map(|r| {
                if let Some(dot) = r.strip_prefix('.') {
                    format!("{}s", dot.to_uppercase())
                } else if let Some(group) = r.strip_suffix("/*") {
                    match group {
                        "image" => "images".to_owned(),
                        "audio" => "audio".to_owned(),
                        "video" => "videos".to_owned(),
                        "text" => "text files".to_owned(),
                        g => format!("{g} files"),
                    }
                } else if r == "application/pdf" {
                    "PDFs".to_owned()
                } else {
                    r.rsplit('/').next().unwrap_or(r).to_uppercase()
                }
            })
            .collect();
        join_words(&words)
    }

    /// Whether it accepts everything.
    #[must_use]
    pub fn is_any(&self) -> bool {
        self.0.is_empty()
    }
}

/// `a`, `a and b`, `a, b and c`.
fn join_words(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The rules a set of files must pass.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct FileRules {
    /// The accepted types.
    pub accept: Accept,
    /// The largest file, in bytes.
    pub max_size: Option<u64>,
    /// The most files at once.
    pub max_files: Option<usize>,
}

impl FileRules {
    /// Rules from an `accept` spec (`image/*,.pdf`).
    #[must_use]
    pub fn accept(spec: &str) -> Self {
        Self {
            accept: Accept::parse(spec),
            ..Self::default()
        }
    }

    setters!(max_size: Option<u64>, max_files: Option<usize>);

    /// Split `files` into accepted and refused; a refusal for count is for each file past `max_files`.
    #[must_use]
    pub fn sort(&self, files: Vec<ComposerFile>) -> (Vec<ComposerFile>, Vec<FileRejection>) {
        let mut ok = Vec::new();
        let mut refused = Vec::new();
        for file in files {
            let reason = if !self.accept.accepts(&file) {
                Some(RejectReason::Type)
            } else if self.max_size.is_some_and(|m| file.size > m) {
                Some(RejectReason::Size)
            } else if self.max_files.is_some_and(|m| ok.len() >= m) {
                Some(RejectReason::Count)
            } else {
                None
            };
            match reason {
                Some(reason) => refused.push(FileRejection { file, reason }),
                None => ok.push(file),
            }
        }
        (ok, refused)
    }

    /// What dragging `files` would meet: `Ok(n)` when all `n` pass, or the first reason one would be refused.
    pub fn verdict(&self, files: &[ComposerFile]) -> Result<usize, RejectReason> {
        if self.max_files.is_some_and(|m| files.len() > m) {
            return Err(RejectReason::Count);
        }
        if files.iter().any(|f| !self.accept.accepts(f)) {
            return Err(RejectReason::Type);
        }
        if let Some(m) = self.max_size
            && files.iter().any(|f| f.size > m)
        {
            return Err(RejectReason::Size);
        }
        Ok(files.len())
    }

    /// The sentence a refusal shows: what is allowed, in words.
    #[must_use]
    pub fn refusal(&self, reason: RejectReason) -> String {
        match reason {
            RejectReason::Type if self.accept.is_any() => "These files can't be attached".to_owned(),
            RejectReason::Type => format!("Only {} can be attached", self.accept.describe()),
            RejectReason::Size => format!(
                "Files must be under {}",
                crate::content::format_size(self.max_size.unwrap_or(0))
            ),
            RejectReason::Count => format!("Attach up to {} files at a time", self.max_files.unwrap_or(0)),
        }
    }

    /// The hint under the drop label: `Images and PDFs up to 20 MB each`.
    #[must_use]
    pub fn hint(&self) -> String {
        let what = if self.accept.is_any() {
            "Any file".to_owned()
        } else {
            capitalize(&self.accept.describe())
        };
        match self.max_size {
            Some(m) => format!("{what} up to {} each", crate::content::format_size(m)),
            None => what,
        }
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The lowercase extension of `name`, or empty.
pub(crate) fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .filter(|(stem, ext)| !stem.is_empty() && !ext.is_empty() && ext.len() <= 6)
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

/// The glyph for a file of `name` and `media_type`.
pub(crate) fn file_icon(name: &str, media_type: &str) -> Icon {
    let ext = extension(name);
    let kind = if ext.is_empty() { media_type.to_lowercase() } else { ext };
    let has = |words: &[&str]| words.iter().any(|w| kind.contains(w));
    if has(&["png", "jpg", "jpeg", "gif", "webp", "svg", "image", "avif"]) {
        super::glyphs::file_image()
    } else if has(&["pdf", "doc", "txt", "md", "rtf", "text"]) {
        Icon::FileText
    } else if has(&[
        "rs", "ts", "js", "py", "json", "html", "css", "go", "sh", "yaml", "toml", "sql", "prisma",
    ]) {
        Icon::FileCode
    } else {
        Icon::File
    }
}

/// What lands on a drop target, numbered so each landing is told once.
#[derive(Clone, Debug, PartialEq, Default)]
struct Landing {
    serial: u64,
    files: Vec<ComposerFile>,
    source: Option<FileSource>,
}

/// The way files reach a composer or a drop zone: the app's platform layer says what is dragged over it
/// ([`enter`](Self::enter), [`leave`](Self::leave)) and hands it what lands ([`land`](Self::land)) or what a
/// picker or a paste gave. The target applies its [`FileRules`] and calls its handlers.
#[derive(Clone, Copy, PartialEq)]
pub struct FileDrop {
    over: Signal<Option<Vec<ComposerFile>>>,
    landed: Signal<Landing>,
}

impl Default for FileDrop {
    fn default() -> Self {
        Self::new()
    }
}

impl FileDrop {
    /// A drop channel, owned by the scope it is made in.
    #[must_use]
    pub fn new() -> Self {
        Self {
            over: Signal::new(None),
            landed: Signal::new(Landing::default()),
        }
    }

    /// Files are dragged over the target.
    pub fn enter(&self, files: Vec<ComposerFile>) {
        self.over.set(Some(files));
    }

    /// The drag left without dropping.
    pub fn leave(&self) {
        self.over.set(None);
    }

    /// What is dragged over the target now (tracked).
    #[must_use]
    pub fn over(&self) -> Option<Vec<ComposerFile>> {
        self.over.get()
    }

    /// Whether files are dragged over the target (tracked).
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.over.with(Option::is_some)
    }

    /// `files` land from `source`: the drag ends, and the target sorts them.
    pub fn land(&self, files: Vec<ComposerFile>, source: FileSource) {
        self.over.set(None);
        let serial = self.landed.with_untracked(|l| l.serial.wrapping_add(1));
        self.landed.set(Landing {
            serial,
            files,
            source: Some(source),
        });
    }

    /// Watch landings: `f` runs once per landing made after this call, in the calling scope.
    pub(crate) fn on_land(&self, f: impl Fn(Vec<ComposerFile>, FileSource) + 'static) {
        let landed = self.landed;
        gui::watch(
            move || landed.with(|l| l.serial),
            move |_, _| {
                let (files, source) = landed.with_untracked(|l| (l.files.clone(), l.source));
                if let Some(source) = source {
                    f(files, source);
                }
            },
        );
    }
}

/// Call `f` with `arg` if there is one.
pub(crate) fn call<T: 'static>(f: Option<&gui::Callback<T>>, arg: T) {
    if let Some(f) = f {
        let _ = f.call(arg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_reads_types_groups_and_extensions() {
        let a = Accept::parse("image/*, .pdf");
        assert!(a.accepts(&ComposerFile::new("shot.png", "image/png", 1)));
        assert!(a.accepts(&ComposerFile::new("q3.pdf", "", 1)));
        assert!(!a.accepts(&ComposerFile::new("notes.txt", "text/plain", 1)));
        assert_eq!(a.describe(), "images and PDFs");
        assert!(Accept::parse("").accepts(&ComposerFile::new("x.bin", "", 1)));
    }

    #[test]
    fn rules_refuse_by_type_then_size_then_count() {
        let rules = FileRules::accept("image/*").max_size(Some(10)).max_files(Some(1));
        let (ok, refused) = rules.sort(vec![
            ComposerFile::new("a.png", "image/png", 5),
            ComposerFile::new("b.txt", "text/plain", 5),
            ComposerFile::new("c.png", "image/png", 50),
            ComposerFile::new("d.png", "image/png", 5),
        ]);
        assert_eq!(ok.len(), 1);
        let reasons: Vec<_> = refused.iter().map(|r| r.reason).collect();
        assert_eq!(reasons, [RejectReason::Type, RejectReason::Size, RejectReason::Count]);
        assert_eq!(rules.refusal(RejectReason::Count), "Attach up to 1 files at a time");
    }
}
