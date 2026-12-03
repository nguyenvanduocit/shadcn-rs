//! The Markdown reader behind [`markdown`](super::markdown): blocks (headings, paragraphs, lists with tasks and
//! one level of nesting, quotes, fenced code, display math, tables, rules, images) and their inline runs.
//!
//! It reads incrementally: a [`Reader`] keeps the blocks of the text so far, and when the text grows it reads
//! again from the start of its last two blocks only. Earlier blocks are closed (a blank line, a fence or another
//! block ended them), so a long answer costs the same per token as a short one; a rewrite reads from scratch.

/// A block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph(String),
    List {
        start: Option<u64>,
        items: Vec<Item>,
    },
    Quote(String),
    Code {
        lang: String,
        meta: String,
        code: String,
        closed: bool,
    },
    Math {
        tex: String,
        closed: bool,
    },
    Table {
        headers: Vec<String>,
        aligns: Vec<Align>,
        rows: Vec<Vec<String>>,
    },
    Rule,
    Image {
        alt: String,
        src: String,
    },
}

/// A column's alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

/// A list item: its task box, text and nested items.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct Item {
    pub(crate) task: Option<bool>,
    pub(crate) text: String,
    pub(crate) children: Vec<Item>,
}

/// The blocks of a text, each with the byte offset of its first line.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct Reader {
    text: String,
    blocks: Vec<(usize, Block)>,
}

impl Reader {
    /// Read `text`: from the last block's start when it extends what was read, else from scratch.
    pub(crate) fn feed(&mut self, text: &str) {
        if text == self.text {
            return;
        }
        // From the block before the last: a list looks one block ahead (a blank line then `-` may yet become an
        // item that continues it), so the last two blocks may still change; the ones before cannot.
        let from = if text.starts_with(self.text.as_str()) {
            let n = self.blocks.len();
            self.blocks.get(n.saturating_sub(2)).map_or(0, |(at, _)| *at)
        } else {
            0
        };
        self.blocks.retain(|(at, _)| *at < from);
        let rest = text.get(from..).unwrap_or_default();
        self.blocks
            .extend(read(rest).into_iter().map(|(at, b)| (at.saturating_add(from), b)));
        self.text = text.to_owned();
    }

    /// The blocks.
    pub(crate) fn blocks(&self) -> Vec<Block> {
        self.blocks.iter().map(|(_, b)| b.clone()).collect()
    }
}

/// The blocks of `text`, with their offsets.
pub(crate) fn read(text: &str) -> Vec<(usize, Block)> {
    let lines: Vec<(usize, &str)> = {
        let mut at = 0_usize;
        text.split('\n')
            .map(|l| {
                let start = at;
                at = at.saturating_add(l.len()).saturating_add(1);
                (start, l)
            })
            .collect()
    };
    let mut out = Vec::new();
    let mut i = 0_usize;
    let line = |i: usize| lines.get(i).map_or("", |(_, l)| *l);
    while i < lines.len() {
        let l = line(i);
        let t = l.trim();
        let at = lines.get(i).map_or(0, |(a, _)| *a);
        if t.is_empty() {
            i = i.saturating_add(1);
            continue;
        }
        // Fenced code (and mermaid, a code block of that language).
        if let Some((mark, run)) = fence(t) {
            let info = t.trim_start_matches(mark).trim();
            let (lang, meta) = info.split_once(' ').unwrap_or((info, ""));
            let mut code = Vec::new();
            let mut j = i.saturating_add(1);
            let mut closed = false;
            while j < lines.len() {
                // CommonMark: closed by a run of the same mark at least as long, and nothing after it.
                let close = line(j).trim();
                if close.chars().all(|c| c == mark) && close.chars().count() >= run {
                    closed = true;
                    break;
                }
                code.push(line(j));
                j = j.saturating_add(1);
            }
            out.push((
                at,
                Block::Code {
                    lang: lang.to_owned(),
                    meta: meta.trim().to_owned(),
                    code: code.join("\n"),
                    closed,
                },
            ));
            i = j.saturating_add(1);
            continue;
        }
        // Display math: `$$ … $$` or `\[ … \]`.
        if let Some((open, close)) = [("$$", "$$"), ("\\[", "\\]")]
            .into_iter()
            .find(|(o, _)| t.starts_with(o))
        {
            let first = t.get(open.len()..).unwrap_or_default();
            if let Some(end) = first.find(close) {
                out.push((
                    at,
                    Block::Math {
                        tex: first.get(..end).unwrap_or_default().trim().to_owned(),
                        closed: true,
                    },
                ));
                i = i.saturating_add(1);
                continue;
            }
            let mut tex = vec![first];
            let mut j = i.saturating_add(1);
            let mut closed = false;
            while j < lines.len() {
                let lj = line(j);
                if let Some(end) = lj.find(close) {
                    tex.push(lj.get(..end).unwrap_or_default());
                    closed = true;
                    break;
                }
                tex.push(lj);
                j = j.saturating_add(1);
            }
            out.push((
                at,
                Block::Math {
                    tex: tex.join("\n").trim().to_owned(),
                    closed,
                },
            ));
            i = j.saturating_add(1);
            continue;
        }
        if let Some(level) = heading(t) {
            out.push((
                at,
                Block::Heading {
                    level,
                    text: t
                        .get(usize::from(level)..)
                        .unwrap_or_default()
                        .trim()
                        .trim_end_matches('#')
                        .trim()
                        .to_owned(),
                },
            ));
            i = i.saturating_add(1);
            continue;
        }
        if is_rule(t) {
            out.push((at, Block::Rule));
            i = i.saturating_add(1);
            continue;
        }
        if let Some((alt, src)) = image(t) {
            out.push((at, Block::Image { alt, src }));
            i = i.saturating_add(1);
            continue;
        }
        if t.starts_with('>') {
            let mut parts = Vec::new();
            while i < lines.len() && line(i).trim_start().starts_with('>') {
                parts.push(line(i).trim_start().trim_start_matches('>').trim());
                i = i.saturating_add(1);
            }
            out.push((at, Block::Quote(parts.join("\n"))));
            continue;
        }
        if item(l).is_some() {
            let (block, next) = list(&lines, i);
            out.push((at, block));
            i = next;
            continue;
        }
        if t.starts_with('|') && i.saturating_add(1) < lines.len() && is_separator(line(i.saturating_add(1))) {
            let headers = cells(t);
            let aligns = cells(line(i.saturating_add(1)).trim())
                .iter()
                .map(|c| match (c.starts_with(':'), c.ends_with(':')) {
                    (true, true) => Align::Center,
                    (false, true) => Align::Right,
                    _ => Align::Left,
                })
                .collect();
            let mut rows = Vec::new();
            let mut j = i.saturating_add(2);
            while j < lines.len() && line(j).trim().starts_with('|') {
                rows.push(cells(line(j).trim()));
                j = j.saturating_add(1);
            }
            out.push((at, Block::Table { headers, aligns, rows }));
            i = j;
            continue;
        }
        // A paragraph runs to a blank line or the start of another block.
        let mut parts = vec![t];
        let mut j = i.saturating_add(1);
        while j < lines.len() {
            let n = line(j).trim();
            let table_next =
                n.starts_with('|') && j.saturating_add(1) < lines.len() && is_separator(line(j.saturating_add(1)));
            if n.is_empty()
                || fence(n).is_some()
                || n.starts_with("$$")
                || n.starts_with('>')
                || heading(n).is_some()
                || is_rule(n)
                || item(line(j)).is_some()
                || table_next
            {
                break;
            }
            parts.push(n);
            j = j.saturating_add(1);
        }
        out.push((at, Block::Paragraph(parts.join("\n"))));
        i = j;
    }
    out
}

/// A fence's mark and run length: three or more backticks or tildes (a backtick fence's info has no backtick).
fn fence(t: &str) -> Option<(char, usize)> {
    let mark = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let run = t.chars().take_while(|c| *c == mark).count();
    let info = t.get(run..).unwrap_or_default();
    (run >= 3 && !(mark == '`' && info.contains('`'))).then_some((mark, run))
}

fn heading(t: &str) -> Option<u8> {
    let hashes = t.chars().take_while(|c| *c == '#').count();
    let rest = t.get(hashes..).unwrap_or_default();
    ((1..=6).contains(&hashes) && (rest.is_empty() || rest.starts_with(' '))).then(|| u8::try_from(hashes).unwrap_or(6))
}

fn is_rule(t: &str) -> bool {
    let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    compact.len() >= 3
        && ["-", "*", "_"]
            .iter()
            .any(|m| compact.chars().all(|c| c.to_string() == *m))
}

fn image(t: &str) -> Option<(String, String)> {
    let inner = t.strip_prefix("![")?;
    let (alt, rest) = inner.split_once("](")?;
    let src = rest.strip_suffix(')')?;
    Some((
        alt.to_owned(),
        src.split_whitespace().next().unwrap_or_default().to_owned(),
    ))
}

fn is_separator(l: &str) -> bool {
    let t = l.trim();
    t.starts_with('|') && t.contains('-') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

fn cells(row: &str) -> Vec<String> {
    let inner = row.trim().trim_start_matches('|');
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    inner.split('|').map(|c| c.trim().to_owned()).collect()
}

/// An item line: its indent, its number (ordered), and its text.
fn item(l: &str) -> Option<(usize, Option<u64>, &str)> {
    let indent = l.len().saturating_sub(l.trim_start().len());
    let t = l.trim_start();
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = t.strip_prefix(bullet) {
            return Some((indent, None, rest));
        }
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    let rest = t.get(digits..).unwrap_or_default();
    if digits > 0 && digits < 10 && (rest.starts_with(". ") || rest.starts_with(") ")) {
        let n = t.get(..digits).and_then(|d| d.parse().ok());
        return Some((indent, n, rest.get(2..).unwrap_or_default()));
    }
    None
}

fn task(text: &str) -> (Option<bool>, String) {
    for (mark, done) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] {
        if let Some(rest) = text.strip_prefix(mark) {
            return (Some(done), rest.to_owned());
        }
    }
    (None, text.to_owned())
}

/// A list from line `i`: items at its indent, deeper items nested one level, a blank line between items allowed.
fn list(lines: &[(usize, &str)], mut i: usize) -> (Block, usize) {
    let line = |i: usize| lines.get(i).map_or("", |(_, l)| *l);
    let Some((base, start, _)) = item(line(i)) else {
        return (Block::Paragraph(String::new()), i.saturating_add(1));
    };
    let mut items: Vec<Item> = Vec::new();
    while i < lines.len() {
        let l = line(i);
        if l.trim().is_empty() {
            // A blank line continues the list only when another item follows.
            let next = (i.saturating_add(1)..lines.len()).find(|&j| !line(j).trim().is_empty());
            match next.and_then(|j| item(line(j)).map(|it| (j, it))) {
                Some((j, (indent, n, _))) if indent >= base && n.is_some() == start.is_some() => i = j,
                _ => break,
            }
            continue;
        }
        match item(l) {
            Some((indent, _, text)) if indent > base => {
                let (done, text) = task(text);
                if let Some(parent) = items.last_mut() {
                    parent.children.push(Item {
                        task: done,
                        text,
                        children: Vec::new(),
                    });
                }
            }
            Some((_, n, text)) if n.is_some() == start.is_some() => {
                let (done, text) = task(text);
                items.push(Item {
                    task: done,
                    text,
                    children: Vec::new(),
                });
            }
            Some(_) => break,
            None => {
                // A lazy continuation line joins the last item.
                let t = l.trim();
                if heading(t).is_some() || fence(t).is_some() || t.starts_with('>') || is_rule(t) {
                    break;
                }
                if let Some(it) = items.last_mut() {
                    let target = match it.children.last_mut() {
                        Some(child) => &mut child.text,
                        None => &mut it.text,
                    };
                    target.push('\n');
                    target.push_str(t);
                }
            }
        }
        i = i.saturating_add(1);
    }
    (Block::List { start, items }, i)
}

/// An inline run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Inline {
    Text(String),
    Strong(Vec<Inline>),
    Emphasis(Vec<Inline>),
    Strike(Vec<Inline>),
    Code(String),
    Link { label: Vec<Inline>, url: String },
    Math(String),
    Break,
}

/// Inline options.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct InlineOptions {
    /// `$…$` is math, as well as `\(…\)`.
    pub(crate) single_dollar: bool,
    /// The text is still arriving: an unclosed marker styles to the end, a half link shows its label.
    pub(crate) heal: bool,
}

/// The inline runs of `text`.
pub(crate) fn inlines(text: &str, o: InlineOptions) -> Vec<Inline> {
    let chars: Vec<char> = text.chars().collect();
    let (out, _) = run(&chars, 0, None, o, 0);
    out
}

fn push_text(out: &mut Vec<Inline>, s: &str) {
    if let Some(Inline::Text(t)) = out.last_mut() {
        t.push_str(s);
    } else if !s.is_empty() {
        out.push(Inline::Text(s.to_owned()));
    }
}

/// How deep marks and link labels nest before the rest reads as text (CommonMark sets no limit; browsers' parsers
/// cap theirs for the same reason: a stack per level).
const MAX_NEST: usize = 32;

fn append(out: &mut Vec<Inline>, runs: Vec<Inline>) {
    for r in runs {
        match r {
            Inline::Text(t) => push_text(out, &t),
            other => out.push(other),
        }
    }
}

fn find(chars: &[char], from: usize, pat: &[char]) -> Option<usize> {
    let n = pat.len();
    (from..chars.len().saturating_sub(n).saturating_add(1)).find(|&i| chars.get(i..i.saturating_add(n)) == Some(pat))
}

fn collect(chars: &[char], a: usize, b: usize) -> String {
    chars.get(a..b).map(|c| c.iter().collect()).unwrap_or_default()
}

/// Read runs from `i` until `close` (when given); return them and where reading stopped (after `close`).
fn run(chars: &[char], mut i: usize, close: Option<&[char]>, o: InlineOptions, depth: usize) -> (Vec<Inline>, usize) {
    let nest = depth < MAX_NEST;
    let mut out = Vec::new();
    while i < chars.len() {
        if let Some(c) = close
            && chars.get(i..i.saturating_add(c.len())) == Some(c)
        {
            return (out, i.saturating_add(c.len()));
        }
        let ch = chars.get(i).copied().unwrap_or(' ');
        let next = chars.get(i.saturating_add(1)).copied();
        // Escapes.
        if ch == '\\' {
            if next == Some('(')
                && let Some(end) = find(chars, i.saturating_add(2), &['\\', ')'])
            {
                out.push(Inline::Math(collect(chars, i.saturating_add(2), end)));
                i = end.saturating_add(2);
                continue;
            }
            if let Some(n) = next.filter(|n| n.is_ascii_punctuation()) {
                push_text(&mut out, &n.to_string());
                i = i.saturating_add(2);
                continue;
            }
        }
        if ch == '\n' {
            out.push(Inline::Break);
            i = i.saturating_add(1);
            continue;
        }
        if ch == '`' {
            match find(chars, i.saturating_add(1), &['`']) {
                Some(end) => {
                    out.push(Inline::Code(collect(chars, i.saturating_add(1), end)));
                    i = end.saturating_add(1);
                }
                None if o.heal => {
                    out.push(Inline::Code(collect(chars, i.saturating_add(1), chars.len())));
                    i = chars.len();
                }
                None => {
                    push_text(&mut out, "`");
                    i = i.saturating_add(1);
                }
            }
            continue;
        }
        if ch == '$'
            && o.single_dollar
            && next.is_some_and(|n| !n.is_whitespace())
            && let Some(end) = find(chars, i.saturating_add(1), &['$'])
        {
            out.push(Inline::Math(collect(chars, i.saturating_add(1), end)));
            i = end.saturating_add(1);
            continue;
        }
        if ch == '[' {
            if let Some(end) = find(chars, i.saturating_add(1), &[']']) {
                if nest && chars.get(end.saturating_add(1)) == Some(&'(') {
                    let label_chars = chars.get(i.saturating_add(1)..end).unwrap_or_default();
                    let (label, _) = run(label_chars, 0, None, o, depth.saturating_add(1));
                    match find(chars, end.saturating_add(2), &[')']) {
                        Some(close) => {
                            out.push(Inline::Link {
                                label,
                                url: collect(chars, end.saturating_add(2), close).trim().to_owned(),
                            });
                            i = close.saturating_add(1);
                            continue;
                        }
                        None if o.heal => {
                            append(&mut out, label);
                            i = chars.len();
                            continue;
                        }
                        None => {}
                    }
                }
            } else if o.heal {
                // `[label` still arriving: the bracket hides, its label reads on as text.
                i = i.saturating_add(1);
                continue;
            }
        }
        // Autolinks.
        let rest = collect(chars, i, chars.len().min(i.saturating_add(8)));
        if (rest.starts_with("https://") || rest.starts_with("http://"))
            && (i == 0
                || chars
                    .get(i.saturating_sub(1))
                    .is_some_and(|c| c.is_whitespace() || *c == '('))
        {
            let end = (i..chars.len())
                .find(|&j| chars.get(j).is_some_and(|c| c.is_whitespace()))
                .unwrap_or(chars.len());
            let mut url = collect(chars, i, end);
            while url.ends_with(['.', ',', ')', ';', ':', '!', '?']) {
                url.pop();
            }
            let used = url.chars().count();
            out.push(Inline::Link {
                label: vec![Inline::Text(url.clone())],
                url,
            });
            i = i.saturating_add(used);
            continue;
        }
        // Delimiters.
        let marks: [(&[char], u8); 5] = [
            (&['*', '*'], 0),
            (&['_', '_'], 0),
            (&['~', '~'], 2),
            (&['*'], 1),
            (&['_'], 1),
        ];
        let mut matched = false;
        for (m, kind) in marks {
            // Past the nesting limit a mark is text: the reader stays on the heap, not the stack.
            if !nest || chars.get(i..i.saturating_add(m.len())) != Some(m) {
                continue;
            }
            let after = chars.get(i.saturating_add(m.len())).copied();
            // A space or the same mark after it (`**` that did not pair) does not open.
            if after.is_none_or(char::is_whitespace) || after == m.first().copied() {
                continue;
            }
            // `_` inside a word is a letter (snake_case).
            if m.first() == Some(&'_') && i > 0 && chars.get(i.saturating_sub(1)).is_some_and(|c| c.is_alphanumeric()) {
                continue;
            }
            let closes = find(chars, i.saturating_add(m.len()), m).is_some();
            if !closes && !o.heal {
                continue;
            }
            let (inner, next) = run(chars, i.saturating_add(m.len()), Some(m), o, depth.saturating_add(1));
            out.push(match kind {
                0 => Inline::Strong(inner),
                1 => Inline::Emphasis(inner),
                _ => Inline::Strike(inner),
            });
            i = next;
            matched = true;
            break;
        }
        if matched {
            continue;
        }
        push_text(&mut out, &ch.to_string());
        i = i.saturating_add(1);
    }
    (out, i)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Retry plan\n\nWe retry **three** times with `backoff`, see [docs](https://x.dev/a).\nA second line.\n\n- [x] parse\n- [ ] send\n  - nested item\n\n- after blank\n\n1. one\n2. two\n\n> quoted\n> more\n\n```ts title=\"retry.ts\" {2}\nconst a = 1;\nconst b = 2;\n```\n\n$$\n\\frac{a}{b}\n$$\n\n| Name | Size |\n|:-----|-----:|\n| a | 1 |\n| b | 2 |\n\n---\n\n![chart](https://x.dev/c.png)\n\nThe end.";

    #[test]
    fn reading_as_it_grows_equals_reading_at_once() {
        let whole = read(SAMPLE).into_iter().map(|(_, b)| b).collect::<Vec<_>>();
        let mut r = Reader::default();
        let mut cut = 0_usize;
        while cut < SAMPLE.len() {
            cut = cut.saturating_add(1);
            while !SAMPLE.is_char_boundary(cut) {
                cut = cut.saturating_add(1);
            }
            let prefix = SAMPLE.get(..cut).unwrap_or_default();
            r.feed(prefix);
            let fresh = read(prefix).into_iter().map(|(_, b)| b).collect::<Vec<_>>();
            assert_eq!(r.blocks(), fresh, "after {cut} bytes");
        }
        assert_eq!(r.blocks(), whole);
        assert_eq!(whole.len(), 11);
    }

    #[test]
    fn deep_nesting_does_not_overflow_the_stack() {
        let heal = InlineOptions {
            heal: true,
            ..InlineOptions::default()
        };
        for deep in [
            "*a _a ".repeat(10_000),
            "**a ~~a ".repeat(10_000),
            "*a ".repeat(10_000),
            "[".repeat(10_000),
            "**a ".repeat(10_000),
            "~~a ".repeat(10_000),
        ] {
            // Reaching here at all is the test: each used to recurse once per mark.
            assert!(inlines(&deep, heal).len() <= deep.len());
            assert!(!inlines(&deep, InlineOptions::default()).is_empty());
        }
    }

    #[test]
    fn a_fence_closes_only_with_as_long_a_run_of_its_own_mark() {
        let blocks: Vec<Block> = read("````text\n```\ninside\n````\nafter")
            .into_iter()
            .map(|(_, b)| b)
            .collect();
        assert_eq!(
            blocks,
            vec![
                Block::Code {
                    lang: "text".into(),
                    meta: String::new(),
                    code: "```\ninside".into(),
                    closed: true
                },
                Block::Paragraph("after".into())
            ]
        );
        let tilde: Vec<Block> = read("~~~\n```\n~~~~").into_iter().map(|(_, b)| b).collect();
        assert_eq!(tilde.len(), 1, "a backtick run does not close a tilde fence: {tilde:?}");
    }

    #[test]
    fn inline_runs_heal_only_while_streaming() {
        let o = InlineOptions::default();
        assert_eq!(
            inlines("a **b** `c`", o),
            vec![
                Inline::Text("a ".into()),
                Inline::Strong(vec![Inline::Text("b".into())]),
                Inline::Text(" ".into()),
                Inline::Code("c".into())
            ]
        );
        assert_eq!(inlines("a **b", o), vec![Inline::Text("a **b".into())]);
        let heal = InlineOptions { heal: true, ..o };
        assert_eq!(
            inlines("a **b", heal),
            vec![
                Inline::Text("a ".into()),
                Inline::Strong(vec![Inline::Text("b".into())])
            ]
        );
        assert_eq!(
            inlines("see [docs](https://x", heal),
            vec![Inline::Text("see docs".into())]
        );
        assert_eq!(
            inlines("snake_case_name", o),
            vec![Inline::Text("snake_case_name".into())]
        );
    }
}
