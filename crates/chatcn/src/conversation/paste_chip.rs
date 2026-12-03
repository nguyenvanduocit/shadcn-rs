//! Paste chip: a long paste folded into a chip instead of a wall of text, in the composer and in the sent message.
//! The chip draws the paste's outline (one hairline per line, indented as the line is), names it by its most telling
//! line, and says the language it looks like and its line count ("Log, 11 lines"). Pressing it opens a preview with
//! line numbers, Copy, Insert as text and Remove.
//!
//! [`use_paste_chips`] keeps the composer's chips: its [`PasteChips::on_paste`] folds a paste past `min_lines` lines
//! or `min_chars` characters into a chip (shorter ones go on to the text), [`PasteChips::editor`] wires that to a
//! [`prompt_input`](crate::composer::prompt_input)'s paste key, and [`PasteChips::take`] hands the chips over at send.
//! A chip turns into the composer's own file type with [`PastedText::to_file`], so an app that sends attachments
//! sends a paste the same way. Insert as text puts the paste back where it was pasted and selects it.
//!
//! A chip enters from scale 0.96 and 4 px below over 180 ms; removed by the pointer it leaves in 140 ms, from the
//! keyboard at once, and focus goes on to the next chip or back to the text.

use std::time::Duration;

use gui::component::{each, once};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Callback, Computed, Div, Element, FocusHandle, Icon, Key, KeyEvent, NamedKey, NodeRef, Role, Signal,
    TextField, div, icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::composer::{ComposerFile, PromptEditor, PromptInputHandle, use_prompt_input};
use crate::content::{CodeBlockProps, code_block};
use crate::conversation::conversation_divider::group_digits;
use crate::conversation::parts::call;
use crate::motion;
use crate::primitives::popover::popover;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How long a chip removed by the pointer takes to leave.
const LEAVE_MS: u64 = 140;
/// The same, for the transition.
const LEAVE_MS_F: f32 = 140.0;
/// Hairlines in a chip's outline.
const OUTLINE_LINES: usize = 9;
/// The outline's inner width, px.
const OUTLINE_WIDTH: f32 = 30.0;

/// A paste kept as a chip.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PastedText {
    /// Its id.
    pub id: String,
    /// The text.
    pub text: String,
    /// Its line count, when the caller knows it; counted otherwise.
    pub lines: Option<usize>,
    /// Its language, when the caller knows it; guessed otherwise ([`guess_language`]).
    pub language: Option<String>,
    /// Where the caret was when it was pasted (a byte offset in the composer's text).
    pub at: Option<usize>,
}

impl PastedText {
    /// The paste `text` with the id `id`.
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            ..Self::default()
        }
    }

    setters!(lines: Option<usize>, language: Option<String>, at: Option<usize>);

    /// How many lines it has.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.unwrap_or_else(|| self.text.lines().count().max(1))
    }

    /// Its language as a reader says it: the caller's, or the guess.
    #[must_use]
    pub fn language_name(&self) -> String {
        self.language.clone().unwrap_or_else(|| guess_language(&self.text))
    }

    /// Its most telling line ([`paste_title`]).
    #[must_use]
    pub fn title(&self) -> String {
        paste_title(&self.text)
    }

    /// The composer's file for it: `Pasted text.txt` holding the text.
    #[must_use]
    pub fn to_file(&self) -> ComposerFile {
        ComposerFile::text("Pasted text.txt", self.text.clone())
    }
}

/// The language `text` looks like, by its shape: JSON, CSV, Log, SQL, Python, TypeScript, JavaScript, Rust, Bash,
/// Markdown, or Plain text.
#[must_use]
pub fn guess_language(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let trimmed = text.trim();
    let name = if looks_json(trimmed) {
        "JSON"
    } else if looks_csv(&lines) {
        "CSV"
    } else if looks_log(&lines) {
        "Log"
    } else if starts_any(
        &lines,
        &[
            "select ",
            "insert into",
            "update ",
            "create table",
            "delete from",
            "with ",
        ],
    ) && contains_any(trimmed, &[" from ", "\nfrom ", " set ", " table ", " as ("])
    {
        "SQL"
    } else if starts_any(&lines, &["def ", "import ", "from ", "class ", "async def "])
        && lines.iter().any(|l| l.trim_end().ends_with(':'))
    {
        "Python"
    } else if starts_any(&lines, &["fn ", "pub fn ", "impl ", "use ", "pub struct ", "let mut "]) {
        "Rust"
    } else if starts_any(&lines, &["interface ", "type ", "export type ", "export interface "])
        || contains_any(trimmed, &[": string", ": number", ": boolean", "): Promise<"])
    {
        "TypeScript"
    } else if starts_any(
        &lines,
        &["const ", "let ", "function ", "export ", "import ", "async function "],
    ) {
        "JavaScript"
    } else if starts_any(&lines, &["#!/bin", "$ ", "sudo ", "npm ", "cargo ", "git "]) {
        "Bash"
    } else if starts_any(&lines, &["# ", "## ", "- [ ]", "```"]) {
        "Markdown"
    } else {
        "Plain text"
    };
    name.to_owned()
}

fn looks_json(t: &str) -> bool {
    let open = t.starts_with('{') || t.starts_with('[');
    open && (serde_json::from_str::<crate::Json>(t).is_ok() || t.contains("\":"))
}

fn looks_csv(lines: &[&str]) -> bool {
    let Some(first) = lines.first() else {
        return false;
    };
    let commas = first.matches(',').count();
    commas >= 2 && lines.len() >= 2 && lines.iter().all(|l| l.matches(',').count() == commas)
}

fn looks_log(lines: &[&str]) -> bool {
    let marked = lines
        .iter()
        .filter(|l| {
            let l = l.trim_start();
            let level = l.starts_with('[') && l.find(']').is_some_and(|e| (2..12).contains(&e));
            let date = l.len() > 10
                && l.as_bytes().get(..4).is_some_and(|y| y.iter().all(u8::is_ascii_digit))
                && l.as_bytes().get(4) == Some(&b'-');
            level || date || contains_any(l, &[" ERROR ", " WARN ", " INFO ", " DEBUG "])
        })
        .count();
    !lines.is_empty() && marked.saturating_mul(2) >= lines.len()
}

fn starts_any(lines: &[&str], starts: &[&str]) -> bool {
    lines.iter().any(|l| {
        let l = l.trim_start().to_lowercase();
        starts.iter().any(|s| l.starts_with(s))
    })
}

fn contains_any(text: &str, parts: &[&str]) -> bool {
    let t = text.to_lowercase();
    parts.iter().any(|p| t.contains(p))
}

/// The alias a code block reads for a language name.
fn alias(language: &str) -> &'static str {
    match language {
        "JSON" => "json",
        "SQL" => "sql",
        "Python" => "py",
        "TypeScript" => "ts",
        "JavaScript" => "js",
        "Rust" => "rs",
        "Bash" => "sh",
        "Markdown" => "md",
        _ => "text",
    }
}

/// The line that names a paste: a leading comment (without its marks), else the first line with words in it.
#[must_use]
pub fn paste_title(text: &str) -> String {
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("#!"));
    let mut first = None;
    for line in lines {
        let comment = ["//", "--", "/*", "#", "*", "<!--"]
            .iter()
            .find_map(|m| line.strip_prefix(m))
            .map(|rest| {
                rest.trim_start_matches(['/', '*', '-', '#', '!'])
                    .trim()
                    .trim_end_matches("*/")
                    .trim()
            });
        if let Some(c) = comment.filter(|c| words(c) >= 3) {
            return c.to_owned();
        }
        if first.is_none() && words(line) >= 3 {
            first = Some(line.to_owned());
        }
        if comment.is_none() && first.is_some() {
            break;
        }
    }
    first.unwrap_or_else(|| text.trim().chars().take(60).collect())
}

/// How many letters and digits `s` has.
fn words(s: &str) -> usize {
    s.chars().filter(|c| c.is_alphanumeric()).count()
}

/// A small count as px (counts here are capped well under `u16`).
fn small(n: usize) -> f32 {
    u16::try_from(n).map_or(f32::from(u16::MAX), f32::from)
}

/// A count for [`group_digits`].
pub(crate) fn wide(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The `k`th hairline of `text`'s outline: its start and width in px, or `None` past the end or on a blank line.
fn outline(text: &str, k: usize) -> Option<(f32, f32)> {
    let line = text.lines().nth(k)?;
    let indent: usize = line
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum();
    let len = line.trim().chars().count();
    if len == 0 {
        return None;
    }
    let start = (small(indent.min(16)) / 16.0) * 12.0;
    let width = (small(len.min(40)) / 40.0).max(0.15) * (OUTLINE_WIDTH - start);
    Some((start, width))
}

/// Every string the chips say.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PasteChipLabels {
    /// Before the kind, for a reader: "Pasted".
    pub pasted: String,
    /// After the count, for a reader: "Open preview".
    pub open_preview: String,
    /// "line".
    pub line: String,
    /// "lines".
    pub lines: String,
    /// The remove button: "Remove pasted text".
    pub remove: String,
    /// "Copy".
    pub copy: String,
    /// "Copied".
    pub copied: String,
    /// "Insert as text".
    pub insert: String,
    /// "Remove".
    pub remove_short: String,
    /// The tray and the preview's scroll area: "Pasted text".
    pub group: String,
}

impl Default for PasteChipLabels {
    fn default() -> Self {
        Self {
            pasted: "Pasted".to_owned(),
            open_preview: "Open preview".to_owned(),
            line: "line".to_owned(),
            lines: "lines".to_owned(),
            remove: "Remove pasted text".to_owned(),
            copy: "Copy".to_owned(),
            copied: "Copied".to_owned(),
            insert: "Insert as text".to_owned(),
            remove_short: "Remove".to_owned(),
            group: "Pasted text".to_owned(),
        }
    }
}

impl PasteChipLabels {
    setters!(
        pasted: String,
        open_preview: String,
        line: String,
        lines: String,
        remove: String,
        copy: String,
        copied: String,
        insert: String,
        remove_short: String,
        group: String,
    );

    /// "Log, 11 lines".
    fn meta(&self, p: &PastedText) -> String {
        let n = p.line_count();
        let unit = if n == 1 { &self.line } else { &self.lines };
        format!("{}, {} {unit}", p.language_name(), group_digits(wide(n)))
    }
}

/// Where a chip sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PasteChipVariant {
    /// In the composer: it can be removed and put back as text.
    #[default]
    Composer,
    /// In a sent message: read only.
    Message,
}

/// What a tray gives its chips: its node, for handing focus on after a removal, and the text to fall back to.
#[derive(Clone, Copy)]
struct TrayScope {
    node: NodeRef,
    fallback: Option<FocusHandle>,
}

/// One chip being built.
#[must_use = "a paste chip does nothing until it is placed"]
pub struct PasteChip {
    paste: Value<PastedText>,
    variant: PasteChipVariant,
    on_remove: Option<Callback<()>>,
    on_insert: Option<Callback<()>>,
    on_expand: Option<Callback<()>>,
    labels: PasteChipLabels,
}

/// A chip for `paste`.
pub fn paste_chip<M>(paste: impl IntoValue<PastedText, M>) -> PasteChip {
    PasteChip {
        paste: paste.into_value(),
        variant: PasteChipVariant::Composer,
        on_remove: None,
        on_insert: None,
        on_expand: None,
        labels: PasteChipLabels::default(),
    }
}

impl PasteChip {
    /// Composer or message.
    pub fn variant(mut self, variant: PasteChipVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shows Remove (and Backspace removes); called once it has left.
    pub fn on_remove(mut self, f: impl Fn() + 'static) -> Self {
        self.on_remove = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Insert as text in the preview.
    pub fn on_insert(mut self, f: impl Fn() + 'static) -> Self {
        self.on_insert = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears the preview opening.
    pub fn on_expand(mut self, f: impl Fn() + 'static) -> Self {
        self.on_expand = Some(Callback::new(move |()| f()));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: PasteChipLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The chip's entry: from scale 0.96 and 4 px below over 180 ms (the fade alone under reduced motion).
fn arrive() -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.scale(Some(motion::ENTER_SCALE))
            .translate_y(Some(gui::Calc::px(4.0)))
    };
    Animation::new(vec![Keyframe::new(0.0, from)], motion::POPOVER, motion::EASE_OUT)
}

/// The outline: one hairline per line of the paste, indented as the line is.
fn outline_tile(c: ChatcnHandle, item: Computed<PastedText>) -> Div {
    let mut lines = div()
        .named("paste-chip-outline")
        .aria_hidden(true)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(3.0)
        .padding_x(7.0)
        .padding_y(8.0)
        .size(pct(100.0))
        .overflow(Overflow::Hidden);
    for k in 0..OUTLINE_LINES {
        let shape = Computed::new(move || item.with(|p| outline(&p.text, k)));
        lines = lines.child(
            div()
                .flex_shrink(0.0)
                .height(1.0)
                .radius(9999.0)
                .margin_left(move || shape.get().map_or(0.0, |s| s.0))
                .width(move || shape.get().map_or(0.0, |s| s.1))
                .opacity(move || if shape.get().is_some() { 0.6 } else { 0.0 })
                .background(move || c.get().fg_subtle),
        );
    }
    div()
        .size(44.0)
        .flex_shrink(0.0)
        .radius(move || c.get().radius.md)
        .overflow(Overflow::Hidden)
        .background(move || c.get().bg_subtle)
        .border(1.0)
        .border_color(move || c.get().border)
        .child(lines)
}

/// The preview: the paste with line numbers, then Copy, Insert as text and Remove.
fn preview(
    c: ChatcnHandle,
    item: Computed<PastedText>,
    labels: &PasteChipLabels,
    insert: Option<impl Fn() + 'static>,
    remove: Option<impl Fn() + 'static>,
) -> Div {
    let copier = crate::hooks::use_copy();
    let meta_labels = labels.clone();
    let (copy, copied) = (labels.copy.clone(), labels.copied.clone());
    let actions = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .padding(6.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Xs)
                .named("paste-chip-copy")
                .icon_start(icon(Icon::Copy))
                .child(text_bound(
                    move || {
                        if copier.copied() { copied.clone() } else { copy.clone() }
                    },
                ))
                .on_click(move |_| copier.copy(item.with_untracked(|p| p.text.clone()))),
        )
        .when_some(insert, |d, f| {
            d.child(
                button(ButtonVariant::Ghost, ButtonSize::Xs)
                    .named("paste-chip-insert")
                    .icon_start(icon(Icon::CornerDownLeft))
                    .child(labels.insert.clone())
                    .on_click(move |_| f()),
            )
        })
        .child(div().flex_grow(1.0))
        .when_some(remove, |d, f| {
            d.child(
                button(ButtonVariant::Ghost, ButtonSize::Xs)
                    .named("paste-chip-preview-remove")
                    .icon_start(icon(Icon::Trash2))
                    .child(labels.remove_short.clone())
                    .on_click(move |_| f()),
            )
        });
    let i = Interaction::new();
    div()
        .named("paste-chip-preview")
        .width(440.0)
        .max_width(pct(100.0))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .padding_x(10.0)
                .padding_y(8.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    text_bound(move || item.with(PastedText::title))
                        .font_family(c.mono())
                        .text_size(12.0)
                        .font_weight(500)
                        .nowrap(true)
                        .truncate(true),
                )
                .child(
                    text_bound(move || item.with(|p| meta_labels.meta(p)))
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            div()
                .named("paste-chip-preview-scroll")
                .interaction(i)
                .focusable()
                .role(Role::Region)
                .aria_label(labels.group.clone())
                .max_height(280.0)
                .overflow_y(Overflow::Scroll)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .child(code_block(
                    CodeBlockProps::default()
                        .code(move || item.with(|p| p.text.clone()))
                        .language(move || item.with(|p| alias(&p.language_name()).to_owned()))
                        .show_line_numbers(true)
                        .hide_header(true)
                        .collapse_after(None),
                )),
        )
        .child(actions)
}

impl IntoElement for PasteChip {
    fn into_element(self) -> Element {
        let Self {
            paste,
            variant,
            on_remove,
            on_insert,
            on_expand,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let tray = gui::use_context::<TrayScope>();
            let p = paste.clone();
            let item = Computed::new(move || crate::read(&p));
            let open = Signal::new(false);
            let leaving = Signal::new(false);
            let focus = FocusHandle::new();
            let i = Interaction::new();
            let editable = variant == PasteChipVariant::Composer;
            // Remove: from the keyboard at once, handing focus on; by the pointer after the 140 ms exit.
            let remove = on_remove.clone().filter(|_| editable).map(|f| {
                move |by_key: bool| {
                    if leaving.get_untracked() {
                        return;
                    }
                    if by_key {
                        // The trigger's own handle may be the popover's: hand on whatever inside the chip has focus.
                        if gui::untrack(|| i.focus_within())
                            && let (Some(t), Some(from)) = (tray, gui::untrack(gui::focus::focused))
                        {
                            gui::focus::hand_on(from, t.node, t.fallback);
                        }
                        leaving.set(true);
                        call(Some(&f), ());
                        return;
                    }
                    leaving.set(true);
                    let f = f.clone();
                    gui::clock::after(Duration::from_millis(LEAVE_MS), move || call(Some(&f), ()));
                }
            });
            let name_labels = labels.clone();
            let name = move || {
                item.with(|p| {
                    format!(
                        "{} {}. {}",
                        name_labels.pasted,
                        name_labels.meta(p),
                        name_labels.open_preview
                    )
                })
            };
            let meta_labels = labels.clone();
            let key_remove = remove.clone();
            let trigger = div()
                .named("paste-chip")
                .role(Role::Button)
                .focusable()
                .track_focus(focus)
                .aria_label(move || Some(name()))
                .aria_expanded(move || Some(open.get()))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .height(56.0)
                .width(pct(100.0))
                .min_width(0.0)
                .padding(6.0)
                .when(editable && on_remove.is_some(), |d| d.padding_right(32.0))
                .radius(move || c.get().radius.lg)
                .cursor(Cursor::Pointer)
                .background(move || {
                    let t = c.get();
                    if i.hovered() || open.get() { t.bg_subtle } else { t.card }
                })
                .border(1.0)
                .border_color(move || c.get().border)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .on_key_down(move |ev: &KeyEvent| {
                    let del = ev.is(NamedKey::Backspace) || ev.is(NamedKey::Delete);
                    match (&key_remove, del) {
                        (Some(r), true) => {
                            r(true);
                            true
                        }
                        _ => false,
                    }
                })
                .child(outline_tile(c, item))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(
                            text_bound(move || item.with(PastedText::title))
                                .named("paste-chip-title")
                                .aria_hidden(true)
                                .font_family(c.mono())
                                .text_size(12.0)
                                .line_height(LineHeight::Px(16.0))
                                .font_weight(500)
                                .text_color(move || c.get().fg)
                                .nowrap(true)
                                .truncate(true),
                        )
                        .child(
                            text_bound(move || item.with(|p| meta_labels.meta(p)))
                                .named("paste-chip-meta")
                                .aria_hidden(true)
                                .text_size(12.0)
                                .line_height(LineHeight::Px(16.0))
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_subtle)
                                .nowrap(true)
                                .truncate(true),
                        ),
                );
            let insert = on_insert.clone().filter(|_| editable).map(|f| {
                move || {
                    open.set(false);
                    leaving.set(true);
                    call(Some(&f), ());
                }
            });
            let preview_remove = remove.clone().map(|r| {
                move || {
                    open.set(false);
                    r(false);
                }
            });
            let expand = on_expand.clone();
            let pop_labels = labels.clone();
            let chip = popover(trigger, move |p| {
                p.padding(0.0)
                    .child(preview(c, item, &pop_labels, insert, preview_remove))
            })
            .open(open)
            .on_open_change(move |o: bool| {
                if o {
                    call(expand.as_ref(), ());
                }
            });
            let remove_button = remove.map(|r| {
                let b = Interaction::new();
                div()
                    .named("paste-chip-remove")
                    .interaction(b)
                    .role(Role::Button)
                    .aria_label(labels.remove.clone())
                    .position(Position::Absolute)
                    .top(6.0)
                    .right(6.0)
                    .size(24.0)
                    .hit_slop(8.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(move || c.get().radius.xs)
                    .icon_size(14.0)
                    .cursor(Cursor::Pointer)
                    .opacity(move || if i.hovered() || i.focus_within() { 1.0 } else { 0.0 })
                    .text_color(move || if b.hovered() { c.get().fg } else { c.get().fg_subtle })
                    .background(move || b.hovered().then(|| c.get().fill_hover))
                    .transition(Properties::COLORS | Properties::OPACITY)
                    .duration_ms(motion::FAST * 1000.0)
                    .on_click(move |_| r(false))
                    .child(icon(Icon::X))
            });
            div()
                .named("paste-chip-item")
                .interaction(i)
                .position(Position::Relative)
                .flex_shrink(0.0)
                .width(240.0)
                .min_width(0.0)
                .opacity(move || if leaving.get() { 0.0 } else { 1.0 })
                .scale(move || if leaving.get() { 0.96 } else { 1.0 })
                .transition(Properties::OPACITY | Properties::TRANSFORM)
                .duration_ms(LEAVE_MS_F)
                .ease(motion::EASE_OUT)
                .animation(arrive())
                .child(chip)
                .when_some(remove_button, Div::child)
        })
        .into_element()
    }
}

/// A row of chips being built: the composer's tray, or the read-only group in a sent message.
#[must_use = "a paste chip tray does nothing until it is placed"]
pub struct PasteChipTray {
    pastes: Value<Vec<PastedText>>,
    variant: PasteChipVariant,
    on_remove: Option<Callback<String>>,
    on_insert: Option<Callback<String>>,
    chips: Option<PasteChips>,
    labels: PasteChipLabels,
}

/// The composer's tray of `pastes`: put it in a composer's attachment slot.
pub fn paste_chip_tray<M>(pastes: impl IntoValue<Vec<PastedText>, M>) -> PasteChipTray {
    PasteChipTray {
        pastes: pastes.into_value(),
        variant: PasteChipVariant::Composer,
        on_remove: None,
        on_insert: None,
        chips: None,
        labels: PasteChipLabels::default(),
    }
}

/// The read-only chips of a sent message.
pub fn paste_chip_group<M>(pastes: impl IntoValue<Vec<PastedText>, M>) -> PasteChipTray {
    PasteChipTray {
        variant: PasteChipVariant::Message,
        ..paste_chip_tray(pastes)
    }
}

impl PasteChipTray {
    /// Hears a chip removed, by id.
    pub fn on_remove(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(Callback::new(f));
        self
    }

    /// Hears Insert as text, by id.
    pub fn on_insert(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_insert = Some(Callback::new(f));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: PasteChipLabels) -> Self {
        self.labels = labels;
        self
    }
}

impl IntoElement for PasteChipTray {
    fn into_element(self) -> Element {
        let Self {
            pastes,
            variant,
            on_remove,
            on_insert,
            chips,
            labels,
        } = self;
        once::component(move || {
            let node = NodeRef::new();
            let composer = use_prompt_input();
            let field = composer.as_ref().map(PromptInputHandle::field);
            gui::provide(TrayScope {
                node,
                fallback: field.map(|f| f.focus),
            });
            let p = pastes.clone();
            let all = Computed::new(move || crate::read(&p));
            let group = labels.group.clone();
            let (on_remove, on_insert, chips, labels) =
                (on_remove.clone(), on_insert.clone(), chips.clone(), labels.clone());
            let rows = each(
                move || all.get(),
                |p: &PastedText| p.id.clone(),
                move |row| {
                    let id = row.key();
                    let mut chip = paste_chip(move || row.with_item(Clone::clone))
                        .variant(variant)
                        .labels(labels.clone());
                    if variant == PasteChipVariant::Composer {
                        let (r, ch, rid) = (on_remove.clone(), chips.clone(), id.clone());
                        if r.is_some() || ch.is_some() {
                            chip = chip.on_remove(move || {
                                if let Some(ch) = &ch {
                                    ch.remove(&rid);
                                }
                                call(r.as_ref(), rid.clone());
                            });
                        }
                        let (ins, ch, iid) = (on_insert.clone(), chips.clone(), id);
                        let can = ins.is_some() || (ch.is_some() && field.is_some());
                        if can {
                            chip = chip.on_insert(move || {
                                if let (Some(ch), Some(f)) = (&ch, field) {
                                    ch.insert(f, &iid);
                                }
                                call(ins.as_ref(), iid.clone());
                            });
                        }
                    }
                    div().role(Role::ListItem).flex_shrink(0.0).child(chip)
                },
            );
            div()
                .named(if variant == PasteChipVariant::Composer {
                    "paste-chip-tray"
                } else {
                    "paste-chip-group"
                })
                .node_ref(Some(node))
                .role(Role::List)
                .aria_label(group)
                .display(Display::Flex)
                .flex_wrap(variant == PasteChipVariant::Message)
                .justify_content(if variant == PasteChipVariant::Message {
                    Justify::End
                } else {
                    Justify::Start
                })
                .gap(8.0)
                .when(variant == PasteChipVariant::Composer, |d| {
                    d.padding_x(8.0)
                        .padding_top(8.0)
                        .padding_bottom(4.0)
                        .overflow_x(Overflow::Scroll)
                        .scrollbar_hidden(true)
                })
                .child(rows)
        })
        .into_element()
    }
}

/// What [`use_paste_chips`] starts with.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct PasteChipsOptions {
    /// A paste of at least this many lines folds; 10 when `None`.
    pub min_lines: Option<usize>,
    /// A paste of at least this many characters folds; 1,000 when `None`.
    pub min_chars: Option<usize>,
    /// The chips at the start.
    pub initial: Vec<PastedText>,
    /// Hears every change of the chips.
    pub on_change: Option<Callback<Vec<PastedText>>>,
}

impl PasteChipsOptions {
    setters!(min_lines: Option<usize>, min_chars: Option<usize>, initial: Vec<PastedText>);

    /// Set [`on_change`](Self::on_change).
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(Vec<PastedText>) + 'static) -> Self {
        self.on_change = Some(Callback::new(f));
        self
    }
}

/// The byte offset `at` in `then`, carried over to `now`. Every edit between the two lies inside one span: what
/// is outside the longest common head and tail. An anchor in the unchanged head stays where it was; one in the
/// unchanged tail moves by the length change; one the edits reached has no place left (`None`), so nothing is
/// inserted into text the reader rewrote.
fn rebase_anchor(then: &str, now: &str, at: usize) -> Option<usize> {
    if at > then.len() {
        return None;
    }
    if then == now {
        return Some(at);
    }
    let head = then
        .char_indices()
        .zip(now.chars())
        .find(|((_, a), b)| a != b)
        .map_or(then.len().min(now.len()), |((i, _), _)| i);
    let tail_room = then.len().min(now.len()).saturating_sub(head);
    let tail = then
        .chars()
        .rev()
        .zip(now.chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .scan(0_usize, |sum, n| {
            *sum = sum.saturating_add(n);
            Some(*sum)
        })
        .take_while(|sum| *sum <= tail_room)
        .last()
        .unwrap_or(0);
    let tail_start = then.len().saturating_sub(tail);
    if at <= head {
        Some(at)
    } else if at >= tail_start {
        Some(
            at.saturating_sub(tail_start)
                .saturating_add(now.len().saturating_sub(tail)),
        )
    } else {
        None
    }
}

/// A composer's paste chips. Make it in setup; it lives with the scope.
#[derive(Clone)]
pub struct PasteChips {
    pastes: Signal<Vec<PastedText>>,
    /// Per chip pasted through [`Self::paste`], the composer's text when it was pasted, so its anchor can be
    /// rebased onto the text as it is now.
    pasted_into: Signal<Vec<(String, String)>>,
    next: Signal<u64>,
    min_lines: usize,
    min_chars: usize,
    on_change: Option<Callback<Vec<PastedText>>>,
}

/// The paste chips of a composer.
#[must_use]
pub fn use_paste_chips(options: PasteChipsOptions) -> PasteChips {
    PasteChips {
        pastes: Signal::new(options.initial),
        pasted_into: Signal::new(Vec::new()),
        next: Signal::new(1),
        min_lines: options.min_lines.unwrap_or(10).max(1),
        min_chars: options.min_chars.unwrap_or(1_000).max(1),
        on_change: options.on_change,
    }
}

impl PasteChips {
    /// The chips (tracked).
    #[must_use]
    pub fn pastes(&self) -> Vec<PastedText> {
        if self.pastes.is_alive() {
            self.pastes.get()
        } else {
            Vec::new()
        }
    }

    /// Whether `text` folds into a chip.
    #[must_use]
    pub fn is_long(&self, text: &str) -> bool {
        text.lines().count() >= self.min_lines || text.chars().count() >= self.min_chars
    }

    fn commit(&self, next: Vec<PastedText>) {
        if !self.pastes.is_alive() {
            return;
        }
        // A chip that left takes its snapshot with it.
        self.pasted_into
            .update(|kept| kept.retain(|(id, _)| next.iter().any(|p| &p.id == id)));
        self.pastes.set(next.clone());
        call(self.on_change.as_ref(), next);
    }

    /// Add `text` as a chip, pasted at `at`; its new id (never one already there).
    pub fn add(&self, text: &str, at: Option<usize>) -> String {
        let mut list = self.pastes.get_untracked();
        let mut n = self.next.get_untracked();
        let id = loop {
            let id = format!("paste-{n}");
            n = n.saturating_add(1);
            if !list.iter().any(|p| p.id == id) {
                break id;
            }
        };
        self.next.set(n);
        list.push(PastedText::new(id.clone(), text).at(at));
        self.commit(list);
        id
    }

    /// Remove the chip `id`.
    pub fn remove(&self, id: &str) {
        let mut list = self.pastes.get_untracked();
        let before = list.len();
        list.retain(|p| p.id != id);
        if list.len() != before {
            self.commit(list);
        }
    }

    /// The chips, clearing the tray (at send).
    pub fn take(&self) -> Vec<PastedText> {
        let list = self.pastes.get_untracked();
        if !list.is_empty() {
            self.commit(Vec::new());
        }
        list
    }

    /// Replace the chips.
    pub fn set(&self, pastes: Vec<PastedText>) {
        self.commit(pastes);
    }

    /// A paste of `text` into `field`: a long one becomes a chip at the caret and `true` comes back; a short one is
    /// left to the field.
    pub fn paste(&self, field: TextField, text: &str) -> bool {
        if !self.is_long(text) {
            return false;
        }
        let (at, then) = field.edit.with_untracked(|e| (e.selection().0, e.text().to_owned()));
        let id = self.add(text, Some(at));
        if self.pasted_into.is_alive() {
            self.pasted_into.update(|kept| kept.push((id, then)));
        }
        true
    }

    /// [`Self::paste`] into a composer, unless it is disabled.
    pub fn on_paste(&self, composer: &PromptInputHandle, text: &str) -> bool {
        if gui::untrack(|| composer.disabled()) {
            return false;
        }
        self.paste(composer.field(), text)
    }

    /// Insert the chip `id` back into `field` as text where it was pasted, selected, and remove the chip.
    pub fn insert(&self, field: TextField, id: &str) {
        let Some(p) = self.pastes.get_untracked().into_iter().find(|p| p.id == id) else {
            return;
        };
        let then = self
            .pasted_into
            .with_untracked(|kept| kept.iter().find(|(k, _)| k == id).map(|(_, t)| t.clone()));
        field.edit.update(|e| {
            let len = e.text().len();
            let caret = e.selection().0;
            // Where it was pasted, in the text as it is now: rebased over the edits since, or the caret when the
            // edits reached the anchor itself. A paste from `add` (no snapshot) trusts its `at` as given.
            let at = match (&then, p.at) {
                (Some(then), Some(at)) => rebase_anchor(then, e.text(), at).unwrap_or(caret),
                (None, Some(at)) => at,
                (_, None) => len,
            };
            let mut at = at.min(len);
            while at > 0 && !e.text().is_char_boundary(at) {
                at = at.saturating_sub(1);
            }
            e.place(at, false);
            e.insert(&p.text);
            e.place(at, false);
            e.place(at.saturating_add(p.text.len()), true);
        });
        field.focus.focus();
        self.remove(id);
    }

    /// A composer editor that folds long pastes from the paste key into chips.
    pub fn editor(&self) -> PromptEditor {
        let me = self.clone();
        PromptEditor::default().keys(move |h, ev| {
            let paste = matches!(&ev.key, Key::Character(ch) if ch.eq_ignore_ascii_case("v"));
            if !(paste && ev.modifiers.primary()) {
                return false;
            }
            gui::clipboard::paste().is_some_and(|t| me.on_paste(h, &t))
        })
    }

    /// The tray for these chips: Remove drops a chip, Insert as text puts it back in the composer around it.
    pub fn tray(&self) -> PasteChipTray {
        let me = self.clone();
        PasteChipTray {
            chips: Some(self.clone()),
            ..paste_chip_tray(move || me.pastes())
        }
    }
}
