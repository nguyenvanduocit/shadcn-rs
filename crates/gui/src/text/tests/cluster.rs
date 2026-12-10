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
/// line of its own), and the bytes it keeps of that line. None when nothing
/// is cut.
struct CutOut {
    units: Vec<(usize, usize)>,
    kept: Vec<(usize, usize)>,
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
    };
    let s = ts.shaped.get(&piece.hash)?;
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
/// with its split (only those no other text draws), and `drawn` the glyphs
/// drawn.
fn judge(out: Option<&CutOut>, edges: &[usize], cluster: &Map<(u32, u32), usize>, drawn: &[(u32, u32)]) -> Vec<String> {
    let mut wrong = Vec::new();
    // Each of the cluster's glyphs drawn as many times over as the others:
    // all of a cluster or none of it (its base with its marks).
    let got = tally(drawn);
    let counts: Vec<(usize, usize)> = cluster
        .iter()
        .map(|(g, &n)| (got.get(g).copied().unwrap_or(0), n))
        .collect();
    let whole = counts.first().is_none_or(|&(h0, n0)| {
        counts
            .iter()
            .all(|&(h, n)| h.checked_rem(n) == Some(0) && h.saturating_mul(n0) == h0.saturating_mul(n))
    });
    if !whole {
        wrong.push(format!(
            "glyphs: drawn, a cluster's (times drawn, per cluster) {counts:?}"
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
                    let other = match rng.index(3) {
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
                        for e in judge(out.as_ref(), &edges, &glyphs, &drawn_now) {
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
        for e in judge(out.as_ref(), &edges, &Map::default(), &[]) {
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
    let mut ts = TextSystem::new();
    let mut failures = Vec::new();
    for width in 20..240 {
        let w = f32::from(u16::try_from(width).unwrap_or(0));
        let out = cut_out(&mut ts, p, &base, w);
        let glyphs = faces(&drawn(&mut ts, p, &base, Some(w)));
        for e in judge(out.as_ref(), &edges, &cluster, &glyphs) {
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
