//! TEXT-CUT-CLUSTER (D334): a cut never falls inside a grapheme, even where a
//! style run splits it. Parley splits a shaping item at any character whose
//! size, locale, features or spacing differ from the item's
//! (`references/parley/parley/src/shape/mod.rs:139-152`) and forces a cluster
//! boundary there, so a run edge inside a grapheme gives two clusters in two
//! runs. GPUI tests the same: "Styling can split a cluster, but must not create
//! a truncation opportunity"
//! (`references/gpui/crates/gpui/src/text_system/line_wrapper.rs:1121-1122`).
//!
//! The referee takes its grapheme boundaries from ICU's segmenter over the
//! paragraph's source, not from the cut code, and reads what the cut put out:
//! the units of the cut line, the bytes it keeps, and the glyphs drawn.

use super::*;

/// A cluster of several characters, one grapheme each (UAX #29), as GPUI's
/// list (`line_wrapper.rs:1076-1083`). The prepended mark is the Arabic
/// number sign before the number it marks (an Arabic-Indic digit), where
/// GPUI puts `!`: bidi gives `!` after a number another level, so that
/// grapheme is drawn in two places (issue 935, its own repro below).
const CLUSTERS: [(&str, &str); 6] = [
    ("combining mark", "x\u{301}"),
    ("kana voicing mark", "\u{304b}\u{3099}"),
    ("skin-tone modifier", "\u{1f44d}\u{1f3fd}"),
    ("regional-indicator flag", "\u{1f1ef}\u{1f1f5}"),
    ("ZWJ sequence", "\u{1f469}\u{200d}\u{1f4bb}"),
    ("prepended mark", "\u{600}\u{661}"),
];

/// The grapheme boundaries of `text`, by ICU's segmenter.
fn boundaries(text: &str) -> Vec<usize> {
    icu_segmenter::GraphemeClusterSegmenter::new()
        .segment_str(text)
        .collect()
}

/// What the cut of `p` in `t` at `width` puts out, in the paragraph's bytes:
/// every unit of its cut line (or of the prefix a clamp keeps, shaped as a
/// line of its own), the bytes it keeps of that line, and what it claims
/// shows: the lines before it whole, and what it keeps. None when nothing
/// is cut.
struct CutOut {
    units: Vec<(usize, usize)>,
    kept: Vec<(usize, usize)>,
    shown: Vec<(usize, usize)>,
}

/// Where the lines of `p` in `t` at `width` start and end, in the
/// paragraph's bytes.
fn line_edges(ts: &mut TextSystem, p: Paragraph<'_>, t: &ResolvedText, width: f32) -> Vec<usize> {
    let mut laid = Vec::new();
    ts.lay_out_into(p, t, Some(width), &mut laid);
    let mut edges = Vec::new();
    for (piece, _) in &laid {
        if let Some(s) = ts.shaped.get(&piece.hash) {
            let lead = s.key.lead;
            let at = |i: usize| piece.start.saturating_add(i.saturating_sub(lead));
            for l in s.layout.lines() {
                edges.extend([at(l.text_range().start), at(l.text_range().end)]);
            }
        }
    }
    edges
}

fn cut_out(ts: &mut TextSystem, p: Paragraph<'_>, t: &ResolvedText, width: f32) -> Option<CutOut> {
    let mut laid = Vec::new();
    ts.lay_out_into(p, t, Some(width), &mut laid);
    let c = ts.cut(p, &laid, t, Some(width))?;
    let &(piece, _) = laid.get(c.piece)?;
    let in_paragraph = |s: &Shaped, start: usize, (a, b): (usize, usize)| {
        let lead = s.key.lead;
        (
            start.saturating_add(a.saturating_sub(lead)),
            start.saturating_add(b.saturating_sub(lead)),
        )
    };
    let units_of = |s: &Shaped, line: usize, start: usize, out: &mut Vec<(usize, usize)>| {
        if let Some(l) = s.layout.get(line) {
            units(s, &l, |_, _, _, range| out.push(in_paragraph(s, start, range)));
        }
    };
    let mut out = CutOut {
        units: Vec::new(),
        kept: Vec::new(),
        shown: Vec::new(),
    };
    let s = ts.shaped.get(&piece.hash)?;
    let line_start = s.layout.get(c.line)?.text_range().start;
    // The lines before the cut line show whole.
    out.shown
        .push((0, piece.start.saturating_add(line_start.saturating_sub(s.key.lead))));
    units_of(s, c.line, piece.start, &mut out.units);
    match c.keep {
        Keep::Visual { .. } => {
            placed_units(s, c, &ts.trims, |_, _, _, _, range| {
                out.kept.push(in_paragraph(s, piece.start, range));
            });
        }
        Keep::Logical { end } => {
            let from = s.layout.get(c.line)?.text_range().start;
            out.kept.push(in_paragraph(s, piece.start, (from, end)));
            if let Some(k) = c.prefix
                && let Some(ks) = ts.shaped.get(&k.hash)
            {
                units_of(ks, 0, k.start, &mut out.units);
            }
        }
    }
    out.shown.extend(out.kept.iter().copied());
    Some(out)
}

/// The glyphs of `items` as (face, glyph), whatever their size and place.
fn faces(items: &[Item]) -> Vec<(u32, u32)> {
    glyphs_of(items).iter().map(|g| (g.0.font, g.0.glyph)).collect()
}

/// How many of each glyph.
fn tally(glyphs: &[(u32, u32)]) -> Map<(u32, u32), usize> {
    let mut m = Map::default();
    for &g in glyphs {
        let n = m.entry(g).or_insert(0_usize);
        *n = n.saturating_add(1);
    }
    m
}

/// The referee's verdict on one cut: what it saw wrong, the visible first
/// (glyphs, then the bytes kept, then the units). `edges` are the
/// paragraph's grapheme boundaries; `cluster` the glyphs one cluster draws
/// with its split, drawn alone (only those no other text draws); `at` where
/// the cluster occurs; `drawn` the glyphs drawn.
/// What is drawn is judged by the glyphs, not by the cut's own records:
/// each glyph of the cluster drawn exactly as many times as the clusters the
/// cut claims to show (all of a cluster or none of it, and none missing or
/// extra), so a draw that drops or splits a kept grapheme fails.
fn judge(
    out: Option<&CutOut>,
    edges: &[usize],
    cluster: &Map<(u32, u32), usize>,
    at: &[(usize, usize)],
    drawn: &[(u32, u32)],
) -> Vec<String> {
    let mut wrong = Vec::new();
    let shown = at
        .iter()
        .filter(|o| out.is_none_or(|out| out.shown.iter().any(|s| s.0 <= o.0 && o.1 <= s.1)))
        .count();
    let got = tally(drawn);
    let counts: Vec<(usize, usize)> = cluster
        .iter()
        .map(|(g, &n)| (got.get(g).copied().unwrap_or(0), n))
        .collect();
    if counts.iter().any(|&(h, n)| h != n.saturating_mul(shown)) {
        wrong.push(format!(
            "glyphs: drawn (times, per cluster) {counts:?}, the cut shows {shown} clusters"
        ));
    }
    let edge = |at: usize| edges.binary_search(&at).is_ok();
    if let Some(out) = out {
        if let Some(k) = out.kept.iter().find(|k| !edge(k.0) || !edge(k.1)) {
            wrong.push(format!("kept: bytes {k:?}, ending inside a grapheme"));
        }
        if let Some(u) = out.units.iter().find(|u| !edge(u.0) || !edge(u.1)) {
            wrong.push(format!("units: one over bytes {u:?} ends inside a grapheme"));
        }
    }
    wrong
}

/// Where `cluster` occurs in `text`, by bytes.
fn occurrences(text: &str, cluster: &str) -> Vec<(usize, usize)> {
    text.match_indices(cluster)
        .map(|(at, c)| (at, at.saturating_add(c.len())))
        .collect()
}

/// The answers a cut line gives besides its glyphs, judged against
/// grapheme boundaries `edges` (ICU's) and against each other: a hit swept
/// over the line lands on a boundary (or the text's end, past the
/// ellipsis); a caret at a byte inside a grapheme stands where its
/// grapheme's start does; and the selection of `a..end` and `0..a`, for
/// each `a` of `picks`, covers what a screen reader's range of the same
/// bytes does, line by line (by its left and right).
fn agreement(
    ts: &mut TextSystem,
    p: Paragraph<'_>,
    t: &ResolvedText,
    w: f32,
    edges: &[usize],
    picks: &[usize],
) -> Vec<String> {
    let mut wrong = Vec::new();
    let len = p.content.len();
    let edge = |at: usize| edges.binary_search(&at).is_ok();
    let mut laid = Vec::new();
    ts.lay_out_into(p, t, Some(w), &mut laid);
    let Some(c) = ts.cut(p, &laid, t, Some(w)) else {
        return wrong;
    };
    let mut x = -2.0;
    while x < w + 2.0 {
        let at = ts.hit_cut(&laid, c, x, len);
        if at != len && !edge(at) {
            wrong.push(format!("hit: x {x} lands on byte {at}, inside a grapheme"));
            break;
        }
        x += 1.25;
    }
    for (at, _) in p.content.char_indices().filter(|&(at, _)| !edge(at)) {
        let start = edges
            .get(edges.partition_point(|&e| e <= at).saturating_sub(1))
            .copied()
            .unwrap_or(0);
        let (inside, whole) = (ts.caret_cut(&laid, c, at, t), ts.caret_cut(&laid, c, start, t));
        if (inside.x - whole.x).abs() > 0.01 {
            wrong.push(format!(
                "caret: byte {at} at x {}, its grapheme's start {start} at {}",
                inside.x, whole.x
            ));
            break;
        }
    }
    let geometry = ts.range_geometry(Arc::from(p.content), p, t, Some(w), (0.0, 0.0));
    // Left and right by line top, of what each covers.
    let extents = |boxes: &mut dyn Iterator<Item = Bounds>| {
        let mut by: Vec<(i32, f32, f32)> = Vec::new();
        for b in boxes {
            let y = crate::convert::f32_to_i32((b.y * 2.0).round());
            match by.iter_mut().find(|e| e.0 == y) {
                Some(e) => {
                    e.1 = e.1.min(b.x);
                    e.2 = e.2.max(b.x + b.width);
                }
                None => by.push((y, b.x, b.x + b.width)),
            }
        }
        by.sort_by_key(|e| e.0);
        by
    };
    for &a in picks {
        for range in [a..len, 0..a] {
            if range.is_empty() {
                continue;
            }
            let selected = extents(&mut ts.selection(p, t, Some(w), range.start, range.end).into_iter());
            let read = extents(&mut geometry.rects(range.clone()).into_iter().map(|r| r.bounds));
            let agree = selected.len() == read.len()
                && selected
                    .iter()
                    .zip(&read)
                    .all(|(s, r)| s.0 == r.0 && (s.1 - r.1).abs() <= 0.5 && (s.2 - r.2).abs() <= 0.5);
            if !agree {
                wrong.push(format!("selection: {range:?} covers {selected:?}, read as {read:?}"));
            }
        }
    }
    wrong
}

/// One split of a cluster: a run of another style from this character of
/// each occurrence to its end, or on every other character of it.
#[derive(Clone, Copy, Debug)]
enum Split {
    From(usize),
    Alternate,
}

/// The runs that split each occurrence of `cluster` at `at` in `text`.
fn split_runs(text: &str, cluster: &str, split: Split, other: &ResolvedText) -> Vec<Run> {
    let chars: Vec<usize> = cluster.char_indices().map(|c| c.0).collect();
    let mut runs = Vec::new();
    for (at, _) in text.match_indices(cluster) {
        match split {
            Split::From(j) => {
                let from = chars.get(j).copied().unwrap_or(cluster.len());
                runs.push(run(
                    at.saturating_add(from)..at.saturating_add(cluster.len()),
                    other.clone(),
                ));
            }
            Split::Alternate => {
                for (k, &from) in chars.iter().enumerate().skip(1).step_by(2) {
                    let to = chars.get(k.saturating_add(1)).copied().unwrap_or(cluster.len());
                    runs.push(run(at.saturating_add(from)..at.saturating_add(to), other.clone()));
                }
            }
        }
    }
    runs
}

/// How a line is cut short.
#[derive(Clone, Copy, Debug)]
enum Mode {
    /// `text-overflow: ellipsis` on one line.
    Truncate,
    /// A clamp of one unwrapped line (its longest prefix that fits).
    ClampNowrap,
    /// A clamp of two wrapped lines.
    ClampWrap,
}

/// What the generator ran: cases and cuts judged, the ones skipped (no
/// font draws the cluster), and what the referee found wrong.
#[derive(Default)]
struct Report {
    cases: usize,
    cuts: usize,
    skipped: Vec<String>,
    wrong: Vec<String>,
    /// Widths where a wrapped line starts inside a grapheme.
    line_breaks: Vec<String>,
}

/// The seeded generator: each cluster x each split inside it (a run from
/// every character after its first, and on every other character) x
/// truncate and both clamps x LTR and RTL, each with a style that splits
/// shaping (size, letter spacing, a font feature), a number of
/// occurrences, the spaces between them and its widths drawn from `seed`,
/// cut at widths from nothing to past the whole line.
fn generate(seed: u64) -> Report {
    let mut report = Report::default();
    let base = style(16.0, 24.0, 400);
    // A fresh single-style shape supplies the expected advance. Comparing
    // two mixed-style shapes could let both pick the same stale family.
    let mut rng = crate::random::Rng::new(seed);
    let probe = "iiiW".repeat(rng.index(6).saturating_add(1));
    let mono = base.clone().family(FontFamily::GEIST_MONO);
    let mut reused = TextSystem::new();
    for (paragraph, span) in [(&base, &mono), (&mono, &base)] {
        let expected = TextSystem::new().measure(probe.as_str(), span, None).0;
        assert_ne!(TextSystem::new().measure(probe.as_str(), paragraph, None).0, expected);
        let runs = [run(0..probe.len(), span.clone())];
        assert_eq!(
            reused.measure(Paragraph::new(&probe, &runs), paragraph, None).0,
            expected,
            "seed {seed}: run family"
        );
    }
    for (ci, &(name, cluster)) in CLUSTERS.iter().enumerate() {
        let chars = cluster.chars().count();
        let mut splits: Vec<Split> = (1..chars).map(Split::From).collect();
        if chars > 2 {
            splits.push(Split::Alternate);
        }
        for (si, &split) in splits.iter().enumerate() {
            for (mi, mode) in [Mode::Truncate, Mode::ClampNowrap, Mode::ClampWrap]
                .into_iter()
                .enumerate()
            {
                for direction in [Direction::Ltr, Direction::Rtl] {
                    // Each case its own stream: its indices packed.
                    let case = [ci, si, mi, usize::from(direction == Direction::Rtl)]
                        .iter()
                        .fold(0_u64, |h, &i| {
                            h.wrapping_mul(16).wrapping_add(u64::try_from(i).unwrap_or(0))
                        });
                    let mut rng = crate::random::Rng::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ case);
                    let t = ResolvedText {
                        direction,
                        truncate: matches!(mode, Mode::Truncate),
                        nowrap: matches!(mode, Mode::ClampNowrap),
                        line_clamp: match mode {
                            Mode::Truncate => None,
                            Mode::ClampNowrap => Some(1),
                            Mode::ClampWrap => Some(2),
                        },
                        ..base.clone()
                    };
                    let mut other = match rng.index(3) {
                        0 => ResolvedText {
                            size: 20.0,
                            ..t.clone()
                        },
                        1 => ResolvedText {
                            tracking: 0.2,
                            ..t.clone()
                        },
                        _ => ResolvedText {
                            tabular_nums: true,
                            ..t.clone()
                        },
                    };
                    // Alternate the run's fallback stack length across cases.
                    // The base and run share the shaper's family scratch.
                    if direction == Direction::Rtl {
                        other.family = FontFamily::GEIST_MONO.names(&["Unlisted test face", crate::text::MONO]);
                    }
                    let (head, tail) = if direction == Direction::Rtl {
                        ("\u{5d0}\u{5d1} ", " \u{5d2}\u{5d3}")
                    } else {
                        ("ab ", " cd")
                    };
                    let reps = rng.index(6).saturating_add(3);
                    let mut text = String::from(head);
                    for _ in 0..reps {
                        text.push_str(cluster);
                        if rng.chance(0.5) {
                            text.push(' ');
                        }
                    }
                    text.push_str(tail);
                    let what = format!(
                        "{name} {split:?} {mode:?} {direction:?} {other:?}",
                        other = other_of(&t, &other)
                    );
                    let runs = split_runs(&text, cluster, split, &other);
                    let p = Paragraph::new(&text, &runs);
                    // The glyphs one cluster draws with its split, less
                    // those the rest of the text or the ellipsis draws.
                    let free = ResolvedText {
                        truncate: false,
                        nowrap: true,
                        line_clamp: None,
                        ..t.clone()
                    };
                    // In the system that cuts it: faces are numbered per
                    // system. A .notdef a font draws is output too.
                    let mut ts = TextSystem::new();
                    let one = split_runs(cluster, cluster, split, &other);
                    let mut glyphs = tally(&faces(&drawn(&mut ts, Paragraph::new(cluster, &one), &free, None)));
                    let rest = format!("{head}{tail} {ELLIPSIS}");
                    for g in faces(&drawn(&mut ts, Paragraph::from(rest.as_str()), &free, None)) {
                        glyphs.remove(&g);
                    }
                    if glyphs.is_empty() {
                        report.skipped.push(format!("{what}: draws no glyph of its own"));
                        continue;
                    }
                    // Drawn whole, each glyph of the cluster as many times
                    // as it occurs: the referee's model of what one draws.
                    let whole = tally(&faces(&drawn(&mut ts, p, &free, None)));
                    if let Some((g, n)) = glyphs
                        .iter()
                        .find(|&(g, &n)| whole.get(g) != Some(&n.saturating_mul(reps)))
                    {
                        report.wrong.push(format!(
                            "{what}: drawn whole, {g:?} {} times, not {n} x {reps}",
                            whole.get(g).copied().unwrap_or(0)
                        ));
                        continue;
                    }
                    let full = ts.measure(&text, &free, None).0;
                    let edges = boundaries(&text);
                    let at = occurrences(&text, cluster);
                    // The bytes a selection may start or end at: every
                    // character's, inside a grapheme too.
                    let bytes: Vec<usize> = text.char_indices().map(|c| c.0).collect();
                    report.cases = report.cases.saturating_add(1);
                    let mut w = 1.0 + rng.unit();
                    while w < full + 8.0 {
                        // A line broken inside a grapheme (an emergency
                        // break where Parley forced a cluster boundary at
                        // the style run) is the wrap's fault, not the
                        // cut's, which keeps or drops whole lines' units:
                        // told apart (issue filed by TEXT-CUT-CLUSTER).
                        let breaks = line_edges(&mut ts, p, &t, w)
                            .into_iter()
                            .filter(|b| edges.binary_search(b).is_err())
                            .collect::<Vec<_>>();
                        if !breaks.is_empty() {
                            report
                                .line_breaks
                                .push(format!("{what} at {w}: lines break at {breaks:?}"));
                            w += 1.0 + 2.0 * rng.unit();
                            continue;
                        }
                        let out = cut_out(&mut ts, p, &t, w);
                        let drawn_now = faces(&drawn(&mut ts, p, &t, Some(w)));
                        report.cuts = report.cuts.saturating_add(usize::from(out.is_some()));
                        for e in judge(out.as_ref(), &edges, &glyphs, &at, &drawn_now) {
                            report.wrong.push(format!("{what} at {w}: {e}"));
                        }
                        let picks: Vec<usize> = (0..3)
                            .filter_map(|_| bytes.get(rng.index(bytes.len())).copied())
                            .collect();
                        for e in agreement(&mut ts, p, &t, w, &edges, &picks) {
                            report.wrong.push(format!("{what} at {w}: {e}"));
                        }
                        w += 1.0 + 2.0 * rng.unit();
                    }
                }
            }
        }
    }
    report
}

/// The style a run splits a cluster with, named.
fn other_of(t: &ResolvedText, other: &ResolvedText) -> &'static str {
    if other.size != t.size {
        "size"
    } else if other.tracking != t.tracking {
        "letter spacing"
    } else {
        "tabular-nums"
    }
}

/// The seeds the generator runs.
const SEEDS: [u64; 3] = [1, 0x5eed, 0xc1_u64 << 32];

#[test]
fn a_cut_never_falls_inside_a_grapheme_a_style_run_splits() {
    // TEXT-CUT-CLUSTER: every cluster of GPUI's list, split by a run that
    // changes shaping at each character inside it, truncated and clamped,
    // LTR and RTL, at widths from nothing past the whole line: no unit and
    // no kept byte range ends inside a grapheme, and every cluster is drawn
    // whole or not at all.
    for seed in SEEDS {
        let r = generate(seed);
        for s in &r.skipped {
            eprintln!("seed {seed:#x}: skipped {s}");
        }
        eprintln!(
            "seed {seed:#x}: {} cases, {} cuts, {} widths whose lines break inside a grapheme: {:#?}",
            r.cases,
            r.cuts,
            r.line_breaks.len(),
            r.line_breaks.iter().take(6).collect::<Vec<_>>()
        );
        assert!(
            r.wrong.is_empty(),
            "seed {seed:#x}: {} wrong of {} cuts: {:#?}",
            r.wrong.len(),
            r.cuts,
            r.wrong.iter().take(20).collect::<Vec<_>>()
        );
        // 8 splits (the ZWJ sequence's three) x 3 cuts x 2 directions.
        assert!(
            r.cases >= 48 && r.cuts > 2000,
            "seed {seed:#x}: {} cases, {} cuts",
            r.cases,
            r.cuts
        );
    }
}

#[test]
fn the_cluster_referee_catches_a_cut_that_joins_only_ligatures() {
    // The broken variant: units joined across ligatures only (the rule
    // before TEXT-CUT-CLUSTER). The referee finds cuts inside graphemes,
    // visible ones among them, for clusters of several kinds.
    UNGLUED.with(|u| u.set(true));
    let r = generate(SEEDS[0]);
    UNGLUED.with(|u| u.set(false));
    let visible = r.wrong.iter().filter(|w| w.contains("glyphs:")).count();
    let kinds = CLUSTERS
        .iter()
        .filter(|(name, _)| r.wrong.iter().any(|w| w.starts_with(name)))
        .count();
    eprintln!(
        "broken variant: {} wrong ({visible} visible) of {} cuts, {kinds} cluster kinds",
        r.wrong.len(),
        r.cuts
    );
    assert!(
        visible > 0 && kinds >= 4,
        "{} wrong, {visible} visible, {kinds} kinds",
        r.wrong.len()
    );
}

#[test]
fn the_cluster_referee_catches_a_hit_caret_or_selection_inside_a_kept_grapheme() {
    // The broken variant of D1: hit, caret and selection on a cut line take
    // a byte inside a grapheme as it comes. The agreement sweep finds it.
    UNSNAPPED.with(|u| u.set(true));
    let r = generate(SEEDS[0]);
    UNSNAPPED.with(|u| u.set(false));
    let found = |what: &str| r.wrong.iter().filter(|w| w.contains(what)).count();
    let (hits, carets, selections) = (found("hit:"), found("caret:"), found("selection:"));
    eprintln!("unsnapped: {hits} hits, {carets} carets, {selections} selections inside a grapheme");
    assert!(
        hits > 0 && carets > 0 && selections > 0,
        "{:#?}",
        r.wrong.iter().take(10).collect::<Vec<_>>()
    );
}

/// Codex's case (TEXT-CUT-CLUSTER r1): 👍🏽 with its skin tone larger, then
/// letters, truncated at 75px: the hand and its tone kept, as one unit.
fn kept_split_emoji() -> (&'static str, [Run; 1], ResolvedText) {
    (
        "\u{1f44d}\u{1f3fd}abcdefghij",
        [run(4..8, style(20.0, 24.0, 400))],
        ResolvedText {
            truncate: true,
            ..style(16.0, 24.0, 400)
        },
    )
}

#[test]
fn a_hit_on_a_cut_line_lands_inside_no_kept_grapheme() {
    // r1 finding 1 (classes 32, 26): a hit over the hand gave byte 4,
    // between it and its tone, where the caret stands past both.
    let (text, runs, t) = kept_split_emoji();
    let p = Paragraph::new(text, &runs);
    let edges = boundaries(text);
    let mut ts = TextSystem::new();
    let mut laid = Vec::new();
    ts.lay_out_into(p, &t, Some(75.0), &mut laid);
    let c = ts.cut(p, &laid, &t, Some(75.0)).expect("cut short at 75px");
    let inside: Vec<(u16, usize)> = (0..75_u16)
        .map(|x| (x, ts.hit_cut(&laid, c, f32::from(x), text.len())))
        .filter(|&(_, at)| at != text.len() && edges.binary_search(&at).is_err())
        .collect();
    assert!(inside.is_empty(), "hits inside a grapheme (x, byte): {inside:?}");
    let caret = |at| ts.caret_cut(&laid, c, at, &t).x;
    assert!(
        (caret(4) - caret(0)).abs() <= 0.01,
        "a caret at byte 4 stands at {}, its grapheme's start at {}",
        caret(4),
        caret(0)
    );
}

#[test]
fn a_selection_inside_a_kept_grapheme_covers_what_a_screen_reader_reads() {
    // r1 finding 2 (classes 26, 32): the selection of 4..end started at the
    // tone (x 16); a screen reader's range of the same bytes, snapped to
    // the grapheme, starts at the hand (x 0).
    let (text, runs, t) = kept_split_emoji();
    let p = Paragraph::new(text, &runs);
    let edges = boundaries(text);
    let mut ts = TextSystem::new();
    let wrong = agreement(&mut ts, p, &t, 75.0, &edges, &[4]);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_cluster_referee_catches_a_draw_that_drops_a_kept_grapheme() {
    // r1 finding 3 (class 11): x́ kept, its glyphs taken out of what is
    // drawn. The judge reads the draw against what the cut keeps, and finds
    // it short; the draw as it is passes.
    let base = ResolvedText {
        truncate: true,
        ..style(16.0, 24.0, 400)
    };
    let bigger = ResolvedText {
        size: 20.0,
        ..base.clone()
    };
    let text = "x\u{301}abcdefghijk";
    let runs = [run(1..3, bigger.clone())];
    let p = Paragraph::new(text, &runs);
    let edges = boundaries(text);
    let mut ts = TextSystem::new();
    let one = [run(1..3, bigger)];
    let mut cluster = tally(&faces(&drawn(&mut ts, Paragraph::new("x\u{301}", &one), &base, None)));
    for g in faces(&drawn(&mut ts, Paragraph::from("abcdefghijk\u{2026}"), &base, None)) {
        cluster.remove(&g);
    }
    assert_eq!(cluster.len(), 2, "a base and a mark of their own: {cluster:?}");
    let out = cut_out(&mut ts, p, &base, 60.0).expect("cut short at 60px");
    assert!(out.kept.contains(&(0, 3)), "x́ kept: {:?}", out.kept);
    let painted = faces(&drawn(&mut ts, p, &base, Some(60.0)));
    let at = occurrences(text, "x\u{301}");
    let ok = judge(Some(&out), &edges, &cluster, &at, &painted);
    assert!(ok.is_empty(), "the draw as it is: {ok:?}");
    let short: Vec<(u32, u32)> = painted.iter().copied().filter(|g| !cluster.contains_key(g)).collect();
    let wrong = judge(Some(&out), &edges, &cluster, &at, &short);
    assert!(
        wrong.iter().any(|w| w.starts_with("glyphs:")),
        "a kept x́ not drawn: {wrong:?}"
    );
}

#[test]
#[ignore = "issue 933: an emergency break falls where Parley forced a cluster boundary at a style run"]
fn an_emergency_break_falls_inside_no_grapheme_a_style_run_splits() {
    // 👍🏽 with tabular-nums on its modifier, two lines at 29.7px: the
    // second line ends between 👍 and 🏽 (an emergency break), so the
    // clamp shows the hand without its skin tone.
    let t = ResolvedText {
        line_clamp: Some(2),
        ..style(16.0, 24.0, 400)
    };
    let other = ResolvedText {
        tabular_nums: true,
        ..t.clone()
    };
    let cluster = "\u{1f44d}\u{1f3fd}";
    let text = format!("ab {cluster}{cluster} {cluster} cd");
    let runs = split_runs(&text, cluster, Split::From(1), &other);
    let p = Paragraph::new(&text, &runs);
    let edges = boundaries(&text);
    let mut ts = TextSystem::new();
    let inside: Vec<usize> = line_edges(&mut ts, p, &t, 29.7)
        .into_iter()
        .filter(|b| edges.binary_search(b).is_err())
        .collect();
    assert!(inside.is_empty(), "lines break inside a grapheme at {inside:?}");
}

#[test]
#[ignore = "issue 935: a grapheme bidi draws in two places is not kept or dropped whole"]
fn a_grapheme_bidi_splits_is_kept_or_dropped_whole() {
    // U+0600 (an Arabic number, level 2) and the `!` after it (level 0,
    // between that number and Latin) are one grapheme, drawn at the two
    // ends of the reversed number run: no style run, and still no unit
    // holds it whole.
    let t = ResolvedText {
        truncate: true,
        ..style(16.0, 24.0, 400)
    };
    let text = format!("ab {} cd", "\u{600}!".repeat(4));
    let p = Paragraph::from(text.as_str());
    let edges = boundaries(&text);
    let mut ts = TextSystem::new();
    let mut wrong = Vec::new();
    for width in 2..120 {
        let w = f32::from(u16::try_from(width).unwrap_or(0));
        let out = cut_out(&mut ts, p, &t, w);
        for e in judge(out.as_ref(), &edges, &Map::default(), &[], &[]) {
            wrong.push(format!("at {width}: {e}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_style_run_inside_a_grapheme_makes_no_cut_inside_it() {
    // x + U+0301, the accent letter-spaced apart from its x: Parley shapes
    // them as two items, two clusters. Truncated at every width, the cut
    // keeps or drops the pair whole, and every x drawn has its accent.
    let base = ResolvedText {
        truncate: true,
        ..style(16.0, 24.0, 400)
    };
    let spaced = ResolvedText {
        tracking: 0.25,
        ..base.clone()
    };
    let text = format!("ab {} cd", "x\u{301}".repeat(10));
    let runs = split_runs(&text, "x\u{301}", Split::From(1), &spaced);
    let p = Paragraph::new(&text, &runs);
    let edges = boundaries(&text);
    let one = [run(1..3, spaced)];
    let cluster = tally(&faces(&drawn(
        &mut TextSystem::new(),
        Paragraph::new("x\u{301}", &one),
        &base,
        None,
    )));
    assert_eq!(cluster.len(), 2, "a base and a mark: {cluster:?}");
    let at = occurrences(&text, "x\u{301}");
    let mut ts = TextSystem::new();
    let mut failures = Vec::new();
    for width in 20..240 {
        let w = f32::from(u16::try_from(width).unwrap_or(0));
        let out = cut_out(&mut ts, p, &base, w);
        let glyphs = faces(&drawn(&mut ts, p, &base, Some(w)));
        for e in judge(out.as_ref(), &edges, &cluster, &at, &glyphs) {
            failures.push(format!("at {width}: {e}"));
        }
    }
    let visible: Vec<&String> = failures.iter().filter(|f| !f.contains("units:")).collect();
    assert!(
        failures.is_empty(),
        "{} wrong ({} visible): {visible:#?}",
        failures.len(),
        visible.len()
    );
}
