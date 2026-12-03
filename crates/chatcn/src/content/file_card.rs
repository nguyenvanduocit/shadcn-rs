//! File card: a file the agent made. Its type's icon, a name whose extension always shows (a long name is cut in
//! the middle, at a word break), its size and type, Preview and Download; while it is being made the icon spins
//! and an optional progress bar runs along the bottom edge; a failure says what went wrong and offers Retry.
//!
//! The full name is the card's accessible name and its tooltip; a polite live region says when the file is ready
//! or failed; a failure pairs the red icon with words.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Div, Element, Icon, ImageSource, Role, Signal, ValueRange, div, icon, image, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::glyphs;
use crate::content::image::{Pic, ratio};
use crate::content::streaming_text::announcer;
use crate::primitives::dialog::{DialogSize, dialog};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FileState {
    /// Being made.
    Generating,
    /// Made.
    #[default]
    Ready,
    /// It could not be made.
    Error,
}

/// Card or compact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FileCardVariant {
    /// A card with its actions.
    #[default]
    Default,
    /// A chip that fits inline in a message or a composer.
    Compact,
}

/// What a file card shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct FileCardProps {
    /// The file's name, with its extension: picks the icon and the type label.
    pub name: Value<String>,
    /// Its size in bytes.
    pub size: Value<Option<u64>>,
    /// Its media type, when the name has no extension.
    pub media_type: Value<Option<String>>,
    /// More about it ("14 pages").
    pub detail: Value<Option<String>>,
    /// Generating, ready or failed.
    pub state: Value<FileState>,
    /// How far it is made, 0 to 1, while generating.
    pub progress: Value<Option<f32>>,
    /// An image to preview.
    pub preview_image: Value<Option<ImageSource>>,
    /// What the preview dialog shows (a table of the CSV).
    pub render_preview: Option<Rc<dyn Fn() -> Element>>,
    /// Download pressed.
    pub on_download: Option<Callback<()>>,
    /// What went wrong, on a failure.
    pub error_text: Value<Option<String>>,
    /// Retry pressed after a failure.
    pub on_retry: Option<Callback<()>>,
    /// Card or compact.
    pub variant: Value<FileCardVariant>,
}

impl Default for FileCardProps {
    fn default() -> Self {
        Self {
            name: Value::Fixed(String::new()),
            size: Value::Fixed(None),
            media_type: Value::Fixed(None),
            detail: Value::Fixed(None),
            state: Value::Fixed(FileState::Ready),
            progress: Value::Fixed(None),
            preview_image: Value::Fixed(None),
            render_preview: None,
            on_download: None,
            error_text: Value::Fixed(None),
            on_retry: None,
            variant: Value::Fixed(FileCardVariant::Default),
        }
    }
}

impl FileCardProps {
    value_setters!(
        /// Set [`name`](Self::name): a value or a closure.
        name: String,
        /// Set [`size`](Self::size): a value or a closure.
        size: Option<u64>,
        /// Set [`media_type`](Self::media_type): a value or a closure.
        media_type: Option<String>,
        /// Set [`detail`](Self::detail): a value or a closure.
        detail: Option<String>,
        /// Set [`state`](Self::state): a value or a closure.
        state: FileState,
        /// Set [`progress`](Self::progress): a value or a closure.
        progress: Option<f32>,
        /// Set [`preview_image`](Self::preview_image): a value or a closure.
        preview_image: Option<ImageSource>,
        /// Set [`error_text`](Self::error_text): a value or a closure.
        error_text: Option<String>,
        /// Set [`variant`](Self::variant): a value or a closure.
        variant: FileCardVariant,
    );

    /// Set [`render_preview`](Self::render_preview).
    #[must_use]
    pub fn render_preview<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.render_preview = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Set [`on_download`](Self::on_download).
    #[must_use]
    pub fn on_download(mut self, f: impl Fn() + 'static) -> Self {
        self.on_download = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// `bytes` as people read a size: `4.2 MB`, with a non-breaking space.
#[must_use]
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut unit = 0_usize;
    let mut scale = 1_u128;
    let b = u128::from(bytes);
    while b >= scale.saturating_mul(1024) && unit < UNITS.len().saturating_sub(1) {
        scale = scale.saturating_mul(1024);
        unit = unit.saturating_add(1);
    }
    let name = UNITS.get(unit).copied().unwrap_or("B");
    if unit == 0 {
        return format!("{bytes}\u{a0}{name}");
    }
    let tenths = b
        .saturating_mul(10)
        .saturating_add(scale.checked_div(2).unwrap_or(0))
        .checked_div(scale)
        .unwrap_or(0);
    if tenths >= 100 {
        format!("{}\u{a0}{name}", (tenths.saturating_add(5)) / 10)
    } else {
        format!("{}.{}\u{a0}{name}", tenths / 10, tenths % 10)
    }
}

/// The extension of `name`, lower case; empty when it has none.
fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .filter(|(stem, ext)| !stem.is_empty() && !ext.is_empty() && ext.len() <= 6)
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

/// The type's label: the extension in capitals, else the media type's subtype.
#[must_use]
pub fn type_label(name: &str, media_type: Option<&str>) -> String {
    let ext = extension(name);
    if !ext.is_empty() {
        return ext.to_uppercase();
    }
    media_type
        .and_then(|m| m.split('/').nth(1))
        .map(|s| s.split(['+', ';']).next().unwrap_or(s).to_uppercase())
        .unwrap_or_else(|| "FILE".to_owned())
}

/// The icon a file's type suggests.
fn icon_for(name: &str, media_type: Option<&str>) -> Icon {
    let ext = extension(name);
    let kind = if ext.is_empty() {
        media_type.unwrap_or_default().to_lowercase()
    } else {
        ext
    };
    let has = |words: &[&str]| words.iter().any(|w| kind.contains(w));
    if has(&["csv", "xls", "sheet", "tsv", "numbers"]) {
        glyphs::file_spreadsheet()
    } else if has(&["ppt", "key", "presentation"]) {
        glyphs::presentation()
    } else if has(&["png", "jpg", "jpeg", "gif", "webp", "svg", "image", "avif"]) {
        glyphs::file_image()
    } else if has(&["zip", "tar", "gz", "rar", "7z", "archive"]) {
        glyphs::file_archive()
    } else if has(&["pdf", "doc", "txt", "md", "rtf", "text"]) {
        Icon::FileText
    } else if has(&[
        "rs", "ts", "js", "py", "json", "html", "css", "go", "sh", "yaml", "toml",
    ]) {
        Icon::FileCode
    } else {
        Icon::File
    }
}

/// `name` in at most `max` characters, cut in the middle: the extension and the last word before it always show
/// (`quarterly-business-revi…-final.pdf`).
#[must_use]
pub fn truncate_middle(name: &str, max: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= max || max < 5 {
        return name.to_owned();
    }
    let ext = extension(name);
    let stem_len = chars.len().saturating_sub(if ext.is_empty() {
        0
    } else {
        ext.chars().count().saturating_add(1)
    });
    let stem: &[char] = chars.get(..stem_len).unwrap_or(&chars);
    // The tail keeps the stem's last word, with the break before it, when it fits in half the room.
    let room = max.saturating_sub(1);
    let tail_start = stem
        .iter()
        .rposition(|c| matches!(c, '-' | '_' | ' ' | '.'))
        .filter(|i| chars.len().saturating_sub(*i) <= room.checked_div(2).unwrap_or(0).saturating_add(1))
        .unwrap_or_else(|| chars.len().saturating_sub(room / 2));
    let tail: String = chars.get(tail_start..).unwrap_or_default().iter().collect();
    let head_len = room.saturating_sub(tail.chars().count());
    let head: String = chars.get(..head_len).unwrap_or_default().iter().collect();
    format!("{head}…{tail}")
}

/// A file card.
#[must_use]
pub fn file_card(props: FileCardProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let variant = props.variant.clone();
        let p = props.clone();
        let preview_open = Signal::new(false);
        let state = props.state.clone();
        let name = props.name.clone();
        let words = move || {
            let n = crate::read(&name);
            match crate::read(&state) {
                FileState::Ready => Some(format!("{n} is ready")),
                FileState::Error => Some(format!("{n} failed")),
                FileState::Generating => None,
            }
        };
        div()
            .named("file-card")
            .child(dynamic_view(
                move || crate::read(&variant),
                move |v| match v {
                    FileCardVariant::Default => card(c, &p, preview_open),
                    FileCardVariant::Compact => compact(c, &p),
                },
            ))
            .child(announcer("file-card-status", words))
            .child(preview(c, &props, preview_open))
    })
    .into_element()
}

/// The name, cut in the middle at `max` characters, with the full name as its tooltip.
fn name_line(c: ChatcnHandle, p: &FileCardProps, max: usize) -> Element {
    let name = p.name.clone();
    let full = p.name.clone();
    shadcn::tooltip(
        div()
            .named("file-card-name")
            .min_width(0.0)
            .font_weight(500)
            .text_size(14.0)
            .text_color(move || c.get().fg)
            .child(text_bound(move || truncate_middle(&crate::read(&name), max)).nowrap(true)),
        text_bound(move || crate::read(&full)),
    )
    .into_element()
}

/// "CSV · 2.1 KB · 14 pages", or what is happening.
fn meta(p: &FileCardProps) -> impl Fn() -> String + 'static {
    let p = p.clone();
    move || {
        let name = crate::read(&p.name);
        let mut parts = vec![type_label(&name, crate::read(&p.media_type).as_deref())];
        match crate::read(&p.state) {
            FileState::Generating => parts.push(match crate::read(&p.progress) {
                Some(f) => format!("Generating {}%", percent(f)),
                None => "Generating".to_owned(),
            }),
            FileState::Error => parts.push("Failed".to_owned()),
            FileState::Ready => {
                parts.extend(crate::read(&p.size).map(format_size));
                parts.extend(crate::read(&p.detail));
            }
        }
        parts.join(" · ")
    }
}

fn percent(f: f32) -> u8 {
    let f = (f.clamp(0.0, 1.0) * 100.0).round();
    (0..=100_u8).find(|v| f32::from(*v) >= f).unwrap_or(100)
}

/// The type's icon in its tile; a spinner while generating; the red cross on a failure.
fn glyph(c: ChatcnHandle, p: &FileCardProps, size: f32) -> Div {
    let state = p.state.clone();
    let name = p.name.clone();
    let media = p.media_type.clone();
    div()
        .named("file-card-icon")
        .size(size)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.md)
        .background(move || c.get().fill)
        .icon_size(size * 0.45)
        .text_color(move || c.get().fg_muted)
        .child(dynamic_view(
            move || {
                let s = crate::read(&state);
                (
                    s,
                    (s == FileState::Ready).then(|| icon_for(&crate::read(&name), crate::read(&media).as_deref())),
                )
            },
            move |(s, i)| match (s, i) {
                (FileState::Generating, _) => shadcn::spinner().named("file-card-spinner").into_element(),
                (FileState::Error, _) => icon(Icon::CircleX)
                    .named("file-card-failed")
                    .text_color(move || c.get().status.red.fg)
                    .into_element(),
                (FileState::Ready, i) => icon(i.unwrap_or(Icon::File)).into_element(),
            },
        ))
}

fn card(c: ChatcnHandle, p: &FileCardProps, preview_open: Signal<bool>) -> Div {
    let state = p.state.clone();
    let progress = p.progress.clone();
    let generating = {
        let state = state.clone();
        move || crate::read(&state) == FileState::Generating
    };
    let custom = p.render_preview.is_some();
    let preview_image = p.preview_image.clone();
    let can_preview = move || custom || crate::read(&preview_image).is_some();
    let ready = {
        let state = state.clone();
        move || crate::read(&state) == FileState::Ready
    };
    let on_download = p.on_download.clone();
    let on_retry = p.on_retry.clone();
    let error = p.error_text.clone();
    let failed = {
        let state = state;
        move || crate::read(&state) == FileState::Error
    };
    let bar_progress = progress.clone();
    let bar_on = {
        let generating = generating;
        move || generating() && crate::read(&progress).is_some()
    };
    div()
        .named("file-card-card")
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding(12.0)
        .width(pct(100.0))
        .max_width(420.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .overflow(Overflow::Hidden)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .child(glyph(c, p, 40.0))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .min_width(0.0)
                        .flex_grow(1.0)
                        .child(name_line(c, p, 34))
                        .child(
                            text_bound(meta(p))
                                .named("file-card-meta")
                                .text_size(12.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(show(ready, move || {
                    let on_download = on_download.clone();
                    div()
                        .display(Display::Flex)
                        .gap(4.0)
                        .child(show(can_preview.clone(), move || {
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("file-card-preview")
                                .child("Preview")
                                .on_click(move |_| preview_open.set(true))
                        }))
                        .when_some(on_download, |d, f| {
                            d.child(
                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                    .named("file-card-download")
                                    .into_div()
                                    .aria_label("Download".to_owned())
                                    .child(icon(Icon::Download))
                                    .on_click(move |_| {
                                        let _ = f.call(());
                                    }),
                            )
                        })
                })),
        )
        .child(show(failed, move || {
            let error = error.clone();
            let on_retry = on_retry.clone();
            div()
                .named("file-card-error")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    text_bound(move || crate::read(&error).unwrap_or_else(|| "The file could not be made.".to_owned()))
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted),
                )
                .when_some(on_retry, |d, f| {
                    d.child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("file-card-retry")
                            .icon_start(icon(Icon::RotateCcw))
                            .child("Retry")
                            .on_click(move |_| {
                                let _ = f.call(());
                            }),
                    )
                })
        }))
        .child(show(bar_on, move || {
            let bar_progress = bar_progress.clone();
            let value_progress = bar_progress.clone();
            div()
                .named("file-card-progress")
                .role(Role::ProgressIndicator)
                .aria_label("Generating".to_owned())
                .aria_value_range(move || {
                    ValueRange::default()
                        .min(0.0)
                        .max(100.0)
                        .now(Some(f64::from(percent(crate::read(&value_progress).unwrap_or(0.0)))))
                })
                .position(Position::Absolute)
                .left(0.0)
                .right(0.0)
                .bottom(0.0)
                .height(2.0)
                .background(move || c.get().fill)
                .child(
                    div()
                        .named("file-card-progress-bar")
                        .height(2.0)
                        .width(move || Length::Fraction(crate::read(&bar_progress).unwrap_or(0.0).clamp(0.0, 1.0)))
                        .background(move || c.get().primary),
                )
        }))
}

fn compact(c: ChatcnHandle, p: &FileCardProps) -> Div {
    let on_download = p.on_download.clone();
    let state = p.state.clone();
    let i = Interaction::new();
    let ready = move || crate::read(&state) == FileState::Ready;
    let name = p.name.clone();
    div()
        .named("file-card-compact")
        .interaction(i)
        .inline(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding(6.0)
        .padding_right(10.0)
        .max_width(280.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.md)
        .background(move || c.get().card)
        .when_some(on_download, |d, f| {
            d.role(Role::Button)
                .focusable()
                .aria_label(move || Some(format!("Download {}", crate::read(&name))))
                .cursor(Cursor::Pointer)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    if ready() {
                        let _ = f.call(());
                    }
                })
        })
        .child(glyph(c, p, 28.0))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .child(name_line(c, p, 26))
                .child(text_bound(meta(p)).text_size(11.0).text_color(move || c.get().fg_muted)),
        )
}

/// The preview: the caller's content, else the image, in a dialog titled with the name.
fn preview(c: ChatcnHandle, p: &FileCardProps, open: Signal<bool>) -> Element {
    let render = p.render_preview.clone();
    let image_source = p.preview_image.clone();
    let name = p.name.clone();
    dialog(DialogSize::Xl, text_bound(move || crate::read(&name)), move |panel| {
        let render = render.clone();
        let image_source = image_source.clone();
        panel.named("file-card-preview-dialog").child(match render {
            Some(f) => f(),
            None => dynamic_view(
                move || Pic(crate::read(&image_source)),
                move |pic| match &pic.0 {
                    Some(src) => {
                        let (w, h) = src.size();
                        image(src.clone())
                            .aspect_ratio(ratio(w, h).unwrap_or(1.0))
                            .width(pct(100.0))
                            .radius(move || c.get().radius.md)
                            .into_element()
                    }
                    None => text("No preview").into_element(),
                },
            )
            .into_element(),
        })
    })
    .open(open)
    .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_people_read_them() {
        assert_eq!(format_size(512), "512\u{a0}B");
        assert_eq!(format_size(2_184), "2.1\u{a0}KB");
        assert_eq!(format_size(4_404_019), "4.2\u{a0}MB");
        assert_eq!(format_size(150 * 1024 * 1024), "150\u{a0}MB");
    }

    #[test]
    fn a_long_name_keeps_its_extension_and_last_word() {
        let cut = truncate_middle("quarterly-business-review-2024-final.pdf", 30);
        assert!(cut.ends_with("-final.pdf"), "{cut}");
        assert!(cut.starts_with("quarterly-business"), "{cut}");
        assert_eq!(cut.chars().count(), 30, "{cut}");
        assert_eq!(truncate_middle("short.csv", 30), "short.csv");
        assert_eq!(type_label("deck", Some("application/pdf")), "PDF");
    }
}
