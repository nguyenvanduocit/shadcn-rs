//! ANSI output: a command's terminal output with its escape codes drawn in the kit's palette for both schemes.
//! Bold, dim, italic, underline and inverse carry through; colours fold onto a few tones (red stays red, yellow
//! is emphasis, blue, magenta and cyan are muted, black and gray are subtle; any background is a soft fill, red
//! ones a red tint); a carriage return rewinds its line, so a progress bar shows only its latest frame; OSC 8
//! links underline.
//!
//! The parser ([`AnsiParser`]) is incremental: given the whole output so far, it parses only what was added, and
//! a finished line is a frozen `Rc` that its row never draws again. While streaming the view follows the bottom
//! only while the reader is there; any scroll up lets go. A polite live region says when the command finishes or
//! fails, not every line.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{
    Callback, Div, Element, Icon, Role, ScrollHandle, Signal, Span, div, icon, span, text, text_bound, text_spans,
};

use crate::content::code_block::copy_button;
use crate::content::rows::Rows;
use crate::content::streaming_text::announcer;
use crate::hooks::copy::use_copy;
use crate::hooks::elapsed::format_duration;
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// The tone a foreground colour folds onto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AnsiTone {
    /// The default text.
    #[default]
    Default,
    /// The default text at 500 weight (yellow, bright white).
    Strong,
    /// The kit's red.
    Red,
    /// The muted text (blue, magenta, cyan).
    Muted,
    /// The subtle text (black, gray, dim).
    Subtle,
}

/// A background, folded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnsiBackground {
    /// A soft fill.
    Fill,
    /// A red tint.
    Red,
}

/// The style of a run.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct AnsiStyle {
    /// Its tone.
    pub tone: AnsiTone,
    /// Its background, if any.
    pub background: Option<AnsiBackground>,
    /// Bold.
    pub bold: bool,
    /// Dim.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Foreground and background swapped.
    pub inverse: bool,
    /// An OSC 8 link's target.
    pub link: Option<Rc<str>>,
}

/// A run of text in one style.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AnsiRun {
    /// The text.
    pub text: String,
    /// Its style.
    pub style: AnsiStyle,
}

/// One line of output.
pub type AnsiLine = Rc<[AnsiRun]>;

/// An incremental parser: [`Self::feed`] the whole output so far each time; what extends the last call is parsed
/// alone, finished lines kept as they were.
#[derive(Clone, Debug, Default)]
pub struct AnsiParser {
    fed: String,
    lines: Vec<AnsiLine>,
    current: Vec<AnsiRun>,
    rewind: bool,
    style: AnsiStyle,
    pending: String,
}

/// `text` with its escape codes removed and carriage returns applied: what a copy takes.
#[must_use]
pub fn strip_ansi(text: &str) -> String {
    let mut p = AnsiParser::default();
    p.feed(text);
    p.lines()
        .iter()
        .map(|l| l.iter().map(|r| r.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` parsed into lines.
#[must_use]
pub fn parse_ansi(text: &str) -> Vec<AnsiLine> {
    let mut p = AnsiParser::default();
    p.feed(text);
    p.lines()
}

impl AnsiParser {
    /// Take the whole output so far. Returns whether it started over (the output no longer extends the last).
    pub fn feed(&mut self, text: &str) -> bool {
        let restart = !text.starts_with(self.fed.as_str());
        if restart {
            *self = Self::default();
        }
        let added = text.get(self.fed.len()..).unwrap_or_default().to_owned();
        self.fed.push_str(&added);
        let mut input = std::mem::take(&mut self.pending);
        input.push_str(&added);
        self.parse(&input);
        restart
    }

    /// Every line, the one being written last (when it has anything).
    #[must_use]
    pub fn lines(&self) -> Vec<AnsiLine> {
        let mut all = self.lines.clone();
        if !self.current.is_empty() {
            all.push(Rc::from(self.current.clone()));
        }
        all
    }

    fn push_char(&mut self, c: char) {
        if self.rewind {
            self.current.clear();
            self.rewind = false;
        }
        match self.current.last_mut() {
            Some(run) if run.style == self.style => run.text.push(c),
            _ => self.current.push(AnsiRun {
                text: c.to_string(),
                style: self.style.clone(),
            }),
        }
    }

    fn end_line(&mut self) {
        self.rewind = false;
        let line = std::mem::take(&mut self.current);
        self.lines.push(Rc::from(line));
    }

    fn parse(&mut self, input: &str) {
        let mut chars = input.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            match c {
                '\n' => self.end_line(),
                '\r' => {
                    if chars.peek().is_some_and(|(_, n)| *n == '\n') {
                        continue;
                    }
                    if chars.peek().is_none() {
                        // A lone `\r` at the end may be half of `\r\n`: wait for the next chunk.
                        self.pending = "\r".to_owned();
                        return;
                    }
                    self.rewind = true;
                }
                '\x1b' => {
                    let rest = input.get(at..).unwrap_or_default();
                    match escape(rest) {
                        Escape::Incomplete => {
                            self.pending = rest.to_owned();
                            return;
                        }
                        Escape::Done { len, action } => {
                            self.apply(action);
                            // Skip the rest of the sequence.
                            let end = at.saturating_add(len);
                            while chars.peek().is_some_and(|(i, _)| *i < end) {
                                chars.next();
                            }
                        }
                    }
                }
                '\t' => {
                    for _ in 0..4 {
                        self.push_char(' ');
                    }
                }
                c if c.is_control() => {}
                c => self.push_char(c),
            }
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Sgr(params) => sgr(&mut self.style, &params),
            Action::Link(target) => self.style.link = target.map(Rc::from),
            Action::EraseLine => self.current.clear(),
            Action::Ignore => {}
        }
    }
}

enum Action {
    Sgr(Vec<u16>),
    Link(Option<String>),
    EraseLine,
    Ignore,
}

enum Escape {
    Incomplete,
    Done { len: usize, action: Action },
}

/// The escape sequence `s` starts with.
fn escape(s: &str) -> Escape {
    let bytes = s.as_bytes();
    match bytes.get(1) {
        None => Escape::Incomplete,
        Some(b'[') => {
            // ECMA-48: parameter and intermediate bytes are 0x20–0x3F, the final byte 0x40–0x7E. Any other byte (a
            // newline, a control) aborts the sequence and is then read as itself.
            let Some(end) = bytes.iter().skip(2).position(|b| !(0x20..=0x3f).contains(b)) else {
                return Escape::Incomplete;
            };
            let end = end.saturating_add(2);
            if !bytes.get(end).is_some_and(|b| (0x40..=0x7e).contains(b)) {
                return Escape::Done {
                    len: end,
                    action: Action::Ignore,
                };
            }
            let params = s.get(2..end).unwrap_or_default();
            let action = match bytes.get(end) {
                Some(b'm') => Action::Sgr(params.split(';').map(|p| p.parse::<u16>().unwrap_or(0)).collect()),
                Some(b'K') if params == "2" || params.is_empty() || params == "0" => Action::EraseLine,
                _ => Action::Ignore,
            };
            Escape::Done {
                len: end.saturating_add(1),
                action,
            }
        }
        Some(b']') => {
            // OSC: to BEL or ST (`ESC \`).
            let body_start = 2;
            let mut i = body_start;
            loop {
                match bytes.get(i) {
                    None => return Escape::Incomplete,
                    // A newline never belongs to an OSC body: the sequence was cut, the line goes on.
                    Some(b'\n') => {
                        return Escape::Done {
                            len: i,
                            action: Action::Ignore,
                        };
                    }
                    Some(7) => {
                        let body = s.get(body_start..i).unwrap_or_default();
                        return Escape::Done {
                            len: i.saturating_add(1),
                            action: osc(body),
                        };
                    }
                    Some(0x1b) => match bytes.get(i.saturating_add(1)) {
                        None => return Escape::Incomplete,
                        Some(b'\\') => {
                            let body = s.get(body_start..i).unwrap_or_default();
                            return Escape::Done {
                                len: i.saturating_add(2),
                                action: osc(body),
                            };
                        }
                        Some(_) => i = i.saturating_add(1),
                    },
                    Some(_) => i = i.saturating_add(1),
                }
            }
        }
        Some(_) => Escape::Done {
            len: 2,
            action: Action::Ignore,
        },
    }
}

fn osc(body: &str) -> Action {
    match body.strip_prefix("8;") {
        Some(rest) => {
            let target = rest.split_once(';').map_or("", |(_, url)| url);
            Action::Link((!target.is_empty()).then(|| target.to_owned()))
        }
        None => Action::Ignore,
    }
}

/// Apply SGR `params` to `style`.
fn sgr(style: &mut AnsiStyle, params: &[u16]) {
    let link = style.link.clone();
    let mut i = 0_usize;
    while let Some(&p) = params.get(i) {
        match p {
            0 => {
                *style = AnsiStyle::default();
                style.link.clone_from(&link);
            }
            1 => style.bold = true,
            2 => style.dim = true,
            3 => style.italic = true,
            4 => style.underline = true,
            7 => style.inverse = true,
            22 => {
                style.bold = false;
                style.dim = false;
            }
            23 => style.italic = false,
            24 => style.underline = false,
            27 => style.inverse = false,
            30..=37 => style.tone = base_tone(p.saturating_sub(30), false),
            90..=97 => style.tone = base_tone(p.saturating_sub(90), true),
            39 => style.tone = AnsiTone::Default,
            40..=47 => style.background = Some(base_background(p.saturating_sub(40))),
            100..=107 => style.background = Some(base_background(p.saturating_sub(100))),
            49 => style.background = None,
            38 | 48 => {
                let (rgb, used) = extended(params.get(i.saturating_add(1)..).unwrap_or_default());
                i = i.saturating_add(used);
                if let Some(rgb) = rgb {
                    if p == 38 {
                        style.tone = tone_of(rgb);
                    } else {
                        style.background = Some(if tone_of(rgb) == AnsiTone::Red {
                            AnsiBackground::Red
                        } else {
                            AnsiBackground::Fill
                        });
                    }
                }
            }
            _ => {}
        }
        i = i.saturating_add(1);
    }
}

/// A 256-colour (`5;n`) or truecolour (`2;r;g;b`) value and how many parameters it took.
fn extended(rest: &[u16]) -> (Option<[u8; 3]>, usize) {
    let byte = |v: Option<&u16>| v.and_then(|v| u8::try_from(*v).ok());
    match rest.first() {
        Some(5) => (byte(rest.get(1)).map(palette), 2),
        Some(2) => match (byte(rest.get(1)), byte(rest.get(2)), byte(rest.get(3))) {
            (Some(r), Some(g), Some(b)) => (Some([r, g, b]), 4),
            _ => (None, 4),
        },
        _ => (None, 0),
    }
}

/// The xterm 256-colour palette.
fn palette(n: u8) -> [u8; 3] {
    const BASE: [[u8; 3]; 16] = [
        [0, 0, 0],
        [205, 0, 0],
        [0, 205, 0],
        [205, 205, 0],
        [0, 0, 238],
        [205, 0, 205],
        [0, 205, 205],
        [229, 229, 229],
        [127, 127, 127],
        [255, 0, 0],
        [0, 255, 0],
        [255, 255, 0],
        [92, 92, 255],
        [255, 0, 255],
        [0, 255, 255],
        [255, 255, 255],
    ];
    match n {
        0..=15 => BASE.get(usize::from(n)).copied().unwrap_or([0, 0, 0]),
        16..=231 => {
            let i = n.saturating_sub(16);
            let step = |v: u8| {
                if v == 0 {
                    0
                } else {
                    v.saturating_mul(40).saturating_add(55)
                }
            };
            [step(i / 36), step((i / 6) % 6), step(i % 6)]
        }
        _ => {
            let v = n.saturating_sub(232).saturating_mul(10).saturating_add(8);
            [v, v, v]
        }
    }
}

/// The tone a colour folds onto: red; grays by lightness; yellow strong; green default; the rest muted.
fn tone_of([r, g, b]: [u8; 3]) -> AnsiTone {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    if max.saturating_sub(min) < 40 {
        return if max < 140 { AnsiTone::Subtle } else { AnsiTone::Default };
    }
    if r == max && g < 110 && b < 110 {
        AnsiTone::Red
    } else if r > 150 && g > 150 && b < 120 {
        AnsiTone::Strong
    } else if g == max && r < 150 && b < 150 {
        AnsiTone::Default
    } else {
        AnsiTone::Muted
    }
}

fn base_tone(n: u16, bright: bool) -> AnsiTone {
    match (n, bright) {
        (1, _) => AnsiTone::Red,
        (3, _) | (7, true) => AnsiTone::Strong,
        (2 | 7, _) => AnsiTone::Default,
        (4..=6, _) => AnsiTone::Muted,
        _ => AnsiTone::Subtle,
    }
}

fn base_background(n: u16) -> AnsiBackground {
    if n == 1 {
        AnsiBackground::Red
    } else {
        AnsiBackground::Fill
    }
}

/// A line as spans in `t`'s colours.
fn spans(t: ChatcnTokens, line: &AnsiLine, on_link: Option<&Callback<String>>) -> Vec<Span> {
    if line.iter().all(|r| r.text.is_empty()) {
        return vec![span(" ")];
    }
    line.iter()
        .map(|run| {
            let s = &run.style;
            let mut fg = match s.tone {
                AnsiTone::Default | AnsiTone::Strong => t.fg,
                AnsiTone::Red => t.status.red.fg,
                AnsiTone::Muted => t.fg_muted,
                AnsiTone::Subtle => t.fg_subtle,
            };
            if s.dim {
                fg = t.fg_subtle;
            }
            let mut bg = s.background.map(|b| match b {
                AnsiBackground::Fill => t.fill,
                AnsiBackground::Red => t.status.red.bg,
            });
            if s.inverse {
                bg = Some(fg);
                fg = t.bg;
            }
            let weight = if s.bold || s.tone == AnsiTone::Strong {
                if s.bold { 600 } else { 500 }
            } else {
                400
            };
            let mut out = span(run.text.clone())
                .text_color(fg)
                .font_weight(weight)
                .italic(s.italic)
                .underline(s.underline || s.link.is_some());
            if let Some(bg) = bg {
                out = out.background(bg);
            }
            if let (Some(url), Some(f)) = (&s.link, on_link) {
                let (url, f) = (url.to_string(), f.clone());
                out = out.cursor(Cursor::Pointer).on_click(move |_| {
                    let _ = f.call(url.clone());
                });
            }
            out
        })
        .collect()
}

/// What an ANSI output shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct AnsiOutputProps {
    /// The output so far, escape codes and all.
    pub text: Value<String>,
    /// The command, shown after `$`.
    pub command: Value<Option<String>>,
    /// Still running: a spinner, Running, and the view follows the bottom.
    pub streaming: Value<bool>,
    /// How it exited: non-zero is a failure, in red with an icon.
    pub exit_code: Value<Option<i32>>,
    /// How long it ran, in milliseconds.
    pub duration_ms: Value<Option<u64>>,
    /// Wrap long lines; off, as a terminal.
    pub wrap: Value<bool>,
    /// The output's largest height before it scrolls; 320 by default.
    pub max_height: Value<f32>,
    /// Lines drawn before "Show full output"; 500 by default.
    pub max_lines: Value<usize>,
    /// The output alone.
    pub hide_header: Value<bool>,
    /// An OSC 8 link pressed.
    pub on_link: Option<Callback<String>>,
}

impl Default for AnsiOutputProps {
    fn default() -> Self {
        Self {
            text: Value::Fixed(String::new()),
            command: Value::Fixed(None),
            streaming: Value::Fixed(false),
            exit_code: Value::Fixed(None),
            duration_ms: Value::Fixed(None),
            wrap: Value::Fixed(false),
            max_height: Value::Fixed(320.0),
            max_lines: Value::Fixed(500),
            hide_header: Value::Fixed(false),
            on_link: None,
        }
    }
}

impl AnsiOutputProps {
    value_setters!(
        /// Set [`text`](Self::text): a value or a closure.
        text: String,
        /// Set [`command`](Self::command): a value or a closure.
        command: Option<String>,
        /// Set [`streaming`](Self::streaming): a value or a closure.
        streaming: bool,
        /// Set [`exit_code`](Self::exit_code): a value or a closure.
        exit_code: Option<i32>,
        /// Set [`duration_ms`](Self::duration_ms): a value or a closure.
        duration_ms: Option<u64>,
        /// Set [`wrap`](Self::wrap): a value or a closure.
        wrap: bool,
        /// Set [`max_height`](Self::max_height): a value or a closure.
        max_height: f32,
        /// Set [`max_lines`](Self::max_lines): a value or a closure.
        max_lines: usize,
        /// Set [`hide_header`](Self::hide_header): a value or a closure.
        hide_header: bool,
    );

    /// Set [`on_link`](Self::on_link): `f(url)`.
    #[must_use]
    pub fn on_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_link = Some(Callback::new(f));
        self
    }
}

/// Terminal output.
#[must_use]
pub fn ansi_output(props: AnsiOutputProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let parser = Signal::new(AnsiParser::default());
        let text = props.text.clone();
        let lines = Rows::new(move || {
            let t = crate::read(&text);
            parser.update(|p| {
                let _ = p.feed(&t);
            });
            parser.with_untracked(AnsiParser::lines)
        });
        let full = Signal::new(false);
        let max_lines = props.max_lines.clone();
        let hidden_count = gui::Computed::new(move || {
            if full.get() {
                0
            } else {
                lines.len().saturating_sub(crate::read(&max_lines))
            }
        });
        let hidden = move || hidden_count.get();
        let streaming = props.streaming.clone();
        let is_streaming = move || crate::read(&streaming);
        let exit = props.exit_code.clone();
        let failed = {
            let exit = exit.clone();
            move || crate::read(&exit).is_some_and(|e| e != 0)
        };
        let words = {
            let is_streaming = is_streaming.clone();
            let exit = exit;
            move || {
                if is_streaming() {
                    return None;
                }
                crate::read(&exit).map(|e| {
                    if e == 0 {
                        "Command finished".to_owned()
                    } else {
                        format!("Command failed with exit code {e}")
                    }
                })
            }
        };
        let scroll = ScrollHandle::new();
        let busy = is_streaming.clone();
        follow(scroll, is_streaming);
        let wrap = props.wrap.clone();
        let max_height = props.max_height.clone();
        let on_link = props.on_link.clone();
        let hide_header = props.hide_header.clone();
        let header_props = props.clone();
        let copier = use_copy();
        let copy_text = props.text;
        let failed_border = failed;
        div()
            .named("ansi-output")
            // Output still coming in while the command runs (`aria-busy`).
            .aria_busy(busy)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .border(1.0)
            .border_color(move || {
                if failed_border() {
                    c.get().status.red.border
                } else {
                    c.get().border
                }
            })
            .radius(move || c.get().radius.lg)
            .background(move || c.get().card)
            .overflow(Overflow::Hidden)
            .child(show(
                move || !crate::read(&hide_header),
                move || header(c, &header_props, copier, copy_text.clone()),
            ))
            .child(show(
                move || hidden() > 0,
                move || {
                    div().padding_x(8.0).padding_top(6.0).child(
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                            .named("ansi-output-full")
                            .child(text_bound(move || {
                                format!("Show full output ({} lines hidden)", hidden())
                            }))
                            .on_click(move |_| full.set(true)),
                    )
                },
            ))
            .child(
                div()
                    .named("ansi-output-body")
                    .role(Role::ScrollView)
                    .aria_label("Command output".to_owned())
                    .focusable()
                    .track_scroll(&scroll)
                    .max_height(move || Length::Px(crate::read(&max_height)))
                    .overflow(Overflow::Scroll)
                    .padding(12.0)
                    .font_family(move || c.mono())
                    .text_size(12.5)
                    .line_height(LineHeight::Px(19.0))
                    .direction(Direction::Ltr)
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(each(
                                move || {
                                    let from = hidden();
                                    (from..lines.len()).collect::<Vec<_>>()
                                },
                                |i| *i,
                                move |row| {
                                    let i = row.key();
                                    let wrap = wrap.clone();
                                    let on_link = on_link.clone();
                                    lines_row(c, lines, i, move || crate::read(&wrap), on_link)
                                },
                            )),
                    ),
            )
            .child(announcer("ansi-output-status", words))
    })
    .into_element()
}

/// Line `i`, drawn from its own row signal: a new line elsewhere does not draw it again.
fn lines_row(
    c: ChatcnHandle,
    lines: Rows<AnsiLine>,
    i: usize,
    wrap: impl Fn() -> bool + 'static,
    on_link: Option<Callback<String>>,
) -> Element {
    lines.signal(i).map_or_else(
        || div().into_element(),
        |line| {
            text_spans(move || line.with(|l| spans(c.get(), l, on_link.as_ref())))
                .named("ansi-output-line")
                .nowrap(move || !wrap())
                .into_element()
        },
    )
}

/// Follow the bottom while the reader is there: content that grows while it follows scrolls to the end; a
/// scroll up (wheel or keys) lets go at once, and coming back to the bottom follows again.
fn follow(scroll: ScrollHandle, streaming: impl Fn() -> bool + 'static) {
    let following = Signal::new(true);
    let last_max = Signal::new(0.0_f32);
    scroll.on_layout(move |l| {
        let max = l.max.1;
        let at_bottom = l.offset.1 >= max - 2.0;
        let grew = max > last_max.get_untracked() + 0.5;
        last_max.set(max);
        if !grew {
            following.set(at_bottom);
            return false;
        }
        if following.get_untracked() && gui::untrack(&streaming) && !at_bottom {
            scroll.scroll_to((0.0, f32::MAX));
            return true;
        }
        false
    });
}

fn header(c: ChatcnHandle, p: &AnsiOutputProps, copier: crate::hooks::Copier, copy_text: Value<String>) -> Div {
    let command = p.command.clone();
    let has_command = p.command.clone();
    let streaming = p.streaming.clone();
    let exit = p.exit_code.clone();
    let exit_label = p.exit_code.clone();
    let duration = p.duration_ms.clone();
    div()
        .named("ansi-output-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_left(12.0)
        .padding_right(6.0)
        .height(36.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .font_family(move || c.mono())
        .text_size(12.5)
        .child(show(
            move || crate::read(&has_command).is_some(),
            move || {
                let command = command.clone();
                div()
                    .display(Display::Flex)
                    .gap(6.0)
                    .min_width(0.0)
                    .child(text("$").aria_hidden(true).text_color(move || c.get().fg_subtle))
                    .child(
                        text_bound(move || crate::read(&command).unwrap_or_default())
                            .named("ansi-output-command")
                            .truncate(true)
                            .nowrap(true)
                            .text_color(move || c.get().fg),
                    )
            },
        ))
        .child(div().flex_grow(1.0))
        .child(
            div()
                .named("ansi-output-state")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .tabular_nums(true)
                .text_size(12.0)
                .font_family(FontFamily::INTER)
                .text_color(move || c.get().fg_muted)
                .child(dynamic_state(c, streaming, exit))
                .child(text_bound(move || {
                    let code = crate::read(&exit_label);
                    let mut parts = Vec::new();
                    if let Some(e) = code {
                        parts.push(format!("Exit {e}"));
                    }
                    if let Some(ms) = crate::read(&duration) {
                        parts.push(format_duration(std::time::Duration::from_millis(ms)));
                    }
                    parts.join(" · ")
                })),
        )
        .child(copy_button(c, copier, move || strip_ansi(&crate::read(&copy_text))))
}

/// Running with a spinner, a red cross for a failure, nothing otherwise.
fn dynamic_state(c: ChatcnHandle, streaming: Value<bool>, exit: Value<Option<i32>>) -> gui::component::Dynamic {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum State {
        Running,
        Failed,
        Quiet,
    }
    gui::component::dynamic_view(
        move || {
            if crate::read(&streaming) {
                State::Running
            } else if crate::read(&exit).is_some_and(|e| e != 0) {
                State::Failed
            } else {
                State::Quiet
            }
        },
        move |s| match s {
            State::Running => div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .child(shadcn::spinner().size(12.0))
                .child(text("Running")),
            State::Failed => div()
                .named("ansi-output-failed")
                .text_color(move || c.get().status.red.fg)
                .child(icon(Icon::CircleX).size(14.0)),
            State::Quiet => div(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(lines: &[AnsiLine]) -> Vec<String> {
        lines
            .iter()
            .map(|l| l.iter().map(|r| r.text.as_str()).collect())
            .collect()
    }

    #[test]
    fn a_cut_escape_ends_at_the_newline_and_keeps_it() {
        assert_eq!(plain(&parse_ansi("first\x1b[31\nsecond")), ["first", "second"]);
        assert_eq!(plain(&parse_ansi("a\x1b]8;;http://x\nb")), ["a", "b"]);
        let mut p = AnsiParser::default();
        p.feed("first\x1b[3");
        p.feed("first\x1b[31\nsecond");
        assert_eq!(plain(&p.lines()), ["first", "second"], "the same in pieces");
    }

    #[test]
    fn colours_fold_onto_tones_and_carriage_returns_rewind() {
        let lines = parse_ansi("\x1b[31mFAIL\x1b[0m ok\n\x1b[90mgray\x1b[39m\nprogress 10%\rprogress 100%\n");
        assert_eq!(plain(&lines), ["FAIL ok", "gray", "progress 100%"]);
        let first = lines.first().expect("a line");
        assert_eq!(first.first().map(|r| r.style.tone), Some(AnsiTone::Red));
        assert_eq!(first.get(1).map(|r| r.style.tone), Some(AnsiTone::Default));
        assert_eq!(
            parse_ansi("\x1b[38;5;196mx")
                .first()
                .and_then(|l| l.first())
                .map(|r| r.style.tone),
            Some(AnsiTone::Red)
        );
        assert_eq!(
            parse_ansi("\x1b[38;2;250;200;20mx")
                .first()
                .and_then(|l| l.first())
                .map(|r| r.style.tone),
            Some(AnsiTone::Strong)
        );
    }

    #[test]
    fn feeding_in_pieces_equals_parsing_at_once_and_keeps_finished_lines() {
        let whole =
            "\x1b[1mbuild\x1b[22m\r\n\x1b]8;;https://x.dev\x07link\x1b]8;;\x07 done\n\x1b[32m✓\x1b[0m 12 passed\n";
        let mut p = AnsiParser::default();
        let mut kept: Option<AnsiLine> = None;
        for end in 0..=whole.len() {
            let Some(prefix) = whole.get(..end) else { continue };
            assert!(!p.feed(prefix), "a longer prefix extends the last");
            if let Some(first) = p.lines.first() {
                match &kept {
                    Some(k) => assert!(Rc::ptr_eq(k, first), "a finished line is never rebuilt"),
                    None => kept = Some(Rc::clone(first)),
                }
            }
        }
        assert_eq!(p.lines(), parse_ansi(whole));
        assert_eq!(strip_ansi(whole), "build\nlink done\n✓ 12 passed");
        let link = parse_ansi(whole);
        let second = link.get(1).and_then(|l| l.first()).expect("a run");
        assert_eq!(second.style.link.as_deref(), Some("https://x.dev"));
    }
}
