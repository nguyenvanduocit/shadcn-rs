//! A small pattern matcher for the `pattern` of a form field: the subset of regular expressions forms use (literals,
//! escapes `\d \w \s` and escaped punctuation, `.`, classes with ranges and negation, groups with `|`, and the
//! quantifiers `? * + {n} {n,} {n,m}`), matched against the whole value as HTML's `pattern` attribute does.
//!
//! The pattern comes from a model, so it is untrusted: parsing has a depth limit and matching a step budget, and a
//! pattern it cannot read, or one that runs past the budget, is reported as unreadable instead of hanging or
//! panicking.

/// How deep groups may nest.
const MAX_DEPTH: usize = 16;
/// How many matcher steps one check may take.
const MAX_STEPS: u32 = 200_000;
/// The longest pattern read.
const MAX_LEN: usize = 512;

#[derive(Clone, Debug, PartialEq)]
enum Atom {
    Char(char),
    Any,
    Class { negated: bool, items: Vec<(char, char)> },
    Group(Vec<Vec<Piece>>),
}

#[derive(Clone, Debug, PartialEq)]
struct Piece {
    atom: Atom,
    min: u32,
    max: Option<u32>,
}

/// A parsed pattern.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pattern(Vec<Vec<Piece>>);

impl Pattern {
    /// `src` parsed, or `None` when it is not a pattern this reads.
    pub(crate) fn parse(src: &str) -> Option<Self> {
        if src.chars().count() > MAX_LEN {
            return None;
        }
        let chars: Vec<char> = src.chars().collect();
        let mut at = 0_usize;
        let alts = parse_alts(&chars, &mut at, 0)?;
        (at == chars.len()).then_some(Self(alts))
    }

    /// Whether all of `text` matches; `None` when the check ran out of steps.
    pub(crate) fn matches(&self, text: &str) -> Option<bool> {
        let t: Vec<char> = text.chars().collect();
        let mut steps = 0_u32;
        let ends = match_alts(&self.0, &t, 0, &mut steps)?;
        Some(ends.contains(&t.len()))
    }
}

fn parse_alts(c: &[char], at: &mut usize, depth: usize) -> Option<Vec<Vec<Piece>>> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut alts = vec![Vec::new()];
    while let Some(&ch) = c.get(*at) {
        match ch {
            ')' => break,
            '|' => {
                *at = at.saturating_add(1);
                alts.push(Vec::new());
            }
            _ => {
                let atom = parse_atom(c, at, depth)?;
                let (min, max) = parse_quant(c, at)?;
                alts.last_mut()?.push(Piece { atom, min, max });
            }
        }
    }
    Some(alts)
}

fn parse_atom(c: &[char], at: &mut usize, depth: usize) -> Option<Atom> {
    let ch = *c.get(*at)?;
    *at = at.saturating_add(1);
    match ch {
        '.' => Some(Atom::Any),
        '^' | '$' => Some(Atom::Group(vec![Vec::new()])),
        '(' => {
            // A non-capturing group reads the same.
            if c.get(*at) == Some(&'?') && c.get(at.saturating_add(1)) == Some(&':') {
                *at = at.saturating_add(2);
            }
            let alts = parse_alts(c, at, depth.saturating_add(1))?;
            if c.get(*at) != Some(&')') {
                return None;
            }
            *at = at.saturating_add(1);
            Some(Atom::Group(alts))
        }
        '[' => parse_class(c, at),
        '\\' => {
            let e = *c.get(*at)?;
            *at = at.saturating_add(1);
            Some(escape(e))
        }
        '*' | '+' | '?' | '{' | ')' | ']' | '}' => None,
        other => Some(Atom::Char(other)),
    }
}

fn escape(e: char) -> Atom {
    let class = |negated, items: Vec<(char, char)>| Atom::Class { negated, items };
    let word = vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')];
    let space = vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')];
    match e {
        'd' => class(false, vec![('0', '9')]),
        'D' => class(true, vec![('0', '9')]),
        'w' => class(false, word),
        'W' => class(true, word),
        's' => class(false, space),
        'S' => class(true, space),
        other => Atom::Char(other),
    }
}

fn parse_class(c: &[char], at: &mut usize) -> Option<Atom> {
    let negated = c.get(*at) == Some(&'^');
    if negated {
        *at = at.saturating_add(1);
    }
    let mut items = Vec::new();
    let mut first = true;
    loop {
        let ch = *c.get(*at)?;
        *at = at.saturating_add(1);
        if ch == ']' && !first {
            break;
        }
        first = false;
        let lo = if ch == '\\' {
            let e = *c.get(*at)?;
            *at = at.saturating_add(1);
            match escape(e) {
                Atom::Class { items: more, .. } => {
                    items.extend(more);
                    continue;
                }
                Atom::Char(x) => x,
                _ => return None,
            }
        } else {
            ch
        };
        if c.get(*at) == Some(&'-') && c.get(at.saturating_add(1)).is_some_and(|x| *x != ']') {
            let hi = *c.get(at.saturating_add(1))?;
            *at = at.saturating_add(2);
            if hi < lo {
                return None;
            }
            items.push((lo, hi));
        } else {
            items.push((lo, lo));
        }
    }
    Some(Atom::Class { negated, items })
}

fn parse_quant(c: &[char], at: &mut usize) -> Option<(u32, Option<u32>)> {
    let q = match c.get(*at) {
        Some('?') => (0, Some(1)),
        Some('*') => (0, None),
        Some('+') => (1, None),
        Some('{') => {
            let close = c.get(*at..)?.iter().position(|x| *x == '}')?;
            let body: String = c.get(at.saturating_add(1)..at.saturating_add(close))?.iter().collect();
            *at = at.saturating_add(close);
            let num = |s: &str| s.trim().parse::<u32>().ok().filter(|n| *n <= 1000);
            match body.split_once(',') {
                None => {
                    let n = num(&body)?;
                    (n, Some(n))
                }
                Some((a, "")) => (num(a)?, None),
                Some((a, b)) => {
                    let (a, b) = (num(a)?, num(b)?);
                    if b < a {
                        return None;
                    }
                    (a, Some(b))
                }
            }
        }
        _ => return Some((1, Some(1))),
    };
    *at = at.saturating_add(1);
    Some(q)
}

/// Every end position the alternatives can reach from `from`.
fn match_alts(alts: &[Vec<Piece>], t: &[char], from: usize, steps: &mut u32) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for seq in alts {
        for e in match_seq(seq, t, from, steps)? {
            if !out.contains(&e) {
                out.push(e);
            }
        }
    }
    Some(out)
}

fn match_seq(seq: &[Piece], t: &[char], from: usize, steps: &mut u32) -> Option<Vec<usize>> {
    let mut at = vec![from];
    for piece in seq {
        let mut next = Vec::new();
        for &p in &at {
            for e in match_piece(piece, t, p, steps)? {
                if !next.contains(&e) {
                    next.push(e);
                }
            }
        }
        if next.is_empty() {
            return Some(next);
        }
        at = next;
    }
    Some(at)
}

fn match_piece(piece: &Piece, t: &[char], from: usize, steps: &mut u32) -> Option<Vec<usize>> {
    let mut reached = Vec::new();
    let mut frontier = vec![from];
    let mut count = 0_u32;
    if piece.min == 0 {
        reached.push(from);
    }
    loop {
        if piece.max.is_some_and(|m| count >= m) || frontier.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for &p in &frontier {
            *steps = steps.saturating_add(1);
            if *steps > MAX_STEPS {
                return None;
            }
            for e in match_atom(&piece.atom, t, p, steps)? {
                // An empty step adds nothing and would loop.
                if e != p && !next.contains(&e) {
                    next.push(e);
                }
            }
        }
        count = count.saturating_add(1);
        // Judged before this step's ends join `reached`: an unbounded piece stops once a step reaches nothing new.
        let fresh = next.iter().any(|e| !reached.contains(e));
        if count >= piece.min {
            for e in &next {
                if !reached.contains(e) {
                    reached.push(*e);
                }
            }
        }
        if piece.max.is_none() && !fresh && count > piece.min {
            break;
        }
        frontier = next;
        if count > 4096 {
            break;
        }
    }
    // A group that matches empty satisfies any minimum.
    if piece.min > 0 && count < piece.min && matches!(piece.atom, Atom::Group(_)) {
        let empty = match_atom(&piece.atom, t, from, steps)?;
        if empty.contains(&from) && !reached.contains(&from) {
            reached.push(from);
        }
    }
    Some(reached)
}

fn match_atom(atom: &Atom, t: &[char], at: usize, steps: &mut u32) -> Option<Vec<usize>> {
    let next = at.saturating_add(1);
    Some(match atom {
        Atom::Char(c) => {
            if t.get(at) == Some(c) {
                vec![next]
            } else {
                Vec::new()
            }
        }
        Atom::Any => {
            if t.get(at).is_some_and(|c| *c != '\n') {
                vec![next]
            } else {
                Vec::new()
            }
        }
        Atom::Class { negated, items } => match t.get(at) {
            Some(c) if items.iter().any(|(lo, hi)| lo <= c && c <= hi) != *negated => vec![next],
            _ => Vec::new(),
        },
        Atom::Group(alts) => match_alts(alts, t, at, steps)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(p: &str, t: &str) -> bool {
        Pattern::parse(p).and_then(|p| p.matches(t)) == Some(true)
    }

    #[test]
    fn the_forms_subset_matches_whole_values() {
        assert!(ok("[a-z0-9-]{3,40}", "staging-db"));
        assert!(!ok("[a-z0-9-]{3,40}", "ab"));
        assert!(!ok("[a-z0-9-]{3,40}", "Staging"));
        assert!(ok(r"\d{3}-\d{4}", "555-0142"));
        assert!(ok("(cat|dog)s?", "dogs"));
        assert!(!ok("(cat|dog)s?", "cow"));
        assert!(ok("a.c", "abc"));
        assert!(ok("[^@ ]+@[^@ ]+", "ada@example.com"));
        assert!(ok("x*", ""));
    }

    #[test]
    fn untrusted_patterns_are_refused_not_run_forever() {
        assert!(Pattern::parse("(a").is_none());
        assert!(Pattern::parse("a{5,2}").is_none());
        assert!(Pattern::parse(&"(".repeat(40)).is_none(), "deep nesting is refused");
        let evil = Pattern::parse("(a*)*b");
        let long = "a".repeat(60);
        assert_ne!(evil.and_then(|p| p.matches(&long)), Some(true));
    }
}
