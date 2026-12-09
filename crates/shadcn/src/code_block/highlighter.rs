//! Syntax highlighting for code blocks (`ui/code-block/highlighter.ts` and
//! `useHighlightedCode.ts`): Shiki's tokens and its `github-light` and
//! `github-dark` colours, from irosashi, a Rust port of Shiki's TextMate
//! engine whose tokens are byte-identical to it (ADR-0002).

#[cfg(test)]
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use gui::Color;
#[cfg(test)]
use irosashi::CodeToTokensOptions;
use irosashi::{Highlighter, HighlighterBuilder, Session, StateStack, Theme, TokenizeOptions};

mod ansi;
#[cfg(test)]
mod tests;

/// One token of a highlighted line: its text and its colour in each theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TokenColors {
    pub light: Color,
    pub dark: Color,
}

/// A run of a code line in one colour; no colour takes the block's text colour.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HighlightedToken {
    pub content: String,
    pub colors: Option<TokenColors>,
}

/// The languages a code block highlights and the names they also go by, as
/// shadcn-vue's `highlighter.ts` lists them, plus Rust, the language every
/// component here is written in (the gallery's docs show it); `ansi` reads
/// terminal colours.
const LANGUAGES: &[&str] = &[
    "bash",
    "css",
    "diff",
    "html",
    "javascript",
    "json",
    "jsx",
    "markdown",
    "python",
    "rust",
    "sql",
    "tsx",
    "typescript",
    "vue",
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

/// The grammar `language` names (Shiki calls `bash` `shellscript`), or `None`
/// for one the code block does not list.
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

/// Share the bundled grammars, themes and compiled patterns across blocks.
/// Irosashi 0.3.1 also retains document-derived patterns in this store
/// for its lifetime (issue 780).
fn highlighting() -> Option<&'static Highlighter> {
    static ASSETS: OnceLock<Option<Highlighter>> = OnceLock::new();
    ASSETS.get_or_init(build_highlighter).as_ref()
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct End {
    grammar: Option<StateStack>,
    sgr: ansi::Sgr,
}

pub(super) struct Tokenizer(Option<Mode>);

enum Mode {
    Grammar(Box<Session>, Arc<Theme>, Arc<Theme>),
    Ansi(Box<(ansi::Palette, ansi::Palette)>),
}

impl Tokenizer {
    pub(super) fn new(language: &str) -> Self {
        Self(grammar(language).and_then(|name| {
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

    pub(super) fn line(&mut self, line: &str, before: &End, first: bool) -> (End, Vec<HighlightedToken>) {
        let mut end = before.clone();
        let tokens = match &mut self.0 {
            Some(Mode::Grammar(session, light, dark)) => {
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
            None => vec![HighlightedToken {
                content: line.to_owned(),
                colors: None,
            }],
        };
        (end, tokens)
    }
}

/// The grammars and themes the code block uses, as irosashi's files (vendored in `assets/irosashi/`, see its
/// PROVENANCE.md). irosashi's own bundle (257 grammars, 65 themes, 8.6 MB) is not taken.
///
/// The rule: the code block colours shadcn-vue's languages plus Rust, and the grammars those embed or take injected
/// (`html` embeds `css` and `javascript`, `vue` its template and directives, `markdown-vue` a Vue fence in Markdown,
/// `es-tag-*` tagged templates), and nothing else. shadcn-vue's own highlighter ships exactly these languages, so
/// `scss` inside Vue or a `c` fence in Markdown is uncoloured there too, and here.
mod assets {
    macro_rules! files {
        ($dir:literal: $($name:literal),+ $(,)?) => {
            &[$(($name, include_bytes!(concat!("../../assets/irosashi/", $dir, "/", $name, ".json")))),+]
        };
    }

    pub(super) const GRAMMARS: &[(&str, &[u8])] = files!("grammars":
        "css", "diff", "es-tag-css", "es-tag-html", "es-tag-sql", "html", "html-derivative", "javascript", "json",
        "jsx", "markdown", "markdown-vue", "python", "rust", "shellscript", "sql", "tsx", "typescript", "vue",
        "vue-directives", "vue-interpolations", "yaml");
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
pub(super) fn parse_hex(hex: &str) -> Option<Color> {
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
