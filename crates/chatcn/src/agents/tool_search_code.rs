//! Code search tool: a grep or a glob as a tool call. The pattern and the match count in the header, the matches
//! grouped by file (the path, its count, then each line's number and text with the match on a fill), the first
//! files with Show all for the rest. A glob's results are paths alone.
//!
//! The part renderer reads match objects, ripgrep's text (`path:line:text`) and plain path lists.

use gui::component::{each, show};
use gui::prelude::*;
use gui::{Computed, Element, Icon, Role, Signal, Span, div, span, text_bound, text_spans};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::Json;
use crate::agents::parts::Latest;
use crate::agents::renderers::{
    ToolKind, ToolRenderers, field, int_field, text_field, tool_builder, tool_setters, well,
};
use crate::agents::tool_call::ToolCallProps;
use crate::contract::ToolDisplayState;
use crate::theme::{ChatcnHandle, ChatcnTokens};

/// The tool names the code search renderer draws.
pub const TOOL_SEARCH_CODE_NAMES: &[&str] = &[
    "search_code",
    "code_search",
    "grep",
    "ripgrep",
    "rg",
    "glob",
    "find_files",
    "file_search",
];

/// One match: a file, and the line and its text for a grep.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CodeMatch {
    /// The file.
    pub path: String,
    /// The line's number.
    pub line: Option<usize>,
    /// The line's text.
    pub text: Option<String>,
}

impl CodeMatch {
    /// A match in `path` at `line`, reading `text`.
    #[must_use]
    pub fn new(path: impl Into<String>, line: Option<usize>, text: Option<String>) -> Self {
        Self {
            path: path.into(),
            line,
            text,
        }
    }

    /// A ripgrep line `path:line:text`, or a path alone.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let l = line.trim_end();
        if l.is_empty() {
            return None;
        }
        let mut it = l.splitn(3, ':');
        let (path, num, text) = (it.next(), it.next(), it.next());
        match (path, num.and_then(|n| n.trim().parse::<usize>().ok()), text) {
            (Some(p), Some(n), Some(t)) => Some(Self::new(p, Some(n), Some(t.to_owned()))),
            (Some(p), Some(n), None) => Some(Self::new(p, Some(n), None)),
            _ => Some(Self::new(l, None, None)),
        }
    }
}

/// What a code search shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToolSearchCodeProps {
    /// The pattern or glob.
    pub query: String,
    /// The pattern is a regular expression.
    pub regex: bool,
    /// The matches; paths alone for a glob.
    pub matches: Vec<CodeMatch>,
    /// Files shown before Show all. Six by default.
    pub initial_files: usize,
    /// The lifecycle it shares with a tool call: state, approval, decision, error, timing, variant, handlers.
    pub call: ToolCallProps,
}

impl Default for ToolSearchCodeProps {
    fn default() -> Self {
        Self {
            query: String::new(),
            regex: false,
            matches: Vec::new(),
            initial_files: 6,
            call: ToolCallProps::new("search_code", ToolDisplayState::OutputAvailable),
        }
    }
}

impl ToolSearchCodeProps {
    setters!(query: String, regex: bool, matches: Vec<CodeMatch>, initial_files: usize);
    tool_setters!();

    /// A search for `query` in `state`.
    #[must_use]
    pub fn new(query: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            query: query.into(),
            call: ToolCallProps::new("search_code", state),
            ..Self::default()
        }
    }

    /// A search from its tool call props: the pattern (`pattern`, `query`, `regex` or `glob`) from the input; the
    /// matches as objects (`{ path, line, text }`), ripgrep lines or paths, in an array, under `matches`, or as text.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let input = call.input_so_far();
        let i = input.as_ref();
        let out = call.output.as_ref();
        let list = match out {
            Some(Json::Array(a)) => Some(a.clone()),
            Some(Json::String(_)) | None => None,
            Some(o) => field(Some(o), &["matches", "results", "files"])
                .and_then(Json::as_array)
                .cloned(),
        };
        let matches = match (list, out) {
            (Some(a), _) => a
                .iter()
                .filter_map(|m| match m {
                    Json::String(s) => CodeMatch::parse(s),
                    o => Some(CodeMatch::new(
                        text_field(Some(o), &["path", "file", "filename"])?,
                        int_field(Some(o), &["line", "line_number", "lineNumber"])
                            .and_then(|n| usize::try_from(n).ok()),
                        text_field(Some(o), &["text", "content", "match", "preview"]),
                    )),
                })
                .collect(),
            (None, Some(Json::String(s))) => s.lines().filter_map(CodeMatch::parse).collect(),
            _ => Vec::new(),
        };
        let regex = field(i, &["is_regex", "use_regex"])
            .and_then(Json::as_bool)
            .unwrap_or(false);
        Self {
            query: text_field(i, &["pattern", "query", "regex", "glob", "q"]).unwrap_or_default(),
            regex,
            matches,
            call: call.clone(),
            ..Self::default()
        }
    }

    /// The matches by file, files in the order they first appear.
    #[must_use]
    pub fn files(&self) -> Vec<(String, Vec<CodeMatch>)> {
        let mut out: Vec<(String, Vec<CodeMatch>)> = Vec::new();
        for m in &self.matches {
            match out.iter_mut().find(|(p, _)| *p == m.path) {
                Some((_, ms)) => ms.push(m.clone()),
                None => out.push((m.path.clone(), vec![m.clone()])),
            }
        }
        out
    }

    /// The header's words: "5 matches in 4 files", or "2 files" for paths alone.
    #[must_use]
    pub fn count_label(&self) -> String {
        if self.matches.is_empty() {
            return String::new();
        }
        let files = self.files().len();
        let files_word = if files == 1 {
            "1 file".to_owned()
        } else {
            format!("{files} files")
        };
        let lines = self
            .matches
            .iter()
            .filter(|m| m.line.is_some() || m.text.is_some())
            .count();
        match lines {
            0 => files_word,
            1 => format!("1 match in {files_word}"),
            n => format!("{n} matches in {files_word}"),
        }
    }
}

/// `text` as spans, each place `query` appears on a fill in full ink.
fn highlighted(t: &ChatcnTokens, text: &str, query: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut rest = text;
    if !query.is_empty() {
        while let Some(at) = rest.find(query) {
            let end = at.saturating_add(query.len());
            out.push(span(rest.get(..at).unwrap_or_default().to_owned()).text_color(t.fg_muted));
            out.push(
                span(rest.get(at..end).unwrap_or_default().to_owned())
                    .text_color(t.fg)
                    .background(t.fill_active)
                    .radius(t.radius.xs),
            );
            rest = rest.get(end..).unwrap_or_default();
        }
    }
    out.push(span(rest.to_owned()).text_color(t.fg_muted));
    out
}

impl ToolKind for ToolSearchCodeProps {
    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = "search_code".to_owned();
        }
        p.title = Some(if p.state.is_running() { "Searching" } else { "Searched" }.to_owned());
        p.detail = Some(self.query.clone());
        p.icon = Some(Icon::Search);
        p
    }

    fn meta(c: ChatcnHandle, data: Computed<Self>) -> Option<Element> {
        Some(
            text_bound(move || data.with(ToolSearchCodeProps::count_label))
                .named("tool-search-code-count")
                .text_color(move || c.get().fg_subtle)
                .into_element(),
        )
    }

    fn view(c: ChatcnHandle, data: Computed<Self>, _latest: Latest<Self>) -> Element {
        let files = Computed::new(move || data.with(ToolSearchCodeProps::files));
        let all = Signal::new(false);
        let shown = move || {
            let n = files.with(Vec::len);
            if all.get() {
                n
            } else {
                n.min(data.with(|p| p.initial_files))
            }
        };
        div()
            .named("tool-search-code")
            .role(Role::List)
            .aria_label("Matches".to_owned())
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .child(each(
                move || (0..shown()).collect::<Vec<usize>>(),
                |i| *i,
                move |row| {
                    let at = row.key();
                    let file = Computed::new(move || files.with(|f| f.get(at).cloned().unwrap_or_default()));
                    file_group(c, data, file)
                },
            ))
            .child(show(
                move || !all.get() && files.with(Vec::len) > data.with(|p| p.initial_files),
                move || {
                    div().child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("tool-search-code-all")
                            .child(text_bound(move || format!("Show all {} files", files.with(Vec::len))))
                            .on_click(move |_| all.set(true)),
                    )
                },
            ))
            .into_element()
    }
}

/// One file: its path and count, then its matching lines.
fn file_group(
    c: ChatcnHandle,
    data: Computed<ToolSearchCodeProps>,
    file: Computed<(String, Vec<CodeMatch>)>,
) -> gui::Div {
    let has_lines = move || file.with(|(_, ms)| ms.iter().any(|m| m.text.is_some()));
    div()
        .named("tool-search-code-file")
        .role(Role::ListItem)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Baseline)
                .gap(8.0)
                .child(
                    text_bound(move || file.with(|(p, _)| p.clone()))
                        .named("tool-search-code-path")
                        .font_family(move || c.mono())
                        .text_size(12.5)
                        .font_weight(500)
                        .text_color(move || c.get().fg),
                )
                .child(show(has_lines, move || {
                    text_bound(move || file.with(|(_, ms)| ms.len().to_string()))
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle)
                })),
        )
        .child(show(has_lines, move || {
            well(c).padding_y(6.0).child(each(
                move || (0..file.with(|(_, ms)| ms.len())).collect::<Vec<usize>>(),
                |i| *i,
                move |row| {
                    let at = row.key();
                    let m = Computed::new(move || file.with(|(_, ms)| ms.get(at).cloned().unwrap_or_default()));
                    div()
                        .named("tool-search-code-line")
                        .display(Display::Flex)
                        .gap(12.0)
                        .child(
                            text_bound(move || m.with(|m| m.line.map(|n| n.to_string()).unwrap_or_default()))
                                .width(28.0)
                                .flex_shrink(0.0)
                                .text_align(TextAlign::Right)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(
                            text_spans(move || {
                                let t = c.get();
                                let q = data.with(|p| p.query.clone());
                                m.with(|m| highlighted(&t, m.text.as_deref().unwrap_or_default().trim_end(), &q))
                            })
                            .nowrap(true)
                            .truncate(true)
                            .min_width(0.0),
                        )
                },
            ))
        }))
}

tool_builder!(
    ToolSearchCode,
    ToolSearchCodeProps,
    tool_search_code,
    tool_search_code_part,
    "code search call"
);

/// The code search renderer under every name in [`TOOL_SEARCH_CODE_NAMES`].
#[must_use]
pub fn tool_search_code_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_SEARCH_CODE_NAMES, |s| tool_search_code_part(move || s.get()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ripgrep_lines_and_paths_read_as_matches() {
        assert_eq!(
            CodeMatch::parse("src/a.ts:12:const x = 1"),
            Some(CodeMatch::new("src/a.ts", Some(12), Some("const x = 1".into())))
        );
        assert_eq!(
            CodeMatch::parse("src/b.tsx"),
            Some(CodeMatch::new("src/b.tsx", None, None))
        );
        let p = ToolSearchCodeProps::new("x", ToolDisplayState::OutputAvailable).matches(vec![
            CodeMatch::new("a", Some(1), Some("x".into())),
            CodeMatch::new("b", Some(2), Some("x".into())),
            CodeMatch::new("a", Some(3), Some("x".into())),
        ]);
        assert_eq!(p.count_label(), "3 matches in 2 files");
        assert_eq!(p.files().first().map(|f| f.1.len()), Some(2));
    }
}
