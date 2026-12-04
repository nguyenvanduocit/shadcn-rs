//! What the Research elements share: the agents' props source read at call time, announcer and source tile
//! (re-exported from `agents::parts`), and the word matching a highlight and a search use.

pub(crate) use crate::agents::parts::{Latest, Pic, announcer, initial, letter_tile};

/// The byte ranges of the words of `text` that start with a word of `query`: `line` marks `lines` but not
/// `deadline`. Case-insensitive; ranges are ordered and never overlap.
pub(crate) fn word_hits(text: &str, query: &str) -> Vec<(usize, usize)> {
    let words: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(usize, usize)> = Vec::new();
    let mut prev: Option<char> = None;
    for (at, ch) in text.char_indices() {
        let starts = ch.is_alphanumeric() && !prev.is_some_and(char::is_alphanumeric);
        prev = Some(ch);
        if !starts || hits.last().is_some_and(|&(_, end)| end > at) {
            continue;
        }
        let rest = text.get(at..).unwrap_or_default();
        if words.iter().any(|w| prefix_len(rest, w).is_some()) {
            // The whole word is set heavier: `line` marks all of `lines`.
            let len = rest.find(|c: char| !c.is_alphanumeric()).unwrap_or(rest.len());
            hits.push((at, at.saturating_add(len)));
        }
    }
    hits
}

/// The byte length of `text`'s start that equals `word` ignoring case, when it does.
fn prefix_len(text: &str, word: &str) -> Option<usize> {
    let mut want = word.chars();
    let mut len = 0_usize;
    let mut need = want.next();
    for (at, ch) in text.char_indices() {
        let Some(w) = need else {
            return Some(at);
        };
        if !ch.to_lowercase().eq(std::iter::once(w).flat_map(char::to_lowercase)) {
            return None;
        }
        len = at.saturating_add(ch.len_utf8());
        need = want.next();
    }
    need.is_none().then_some(len)
}

/// The byte range of the first case-insensitive match of `needle` in `hay`, on char boundaries.
pub(crate) fn find_ci(hay: &str, needle: &str) -> Option<(usize, usize)> {
    if needle.trim().is_empty() {
        return None;
    }
    hay.char_indices().find_map(|(at, _)| {
        let rest = hay.get(at..)?;
        prefix_len(rest, needle).map(|len| (at, at.saturating_add(len)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_words_mark_word_starts_only() {
        let t = "Lines and line breaks in a deadline";
        let hits = word_hits(t, "line");
        let marked: Vec<&str> = hits.iter().filter_map(|&(a, b)| t.get(a..b)).collect();
        assert_eq!(marked, ["Lines", "line"], "deadline is not marked");
        assert!(word_hits(t, "  ").is_empty());
    }

    #[test]
    fn a_quote_is_found_ignoring_case() {
        assert_eq!(find_ci("Ticket rate FELL from", "fell from"), Some((12, 21)));
        assert_eq!(find_ci("abc", "abcd"), None);
        assert_eq!(find_ci("Größe", "größe"), Some((0, 7)));
    }
}
