//! Syntax highlighting (`ui/code-block/highlighter.ts` and
//! `useHighlightedCode.ts`): Shiki's tokens and its `github-light` and
//! `github-dark` colours, from irosashi, a Rust port of Shiki's TextMate
//! engine whose tokens are byte-identical to it (ADR-0002).
//!
//! [`Highlighted`] is a text and its tokens. It follows edits, tokenizing
//! only the lines an edit changes the colours of, in slices as small as
//! its caller asks for. The code block draws from it, and
//! [`Highlighted::colors`] colours a text input
//! ([`gui::TextInput::line_colors`]).

use std::cell::OnceCell;
#[cfg(test)]
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use gui::{Color, ColorRun, LineColors};
#[cfg(test)]
use irosashi::CodeToTokensOptions;
use irosashi::{Highlighter, HighlighterBuilder, Session, StateStack, Theme, TokenizeOptions};

use crate::Scheme;

mod ansi;
#[cfg(test)]
mod tests;

/// One token of a highlighted line: its text and its colour in each theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TokenColors {
    pub light: Color,
    pub dark: Color,
}

/// A run of a code line in one colour; no colour takes the block's text colour.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HighlightedToken {
    pub content: String,
    pub colors: Option<TokenColors>,
}

/// The languages highlighted and the names they also go by, as shadcn-vue's
/// `highlighter.ts` lists them, plus those a project's files are opened in:
/// Go, Rust, Swift, TOML and XML; `ansi` reads terminal colours.
const LANGUAGES: &[&str] = &[
    "bash",
    "css",
    "diff",
    "go",
    "html",
    "javascript",
    "json",
    "jsx",
    "markdown",
    "python",
    "rust",
    "sql",
    "swift",
    "toml",
    "tsx",
    "typescript",
    "vue",
    "xml",
    "yaml",
];
const ALIASES: &[(&str, &str)] = &[
    ("js", "javascript"),
    ("md", "markdown"),
    ("py", "python"),
    ("rs", "rust"),
    ("sh", "bash"),
    ("shell", "bash"),
    ("shellscript", "bash"),
    ("ts", "typescript"),
    ("yml", "yaml"),
    ("zsh", "bash"),
];

/// The longest line tokenized, in bytes: a longer one (minified code) is
/// left in the text's own colour.
const LONGEST_LINE: usize = 10_000;

/// The language of the file at `path`, by its name, then by its extension;
/// `None` for one that is not highlighted. The name is one
/// [`Highlighted::new`] and [`crate::CodeBlock::language`] take.
#[must_use]
pub fn language_of_path(path: &str) -> Option<&'static str> {
    let name = path.rsplit(['/', '\\']).next()?;
    if name == "Cargo.lock" {
        return Some("toml");
    }
    let (_, extension) = name.rsplit_once('.')?;
    Some(match extension.to_lowercase().as_str() {
        "bash" | "sh" | "zsh" => "bash",
        "css" => "css",
        "diff" | "patch" => "diff",
        "go" => "go",
        "htm" | "html" => "html",
        "cjs" | "js" | "mjs" => "javascript",
        "json" | "jsonc" => "json",
        "jsx" => "jsx",
        "markdown" | "md" => "markdown",
        "py" | "pyi" => "python",
        "rs" => "rust",
        "sql" => "sql",
        "swift" => "swift",
        "toml" => "toml",
        "tsx" => "tsx",
        "cts" | "mts" | "ts" => "typescript",
        "vue" => "vue",
        "plist" | "svg" | "xml" => "xml",
        "yaml" | "yml" => "yaml",
        _ => return None,
    })
}

/// The grammar `language` names (Shiki calls `bash` `shellscript`), or `None`
/// for one that is not listed.
fn grammar(language: &str) -> Option<&'static str> {
    let name = language.to_lowercase();
    let listed = if name == "ansi" {
        Some("ansi")
    } else {
        LANGUAGES
            .iter()
            .copied()
            .find(|l| *l == name)
            .or_else(|| ALIASES.iter().find(|(a, _)| *a == name).map(|(_, l)| *l))
    };
    listed.map(|l| if l == "bash" { "shellscript" } else { l })
}

/// Share the bundled grammars, themes and compiled patterns across texts.
/// Irosashi 0.3.1 also retains document-derived patterns in this store
/// for its lifetime (issue 780).
fn highlighting() -> Option<&'static Highlighter> {
    static ASSETS: OnceLock<Option<Highlighter>> = OnceLock::new();
    ASSETS.get_or_init(build_highlighter).as_ref()
}

/// What a line leaves open to the next: a comment, a string, a colour.
#[derive(Clone, Default, PartialEq, Eq)]
struct End {
    grammar: Option<StateStack>,
    sgr: ansi::Sgr,
}

struct Tokenizer(Option<Mode>);

enum Mode {
    Grammar(Box<Session>, Arc<Theme>, Arc<Theme>),
    Ansi(Box<(ansi::Palette, ansi::Palette)>),
}

impl Tokenizer {
    fn new(language: Option<&str>) -> Self {
        Self(language.and_then(grammar).and_then(|name| {
            let h = highlighting()?;
            if name == "ansi" {
                Some(Mode::Ansi(Box::new((
                    ansi::Palette::of(h, "github-light")?,
                    ansi::Palette::of(h, "github-dark")?,
                ))))
            } else {
                Some(Mode::Grammar(
                    Box::new(h.session(name).ok()?),
                    h.registry().theme("github-light").ok()?,
                    h.registry().theme("github-dark").ok()?,
                ))
            }
        }))
    }

    fn line(&mut self, line: &str, before: &End, first: bool) -> (End, Vec<HighlightedToken>) {
        let mut end = before.clone();
        let tokens = match &mut self.0 {
            Some(Mode::Grammar(session, light, dark)) if line.len() <= LONGEST_LINE => {
                let initial;
                let state = match &before.grammar {
                    Some(state) => state,
                    None => {
                        initial = session.initial_state();
                        &initial
                    }
                };
                let result = session.tokenize_line(line, state, first, TokenizeOptions::default());
                end.grammar = Some(result.state);
                result
                    .tokens
                    .iter()
                    .map(|token| {
                        let mut color = |theme: &Arc<Theme>| {
                            let id = session
                                .style(theme, token.scopes)
                                .color
                                .unwrap_or_else(|| theme.default_foreground_id());
                            parse_hex(theme.color(id))
                        };
                        HighlightedToken {
                            content: token.text(line).to_owned(),
                            colors: color(light)
                                .zip(color(dark))
                                .map(|(light, dark)| TokenColors { light, dark }),
                        }
                    })
                    .collect()
            }
            Some(Mode::Ansi(palettes)) => ansi::tokenize_line(&palettes.0, &palettes.1, &mut end.sgr, line),
            Some(Mode::Grammar(..)) | None => vec![HighlightedToken {
                content: line.to_owned(),
                colors: None,
            }],
        };
        (end, tokens)
    }
}

/// A line of a [`Highlighted`].
struct Line {
    text: Rc<str>,
    /// What the line before left open when this one was tokenized; `None`
    /// once its text changed.
    start: Option<End>,
    end: End,
    tokens: Rc<Vec<HighlightedToken>>,
    /// `tokens` as an input paints them, light and dark, once asked for.
    runs: [OnceCell<Arc<[ColorRun]>>; 2],
    /// Its text, or the line before it, changed since it was tokenized.
    waiting: bool,
}

impl Line {
    fn new(text: &str) -> Self {
        Self {
            text: Rc::from(text),
            start: None,
            end: End::default(),
            tokens: Rc::default(),
            runs: Default::default(),
            waiting: true,
        }
    }
}

/// A text and its syntax colours, kept through edits.
///
/// [`set_text`](Self::set_text) takes the text as it is now, and
/// [`advance`](Self::advance) tokenizes the lines that needs, from the top
/// down. A line tokenizes from what the line before left open, so an edit
/// costs the lines it changed and those after them up to the first that
/// starts as it did.
///
/// ```
/// use shadcn::syntax::{Highlighted, language_of_path};
///
/// let mut code = Highlighted::new(language_of_path("src/main.rs"));
/// code.set_text("fn main() {}\n");
/// // At most about 4 KiB at a time, so a frame is never held up.
/// while code.advance(4096) {}
/// let colors = code.colors(shadcn::Scheme::Dark);
/// assert_eq!(colors.lines().len(), 2);
/// ```
pub struct Highlighted {
    tokenizer: Tokenizer,
    lines: Vec<Line>,
    /// No line before this one waits.
    next: usize,
}

impl Highlighted {
    /// An empty text in `language`, a name or an alias; one that is not
    /// highlighted, or `None`, gives a text with no colours.
    #[must_use]
    pub fn new(language: Option<&str>) -> Self {
        Self {
            tokenizer: Tokenizer::new(language),
            lines: Vec::new(),
            next: 0,
        }
    }

    /// Take `text` in place of the text before. The lines both start and
    /// end with keep their colours; those between show the ones they had
    /// until [`advance`](Self::advance) reaches them.
    pub fn set_text(&mut self, text: &str) {
        let new: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
        let same = |(line, text): &(&Line, &&str)| line.text.as_ref() == **text;
        let head = self.lines.iter().zip(&new).take_while(same).count();
        let rest = self.lines.len().min(new.len()).saturating_sub(head);
        let tail = self
            .lines
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take(rest)
            .take_while(same)
            .count();
        let mut after = self.lines.split_off(self.lines.len().saturating_sub(tail));
        let mut between = self.lines.split_off(head).into_iter();
        let changed = new.len().saturating_sub(head).saturating_sub(tail);
        for text in new.into_iter().skip(head).take(changed) {
            self.lines.push(match between.next() {
                Some(line) if line.text.as_ref() == text => line,
                Some(line) => Line {
                    text: Rc::from(text),
                    start: None,
                    waiting: true,
                    ..line
                },
                None => Line::new(text),
            });
        }
        // It may follow another line now.
        if let Some(line) = after.first_mut() {
            line.waiting = true;
        }
        self.lines.append(&mut after);
        self.next = self.next.min(head);
    }

    /// Tokenize lines that wait, from the top, until `bytes` of source are
    /// done, and one line at least. Whether some still wait.
    pub fn advance(&mut self, bytes: usize) -> bool {
        self.tokenize(bytes);
        self.lines.iter().skip(self.next).any(|line| line.waiting)
    }

    /// [`Self::advance`], counting the lines tokenized.
    pub(crate) fn tokenize(&mut self, bytes: usize) -> usize {
        let mut count = 0_usize;
        let mut spent = 0_usize;
        let mut before = self
            .next
            .checked_sub(1)
            .and_then(|i| self.lines.get(i))
            .map(|line| line.end.clone())
            .unwrap_or_default();
        while let Some(line) = self.lines.get_mut(self.next) {
            if line.waiting && line.start.as_ref() != Some(&before) {
                if count > 0 && spent >= bytes {
                    break;
                }
                let (end, tokens) = self.tokenizer.line(&line.text, &before, self.next == 0);
                count = count.saturating_add(1);
                spent = spent.saturating_add(line.text.len());
                if *line.tokens != tokens {
                    line.tokens = Rc::new(tokens);
                    line.runs = Default::default();
                }
                line.start = Some(before);
                line.end = end;
            }
            line.waiting = false;
            before = line.end.clone();
            self.next = self.next.saturating_add(1);
            if let Some(following) = self.lines.get_mut(self.next)
                && following.start.as_ref() != Some(&before)
            {
                following.waiting = true;
            }
        }
        count
    }

    /// Each line's text and tokens.
    pub(crate) fn lines(&self) -> impl ExactSizeIterator<Item = (&Rc<str>, &Rc<Vec<HighlightedToken>>)> {
        self.lines.iter().map(|line| (&line.text, &line.tokens))
    }

    /// The colours for a text input that shows this text
    /// ([`gui::TextInput::line_colors`]). Lines unchanged since the last
    /// call share theirs with it. Terminal colours (`ansi`) give none: the
    /// escapes they come from are part of the text an input shows.
    #[must_use]
    pub fn colors(&self, scheme: Scheme) -> LineColors {
        let plain = matches!(self.tokenizer.0, Some(Mode::Ansi(_)) | None);
        LineColors::new(
            self.lines
                .iter()
                .map(|line| {
                    if plain {
                        return Arc::default();
                    }
                    let [light, dark] = &line.runs;
                    let kept = match scheme {
                        Scheme::Light => light,
                        Scheme::Dark => dark,
                    };
                    Arc::clone(kept.get_or_init(|| runs(&line.tokens, scheme)))
                })
                .collect(),
        )
    }
}

/// `tokens` as runs of colour by byte offset; none for a line left plain.
fn runs(tokens: &[HighlightedToken], scheme: Scheme) -> Arc<[ColorRun]> {
    let mut end = 0_usize;
    tokens
        .iter()
        .map(|token| {
            end = end.saturating_add(token.content.len());
            let colors = token.colors?;
            Some(ColorRun {
                end: u32::try_from(end).ok()?,
                color: match scheme {
                    Scheme::Light => colors.light,
                    Scheme::Dark => colors.dark,
                },
            })
        })
        .collect::<Option<Vec<_>>>()
        .map_or_else(Arc::default, Arc::from)
}

/// The grammars and themes highlighted with, as irosashi's files (vendored in `assets/irosashi/`, see its
/// PROVENANCE.md). irosashi's own bundle (257 grammars, 65 themes, 8.6 MB) is not taken.
///
/// The rule: shadcn-vue's languages plus Go, Rust, Swift, TOML and XML are coloured, and the grammars those embed or take injected
/// (`html` embeds `css` and `javascript`, `vue` its template and directives, `markdown-vue` a Vue fence in Markdown,
/// `es-tag-*` tagged templates), and nothing else: `scss` inside Vue or a `c` fence in Markdown is
/// uncoloured, as in shadcn-vue, and so is Java inside XML.
mod assets {
    macro_rules! files {
        ($dir:literal: $($name:literal),+ $(,)?) => {
            &[$(($name, include_bytes!(concat!("../assets/irosashi/", $dir, "/", $name, ".json")))),+]
        };
    }

    pub(super) const GRAMMARS: &[(&str, &[u8])] = files!("grammars":
        "css", "diff", "es-tag-css", "es-tag-html", "es-tag-sql", "go", "html", "html-derivative", "javascript", "json",
        "jsx", "markdown", "markdown-vue", "python", "rust", "shellscript", "sql", "swift", "toml", "tsx", "typescript", "vue",
        "vue-directives", "vue-interpolations", "xml", "yaml");
    pub(super) const THEMES: &[(&str, &[u8])] = files!("themes": "github-dark", "github-light");
}

/// A highlighter over exactly the grammars and themes in `assets`, none of irosashi's bundle.
fn build_highlighter() -> Option<Highlighter> {
    let highlighter = HighlighterBuilder::without_bundled_assets().build().ok()?;
    for (name, json) in assets::GRAMMARS {
        highlighter.load_language(name, *json).ok()?;
    }
    for (name, json) in assets::THEMES {
        highlighter.load_theme(name, *json).ok()?;
    }
    Some(highlighter)
}

#[cfg(test)]
fn tokenize(highlighter: &Highlighter, code: &str, grammar: &str) -> Option<Vec<Vec<HighlightedToken>>> {
    let themes = BTreeMap::from([
        ("light".to_owned(), "github-light".to_owned()),
        ("dark".to_owned(), "github-dark".to_owned()),
    ]);
    let result = highlighter
        .code_to_tokens_multi(code, &themes, &CodeToTokensOptions::new(grammar, ""))
        .ok()?;
    let slot = |key: &str| result.themes.iter().position(|s| s.key == key).unwrap_or(0);
    let (light, dark) = (slot("light"), slot("dark"));
    let color = |token: &irosashi::ThemedToken, slot: usize| {
        let hex = result
            .style_in(token, slot)
            .color
            .map_or_else(|| result.fg_of(slot), |id| result.color_in(slot, id));
        parse_hex(hex)
    };
    Some(
        result
            .lines
            .iter()
            .map(|line| {
                let text = result.line_text(line);
                line.tokens
                    .iter()
                    .map(|token| HighlightedToken {
                        content: token.text(text).to_owned(),
                        colors: color(token, light)
                            .zip(color(token, dark))
                            .map(|(light, dark)| TokenColors { light, dark }),
                    })
                    .collect()
            })
            .collect(),
    )
}

/// A CSS hex colour (`#rgb`, `#rrggbb`, `#rrggbbaa`).
fn parse_hex(hex: &str) -> Option<Color> {
    let digits = hex.strip_prefix('#')?;
    let digits: String = if digits.len() == 3 {
        digits.chars().flat_map(|c| [c, c]).collect()
    } else {
        digits.to_owned()
    };
    let [r, g, b, a] = match digits.len() {
        6 => u32::from_str_radix(&digits, 16)
            .ok()?
            .checked_shl(8)?
            .checked_add(0xff)?,
        8 => u32::from_str_radix(&digits, 16).ok()?,
        _ => return None,
    }
    .to_be_bytes();
    Some(Color::hex(u32::from_be_bytes([0, r, g, b])).opacity(f32::from(a) / 255.0))
}
