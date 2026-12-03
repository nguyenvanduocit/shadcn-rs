//! Mermaid: a diagram from its source. The source is parsed into a typed [`MermaidDiagram`] (flowcharts and
//! sequence diagrams), laid out in layers and drawn with boxes and vector edges, so a diagram costs no browser.
//! Other diagram kinds, subgraphs and styling directives are read past and named in the error or ignored; the
//! full Mermaid layout (dagre, ELK) is a gap this crate records, not fills.
//!
//! While the message streams, the source shows: a half-written diagram is not drawn. A syntax error says where
//! and shows the source. The diagram zooms (buttons, `+`, `-`, `0`) over 200 ms, pans with the arrows when
//! zoomed, opens full screen, and switches between the drawing and its source.

use std::collections::BTreeMap;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Dash, Div, Element, Figure, Icon, NamedKey, Path, Role, Signal, div, figures, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::code_block::copy_button;
use crate::content::glyphs;
use crate::hooks::copy::use_copy;
use crate::motion;
use crate::primitives::dialog::{DialogSize, dialog};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// A node's outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeShape {
    /// `[text]`.
    Rect,
    /// `(text)`.
    Round,
    /// `([text])`.
    Stadium,
    /// `((text))`.
    Circle,
    /// `{text}`.
    Diamond,
}

/// How an edge is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeLine {
    /// `-->` or `---`.
    Solid,
    /// `-.->`.
    Dotted,
    /// `==>`.
    Thick,
}

/// A flowchart node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowNode {
    /// Its id.
    pub id: String,
    /// Its label (the id when none is given).
    pub label: String,
    /// Its outline.
    pub shape: NodeShape,
}

/// A flowchart edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowEdge {
    /// The source node's id.
    pub from: String,
    /// The target node's id.
    pub to: String,
    /// Its label.
    pub label: Option<String>,
    /// Its line.
    pub line: EdgeLine,
    /// It ends in an arrow.
    pub arrow: bool,
}

/// A sequence message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The sender's id.
    pub from: String,
    /// The receiver's id.
    pub to: String,
    /// Its text.
    pub text: String,
    /// A reply (`-->>`): dashed.
    pub dashed: bool,
}

/// A parsed diagram.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MermaidDiagram {
    /// `flowchart` or `graph`.
    Flowchart {
        /// Left to right rather than top down.
        horizontal: bool,
        /// Its nodes in order of first mention.
        nodes: Vec<FlowNode>,
        /// Its edges.
        edges: Vec<FlowEdge>,
    },
    /// `sequenceDiagram`.
    Sequence {
        /// Participants: id and label, in order.
        participants: Vec<(String, String)>,
        /// Messages in order.
        messages: Vec<Message>,
    },
}

/// Why a source did not parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MermaidError {
    /// The 1-based line.
    pub line: usize,
    /// What is wrong.
    pub message: String,
}

impl std::fmt::Display for MermaidError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Line {}: {}", self.line, self.message)
    }
}

fn err(line: usize, message: impl Into<String>) -> MermaidError {
    MermaidError {
        line,
        message: message.into(),
    }
}

/// Parse a Mermaid source.
///
/// # Errors
/// An unsupported diagram kind or a statement it cannot read, with its line.
pub fn parse_mermaid(source: &str) -> Result<MermaidDiagram, MermaidError> {
    let mut lines = source
        .lines()
        .enumerate()
        .map(|(i, l)| (i.saturating_add(1), l.trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with("%%"));
    let Some((first_line, first)) = lines.next() else {
        return Err(err(1, "The diagram is empty."));
    };
    let mut head = first.split_whitespace();
    match head.next() {
        Some("flowchart" | "graph") => {
            let horizontal = matches!(head.next(), Some("LR" | "RL"));
            let mut flow = Flow::default();
            for (n, line) in lines {
                for stmt in line.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                    flow.statement(n, stmt)?;
                }
            }
            Ok(MermaidDiagram::Flowchart {
                horizontal,
                nodes: flow.nodes,
                edges: flow.edges,
            })
        }
        Some("sequenceDiagram") => sequence(lines),
        other => Err(err(
            first_line,
            format!(
                "“{}” diagrams are not drawn here; flowchart and sequenceDiagram are.",
                other.unwrap_or_default()
            ),
        )),
    }
}

#[derive(Default)]
struct Flow {
    nodes: Vec<FlowNode>,
    edges: Vec<FlowEdge>,
}

const SKIPPED: &[&str] = &[
    "classDef",
    "class",
    "style",
    "linkStyle",
    "click",
    "subgraph",
    "end",
    "direction",
];

impl Flow {
    fn statement(&mut self, n: usize, stmt: &str) -> Result<(), MermaidError> {
        if stmt.split_whitespace().next().is_some_and(|w| SKIPPED.contains(&w)) {
            return Ok(());
        }
        let mut rest = stmt;
        let mut prev = Some(self.node(n, &mut rest)?);
        loop {
            rest = rest.trim_start();
            if rest.is_empty() {
                return Ok(());
            }
            let (line, arrow, label) = edge(n, &mut rest)?;
            rest = rest.trim_start();
            let to = self.node(n, &mut rest)?;
            if let Some(from) = prev.take() {
                self.edges.push(FlowEdge {
                    from,
                    to: to.clone(),
                    label,
                    line,
                    arrow,
                });
            }
            prev = Some(to);
        }
    }

    /// Read `id` and an optional shape, record it, return its id.
    fn node(&mut self, n: usize, rest: &mut &str) -> Result<String, MermaidError> {
        let s = rest.trim_start();
        let end = s.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(s.len());
        let id = s.get(..end).unwrap_or_default();
        if id.is_empty() {
            return Err(err(
                n,
                format!("Expected a node at “{}”.", s.chars().take(16).collect::<String>()),
            ));
        }
        let mut after = s.get(id.len()..).unwrap_or_default();
        let shapes: [(&str, &str, NodeShape); 7] = [
            ("((", "))", NodeShape::Circle),
            ("([", "])", NodeShape::Stadium),
            ("[(", ")]", NodeShape::Rect),
            ("[", "]", NodeShape::Rect),
            ("(", ")", NodeShape::Round),
            ("{", "}", NodeShape::Diamond),
            (">", "]", NodeShape::Rect),
        ];
        let mut found = None;
        for (open, close, shape) in shapes {
            if let Some(inner) = after.strip_prefix(open) {
                let Some(at) = inner.find(close) else {
                    return Err(err(n, format!("“{open}” is not closed with “{close}”.")));
                };
                let label = inner.get(..at).unwrap_or_default().trim().trim_matches('"').to_owned();
                after = inner.get(at.saturating_add(close.len())..).unwrap_or_default();
                found = Some((label, shape));
                break;
            }
        }
        *rest = after;
        let id = id.to_owned();
        match self.nodes.iter_mut().find(|node| node.id == id) {
            Some(node) => {
                if let Some((label, shape)) = found {
                    node.label = label;
                    node.shape = shape;
                }
            }
            None => {
                let (label, shape) = found.unwrap_or_else(|| (id.clone(), NodeShape::Rect));
                self.nodes.push(FlowNode {
                    id: id.clone(),
                    label,
                    shape,
                });
            }
        }
        Ok(id)
    }
}

/// Read an edge operator and its label.
fn edge(n: usize, rest: &mut &str) -> Result<(EdgeLine, bool, Option<String>), MermaidError> {
    let ops: [(&str, EdgeLine, bool); 8] = [
        ("-.->", EdgeLine::Dotted, true),
        ("-.-", EdgeLine::Dotted, false),
        ("==>", EdgeLine::Thick, true),
        ("===", EdgeLine::Thick, false),
        ("-->", EdgeLine::Solid, true),
        ("---", EdgeLine::Solid, false),
        ("--x", EdgeLine::Solid, false),
        ("--o", EdgeLine::Solid, false),
    ];
    let s = *rest;
    // `A -- text --> B`
    if let Some(inner) = s.strip_prefix("-- ")
        && let Some(at) = inner.find("-->")
    {
        let label = inner.get(..at).unwrap_or_default().trim().to_owned();
        *rest = inner.get(at.saturating_add(3)..).unwrap_or_default();
        return Ok((EdgeLine::Solid, true, Some(label)));
    }
    for (op, line, arrow) in ops {
        if let Some(after) = s.strip_prefix(op) {
            let after = after.trim_start_matches(['-', '>', '.', '=']);
            let mut label = None;
            let mut tail = after;
            if let Some(inner) = after.strip_prefix('|') {
                let Some(at) = inner.find('|') else {
                    return Err(err(n, "An edge label opened with “|” is not closed."));
                };
                label = Some(inner.get(..at).unwrap_or_default().trim().to_owned());
                tail = inner.get(at.saturating_add(1)..).unwrap_or_default();
            }
            *rest = tail;
            return Ok((line, arrow, label));
        }
    }
    Err(err(
        n,
        format!(
            "Expected an edge such as “-->” at “{}”.",
            s.chars().take(16).collect::<String>()
        ),
    ))
}

fn sequence<'a>(lines: impl Iterator<Item = (usize, &'a str)>) -> Result<MermaidDiagram, MermaidError> {
    let mut participants: Vec<(String, String)> = Vec::new();
    let mut messages = Vec::new();
    let meet =
        |id: &str, label: Option<&str>, all: &mut Vec<(String, String)>| match all.iter_mut().find(|(i, _)| i == id) {
            Some(p) => {
                if let Some(l) = label {
                    p.1 = l.to_owned();
                }
            }
            None => all.push((id.to_owned(), label.unwrap_or(id).to_owned())),
        };
    for (n, line) in lines {
        let word = line.split_whitespace().next().unwrap_or_default();
        if matches!(word, "participant" | "actor") {
            let rest = line.get(word.len()..).unwrap_or_default().trim();
            let (id, label) = match rest.split_once(" as ") {
                Some((id, label)) => (id.trim(), Some(label.trim())),
                None => (rest, None),
            };
            meet(id, label, &mut participants);
            continue;
        }
        if matches!(
            word,
            "autonumber"
                | "activate"
                | "deactivate"
                | "loop"
                | "alt"
                | "else"
                | "opt"
                | "par"
                | "and"
                | "end"
                | "Note"
                | "note"
                | "rect"
                | "critical"
                | "break"
        ) {
            continue;
        }
        let arrows = ["-->>", "->>", "-->", "->", "--x", "-x", "--)", "-)"];
        let Some((at, op)) = arrows
            .iter()
            .filter_map(|op| line.find(op).map(|at| (at, *op)))
            .min_by_key(|(at, op)| (*at, usize::MAX.saturating_sub(op.len())))
        else {
            return Err(err(
                n,
                format!("Expected a message such as “A->>B: text”, found “{line}”."),
            ));
        };
        let from = line.get(..at).unwrap_or_default().trim().trim_end_matches(['+', '-']);
        let rest = line.get(at.saturating_add(op.len())..).unwrap_or_default();
        let (to, text) = rest.split_once(':').unwrap_or((rest, ""));
        let to = to.trim().trim_start_matches(['+', '-']);
        if from.is_empty() || to.is_empty() {
            return Err(err(n, "A message needs a sender and a receiver."));
        }
        meet(from, None, &mut participants);
        meet(to, None, &mut participants);
        messages.push(Message {
            from: from.to_owned(),
            to: to.to_owned(),
            text: text.trim().to_owned(),
            dashed: op.starts_with("--"),
        });
    }
    Ok(MermaidDiagram::Sequence { participants, messages })
}

// ---- Layout ----

/// A placed box.
#[derive(Clone, Debug, PartialEq)]
struct Placed {
    label: String,
    shape: NodeShape,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// A placed edge: its points, label position, look.
#[derive(Clone, Debug, PartialEq)]
struct Wire {
    points: Vec<[f32; 2]>,
    label: Option<(String, [f32; 2])>,
    dashed: bool,
    thick: bool,
    arrow: bool,
}

/// A diagram laid out: its size, boxes, wires and lifelines.
#[derive(Clone, Debug, PartialEq, Default)]
struct Drawn {
    w: f32,
    h: f32,
    boxes: Vec<Placed>,
    wires: Vec<Wire>,
    lifelines: Vec<[f32; 3]>,
}

const PAD: f32 = 16.0;
const GAP: f32 = 32.0;
const RANK_GAP: f32 = 56.0;
const CHAR_W: f32 = 7.5;

fn count(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

fn box_size(label: &str, shape: NodeShape) -> (f32, f32) {
    let w = (count(label.chars().count()) * CHAR_W + 32.0).max(72.0);
    match shape {
        NodeShape::Diamond => (w + 24.0, 64.0),
        NodeShape::Circle => (w.max(56.0), w.max(56.0)),
        _ => (w, 40.0),
    }
}

fn layout(d: &MermaidDiagram) -> Drawn {
    match d {
        MermaidDiagram::Flowchart {
            horizontal,
            nodes,
            edges,
        } => flow_layout(*horizontal, nodes, edges),
        MermaidDiagram::Sequence { participants, messages } => sequence_layout(participants, messages),
    }
}

/// Ranks by longest path from the sources, ignoring edges that close a cycle (found by a depth-first walk).
fn ranks(nodes: &[FlowNode], edges: &[FlowEdge]) -> Vec<usize> {
    let index: BTreeMap<&str, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    let forward: Vec<(usize, usize)> = {
        let pairs: Vec<(usize, usize)> = edges
            .iter()
            .filter_map(|e| Some((*index.get(e.from.as_str())?, *index.get(e.to.as_str())?)))
            .collect();
        // Depth-first order; an edge to a node still on the stack is a back edge.
        let mut state = vec![0_u8; nodes.len()];
        let mut back = Vec::new();
        for start in 0..nodes.len() {
            let mut stack = vec![(start, 0_usize)];
            if state.get(start).copied() != Some(0) {
                continue;
            }
            if let Some(s) = state.get_mut(start) {
                *s = 1;
            }
            while let Some((v, k)) = stack.pop() {
                let outs: Vec<(usize, usize)> = pairs.iter().copied().filter(|(a, _)| *a == v).collect();
                if let Some(&(_, w)) = outs.get(k) {
                    stack.push((v, k.saturating_add(1)));
                    match state.get(w).copied() {
                        Some(0) => {
                            if let Some(s) = state.get_mut(w) {
                                *s = 1;
                            }
                            stack.push((w, 0));
                        }
                        Some(1) => back.push((v, w)),
                        _ => {}
                    }
                } else if let Some(s) = state.get_mut(v) {
                    *s = 2;
                }
            }
        }
        pairs.into_iter().filter(|p| !back.contains(p) && p.0 != p.1).collect()
    };
    let mut rank = vec![0_usize; nodes.len()];
    for _ in 0..nodes.len() {
        let mut changed = false;
        for &(a, b) in &forward {
            let want = rank.get(a).copied().unwrap_or(0).saturating_add(1);
            if let Some(r) = rank.get_mut(b)
                && *r < want
            {
                *r = want;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    rank
}

fn flow_layout(horizontal: bool, nodes: &[FlowNode], edges: &[FlowEdge]) -> Drawn {
    let rank = ranks(nodes, edges);
    let depth = rank.iter().copied().max().map_or(0, |m| m.saturating_add(1));
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); depth];
    for (i, r) in rank.iter().enumerate() {
        if let Some(l) = layers.get_mut(*r) {
            l.push(i);
        }
    }
    let sizes: Vec<(f32, f32)> = nodes.iter().map(|n| box_size(&n.label, n.shape)).collect();
    // Along a layer (across) and between layers (down), in the diagram's direction.
    let across = |s: (f32, f32)| if horizontal { s.1 } else { s.0 };
    let down = |s: (f32, f32)| if horizontal { s.0 } else { s.1 };
    let layer_len: Vec<f32> = layers
        .iter()
        .map(|l| {
            l.iter().map(|&i| sizes.get(i).map_or(0.0, |s| across(*s))).sum::<f32>()
                + GAP * count(l.len().saturating_sub(1))
        })
        .collect();
    let widest = layer_len.iter().copied().fold(0.0_f32, f32::max);
    let layer_depth: Vec<f32> = layers
        .iter()
        .map(|l| {
            l.iter()
                .map(|&i| sizes.get(i).map_or(0.0, |s| down(*s)))
                .fold(0.0, f32::max)
        })
        .collect();
    let mut boxes: Vec<Placed> = nodes
        .iter()
        .map(|n| Placed {
            label: n.label.clone(),
            shape: n.shape,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        })
        .collect();
    let mut at_down = PAD;
    for ((layer, len), thick) in layers.iter().zip(&layer_len).zip(&layer_depth) {
        let mut at_across = PAD + (widest - len) / 2.0;
        for &i in layer {
            let (w, h) = sizes.get(i).copied().unwrap_or_default();
            let (a, d) = (across((w, h)), down((w, h)));
            let off = (thick - d) / 2.0;
            if let Some(b) = boxes.get_mut(i) {
                (b.w, b.h) = (w, h);
                if horizontal {
                    (b.x, b.y) = (at_down + off, at_across);
                } else {
                    (b.x, b.y) = (at_across, at_down + off);
                }
            }
            at_across += a + GAP;
        }
        at_down += thick + RANK_GAP;
    }
    let index: BTreeMap<&str, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    // An edge that skips a rank would cross the boxes between; it goes round them instead, along a lane past the
    // widest layer (one lane per such edge).
    let mut lanes = 0_u16;
    let lane_at = |n: u16| PAD + widest + 20.0 + 24.0 * f32::from(n);
    let wires = edges
        .iter()
        .filter_map(|e| {
            let (ia, ib) = (*index.get(e.from.as_str())?, *index.get(e.to.as_str())?);
            let (a, b) = (boxes.get(ia)?, boxes.get(ib)?);
            let skips = rank.get(ia)?.abs_diff(*rank.get(ib)?) > 1;
            let (points, mid) = if skips {
                let lane = lane_at(lanes);
                lanes = lanes.saturating_add(1);
                let (ac, bc) = ([a.x + a.w / 2.0, a.y + a.h / 2.0], [b.x + b.w / 2.0, b.y + b.h / 2.0]);
                if horizontal {
                    let (p, q) = ([ac[0], a.y + a.h], [bc[0], b.y + b.h]);
                    (vec![p, [p[0], lane], [q[0], lane], q], [(p[0] + q[0]) / 2.0, lane])
                } else {
                    let (p, q) = ([a.x + a.w, ac[1]], [b.x + b.w, bc[1]]);
                    (vec![p, [lane, p[1]], [lane, q[1]], q], [lane, (p[1] + q[1]) / 2.0])
                }
            } else {
                let (p, q) = ports(a, b, horizontal);
                (vec![p, q], [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0])
            };
            Some(Wire {
                points,
                label: e.label.clone().map(|l| (l, mid)),
                dashed: e.line == EdgeLine::Dotted,
                thick: e.line == EdgeLine::Thick,
                arrow: e.arrow,
            })
        })
        .collect();
    let lanes_w = if lanes == 0 { 0.0 } else { lane_at(lanes) - PAD - widest };
    let (span_a, span_d) = (widest + 2.0 * PAD + lanes_w, (at_down - RANK_GAP + PAD).max(2.0 * PAD));
    let (w, h) = if horizontal { (span_d, span_a) } else { (span_a, span_d) };
    Drawn {
        w,
        h,
        boxes,
        wires,
        lifelines: Vec::new(),
    }
}

/// Where an edge leaves `a` and enters `b`: the facing sides' centres.
fn ports(a: &Placed, b: &Placed, horizontal: bool) -> ([f32; 2], [f32; 2]) {
    let (ac, bc) = ([a.x + a.w / 2.0, a.y + a.h / 2.0], [b.x + b.w / 2.0, b.y + b.h / 2.0]);
    if horizontal {
        let forward = bc[0] >= ac[0];
        let (ax, bx) = if forward { (a.x + a.w, b.x) } else { (a.x, b.x + b.w) };
        ([ax, ac[1]], [bx, bc[1]])
    } else {
        let forward = bc[1] >= ac[1];
        let (ay, by) = if forward { (a.y + a.h, b.y) } else { (a.y, b.y + b.h) };
        ([ac[0], ay], [bc[0], by])
    }
}

fn sequence_layout(participants: &[(String, String)], messages: &[Message]) -> Drawn {
    let widths: Vec<f32> = participants
        .iter()
        .map(|(_, l)| box_size(l, NodeShape::Rect).0)
        .collect();
    let longest = messages
        .iter()
        .map(|m| count(m.text.chars().count()) * CHAR_W)
        .fold(0.0, f32::max);
    let column = widths
        .iter()
        .copied()
        .fold(120.0_f32, f32::max)
        .max(longest.min(320.0) + 24.0);
    let center = |i: usize| PAD + column * count(i) + column / 2.0;
    let row = 44.0;
    let top = PAD + 40.0 + 24.0;
    let bottom = top + row * count(messages.len());
    let boxes = participants
        .iter()
        .zip(&widths)
        .enumerate()
        .map(|(i, ((_, label), w))| Placed {
            label: label.clone(),
            shape: NodeShape::Rect,
            x: center(i) - w / 2.0,
            y: PAD,
            w: *w,
            h: 40.0,
        })
        .collect();
    let lifelines = (0..participants.len())
        .map(|i| [center(i), PAD + 40.0, bottom])
        .collect();
    let place = |id: &str| participants.iter().position(|(p, _)| p == id).unwrap_or(0);
    let wires = messages
        .iter()
        .enumerate()
        .map(|(k, m)| {
            let y = top + row * count(k) + row / 2.0;
            let (a, b) = (center(place(&m.from)), center(place(&m.to)));
            let points = if (a - b).abs() < 1.0 {
                vec![[a, y - 8.0], [a + 32.0, y - 8.0], [a + 32.0, y + 8.0], [a, y + 8.0]]
            } else {
                vec![[a, y], [b, y]]
            };
            Wire {
                points,
                label: (!m.text.is_empty()).then(|| {
                    (
                        m.text.clone(),
                        [(a + b) / 2.0 + if (a - b).abs() < 1.0 { 64.0 } else { 0.0 }, y - 14.0],
                    )
                }),
                dashed: m.dashed,
                thick: false,
                arrow: true,
            }
        })
        .collect();
    Drawn {
        w: 2.0 * PAD + column * count(participants.len()),
        h: bottom + PAD,
        boxes,
        wires,
        lifelines,
    }
}

// ---- View ----

/// Which face shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MermaidView {
    /// The drawing.
    #[default]
    Diagram,
    /// The source.
    Source,
}

/// What a Mermaid block shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct MermaidProps {
    /// The Mermaid source.
    pub chart: Value<String>,
    /// More may arrive: the source shows until it ends.
    pub streaming: Value<bool>,
    /// The diagram's accessible name; "Diagram" by default.
    pub title: Value<Option<String>>,
    /// The face it opens on.
    pub default_view: MermaidView,
}

impl Default for MermaidProps {
    fn default() -> Self {
        Self {
            chart: Value::Fixed(String::new()),
            streaming: Value::Fixed(false),
            title: Value::Fixed(None),
            default_view: MermaidView::Diagram,
        }
    }
}

impl MermaidProps {
    setters!(default_view: MermaidView);
    value_setters!(
        /// Set [`chart`](Self::chart): a value or a closure.
        chart: String,
        /// Set [`streaming`](Self::streaming): a value or a closure.
        streaming: bool,
        /// Set [`title`](Self::title): a value or a closure.
        title: Option<String>,
    );
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Face {
    Streaming,
    Source,
    Diagram(MermaidDiagram),
    Error(MermaidError),
}

const ZOOMS: [f32; 7] = [0.5, 0.67, 0.8, 1.0, 1.25, 1.5, 2.0];
const UNZOOMED: usize = 3;

/// A Mermaid block.
#[must_use]
pub fn mermaid(props: MermaidProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let MermaidProps {
            chart,
            streaming,
            title,
            default_view,
        } = props;
        let chart = gui::Computed::new(move || crate::read(&chart));
        let streaming = gui::Computed::new(move || crate::read(&streaming));
        let view = Signal::new(default_view);
        let zoom = Signal::new(UNZOOMED);
        let pan = Signal::new([0.0_f32, 0.0]);
        let full = Signal::new(false);
        let parsed = gui::Computed::new(move || chart.with(|s| parse_mermaid(s)));
        let face = gui::Computed::new(move || {
            if streaming.get() {
                Face::Streaming
            } else if view.get() == MermaidView::Source {
                Face::Source
            } else {
                match parsed.get() {
                    Ok(d) => Face::Diagram(d),
                    Err(e) => Face::Error(e),
                }
            }
        });
        let name = gui::Computed::new(move || crate::read(&title).unwrap_or_else(|| "Diagram".to_owned()));
        let zoom_by = move |by: isize| {
            zoom.update(|z| *z = z.saturating_add_signed(by).min(ZOOMS.len().saturating_sub(1)));
            if zoom.get_untracked() == UNZOOMED {
                pan.set([0.0, 0.0]);
            }
        };
        let reset = move || {
            zoom.set(UNZOOMED);
            pan.set([0.0, 0.0]);
        };
        let on_key = move |ev: &gui::KeyEvent| -> bool {
            let step = 40.0;
            let zoomed = zoom.get_untracked() != UNZOOMED;
            let mv = |dx: f32, dy: f32| pan.update(|p| *p = [p[0] + dx, p[1] + dy]);
            match ev.text.as_deref() {
                Some("+" | "=") => zoom_by(1),
                Some("-") => zoom_by(-1),
                Some("0") => reset(),
                _ if zoomed && ev.is(NamedKey::ArrowLeft) => mv(step, 0.0),
                _ if zoomed && ev.is(NamedKey::ArrowRight) => mv(-step, 0.0),
                _ if zoomed && ev.is(NamedKey::ArrowUp) => mv(0.0, step),
                _ if zoomed && ev.is(NamedKey::ArrowDown) => mv(0.0, -step),
                _ => return false,
            }
            true
        };
        let copier = use_copy();
        let header = div()
            .named("mermaid-header")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(2.0)
            .padding_left(12.0)
            .padding_right(6.0)
            .height(40.0)
            .border_bottom(1.0)
            .border_color(move || c.get().border)
            .child(
                text_bound(move || name.get())
                    .named("mermaid-title")
                    .flex_grow(1.0)
                    .text_size(13.0)
                    .font_weight(500)
                    .text_color(move || c.get().fg_muted),
            )
            .child(show(
                move || matches!(face.get(), Face::Diagram(_)),
                move || {
                    div()
                        .display(Display::Flex)
                        .gap(2.0)
                        .child(tool(c, "mermaid-zoom-out", "Zoom out", glyphs::zoom_out(), move || {
                            zoom_by(-1)
                        }))
                        .child(
                            text_bound(move || {
                                format!("{}%", (ZOOMS.get(zoom.get()).copied().unwrap_or(1.0) * 100.0).round())
                            })
                            .named("mermaid-zoom-level")
                            .tabular_nums(true)
                            .text_size(12.0)
                            .min_width(40.0)
                            .text_align(TextAlign::Center)
                            .align_self(Align::Center)
                            .text_color(move || c.get().fg_subtle),
                        )
                        .child(tool(c, "mermaid-zoom-in", "Zoom in", glyphs::zoom_in(), move || {
                            zoom_by(1)
                        }))
                        .child(tool(c, "mermaid-zoom-reset", "Reset zoom", glyphs::scan(), reset))
                        .child(tool(
                            c,
                            "mermaid-fullscreen",
                            "Full screen",
                            glyphs::maximize(),
                            move || full.set(true),
                        ))
                },
            ))
            .child(show(
                move || !streaming.get(),
                move || {
                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                        .named("mermaid-toggle")
                        .into_div()
                        .aria_pressed(move || Some(view.get() == MermaidView::Source))
                        .text_color(move || c.get().fg_muted)
                        .on_click(move |_| {
                            view.update(|v| {
                                *v = match v {
                                    MermaidView::Diagram => MermaidView::Source,
                                    MermaidView::Source => MermaidView::Diagram,
                                }
                            });
                        })
                        .child(icon(Icon::FileCode).size(14.0))
                        .child(text_bound(move || {
                            if view.get() == MermaidView::Source {
                                "Diagram"
                            } else {
                                "Source"
                            }
                            .to_owned()
                        }))
                },
            ))
            .child(copy_button(c, copier, move || chart.get_untracked()).named("mermaid-copy"));
        let body = dynamic_view(
            move || face.get(),
            move |f: &Face| match f {
                Face::Streaming | Face::Source => source(c, chart).into_element(),
                Face::Error(e) => div()
                    .named("mermaid-error")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(
                        div()
                            .display(Display::Flex)
                            .gap(8.0)
                            .padding(12.0)
                            .background(move || c.get().status.red.bg)
                            .text_color(move || c.get().status.red.fg)
                            .text_size(13.0)
                            .child(icon(Icon::TriangleAlert).size(16.0))
                            .child(text(format!("This diagram has an error. {e}")).named("mermaid-error-message")),
                    )
                    .child(source(c, chart))
                    .into_element(),
                Face::Diagram(d) => div()
                    .named("mermaid-stage")
                    .role(Role::Image)
                    .aria_label(move || Some(name.get()))
                    .focusable()
                    .on_key_down(on_key)
                    .overflow(Overflow::Hidden)
                    .display(Display::Flex)
                    .justify_content(Justify::Center)
                    .padding(8.0)
                    .background(move || c.get().bg_subtle)
                    .child(
                        drawing_of(c, &layout(d))
                            .scale(move || ZOOMS.get(zoom.get()).copied().unwrap_or(1.0))
                            .translate_x(move || pan.get()[0])
                            .translate_y(move || pan.get()[1])
                            .transition(Properties::TRANSFORM)
                            .duration_ms(if motion::reduced() { 0.0 } else { 200.0 })
                            .ease(motion::EASE_OUT),
                    )
                    .into_element(),
            },
        );
        let full_view = dialog(DialogSize::Full, gui::text_bound(move || name.get()), move |p| {
            p.named("mermaid-fullscreen-dialog").child(dynamic_view(
                move || face.get(),
                move |f: &Face| match f {
                    Face::Diagram(d) => div()
                        .overflow(Overflow::Scroll)
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .child(drawing_of(c, &layout(d)))
                        .into_element(),
                    _ => div().into_element(),
                },
            ))
        })
        .open(full);
        div()
            .named("mermaid")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.lg)
            .background(move || c.get().card)
            .overflow(Overflow::Hidden)
            .child(header)
            .child(body)
            .child(full_view)
    })
    .into_element()
}

fn tool(c: ChatcnHandle, name: &'static str, label: &'static str, glyph: Icon, f: impl Fn() + 'static) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .named(name)
        .into_div()
        .aria_label(label.to_owned())
        .text_color(move || c.get().fg_subtle)
        .child(icon(glyph).size(14.0))
        .on_click(move |_| f())
}

fn source(c: ChatcnHandle, chart: gui::Computed<String>) -> Div {
    div()
        .named("mermaid-source")
        .overflow_x(Overflow::Scroll)
        .padding(12.0)
        .font_family(move || c.mono())
        .text_size(12.5)
        .line_height(LineHeight::Px(20.0))
        .text_color(move || c.get().fg)
        .child(text_bound(move || chart.get()))
}

/// The drawing: wires and lifelines as figures under absolutely placed boxes and labels.
fn drawing_of(c: ChatcnHandle, d: &Drawn) -> Div {
    let t = gui::untrack(|| c.get());
    let mut out = div()
        .named("mermaid-diagram")
        .position(Position::Relative)
        .width(d.w)
        .height(d.h)
        .flex_shrink(0.0)
        .child(
            figures(wire_figures(t, d))
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(d.w)
                .height(d.h),
        );
    for b in &d.boxes {
        out = out.child(node_box(c, b));
    }
    for w in &d.wires {
        if let Some((label, [x, y])) = &w.label {
            let width = count(label.chars().count()) * 6.5 + 12.0;
            out = out.child(
                div()
                    .named("mermaid-edge-label")
                    .position(Position::Absolute)
                    .left(x - width / 2.0)
                    .top(y - 9.0)
                    .width(width)
                    .height(18.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(move || c.get().radius.sm)
                    .background(move || c.get().card)
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted)
                    .child(text(label.clone()).nowrap(true)),
            );
        }
    }
    out
}

fn node_box(c: ChatcnHandle, b: &Placed) -> Div {
    let radius = match b.shape {
        NodeShape::Rect => 6.0,
        NodeShape::Round => 12.0,
        NodeShape::Stadium | NodeShape::Circle => b.h / 2.0,
        NodeShape::Diamond => 0.0,
    };
    let diamond = b.shape == NodeShape::Diamond;
    div()
        .named("mermaid-node")
        .position(Position::Absolute)
        .left(b.x)
        .top(b.y)
        .width(b.w)
        .height(b.h)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .padding_x(12.0)
        .radius(radius)
        .border(if diamond { 0.0 } else { 1.0 })
        .border_color(move || c.get().border_hover)
        .background(move || (!diamond).then(|| c.get().card))
        .text_size(12.5)
        .text_color(move || c.get().fg)
        .child(text(b.label.clone()).text_align(TextAlign::Center))
}

fn wire_figures(t: ChatcnTokens, d: &Drawn) -> Vec<Figure> {
    let line = t.fg_subtle;
    let mut out = Vec::new();
    for b in d.boxes.iter().filter(|b| b.shape == NodeShape::Diamond) {
        let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        let shape = Path::builder()
            .move_to(cx, b.y)
            .line_to(b.x + b.w, cy)
            .line_to(cx, b.y + b.h)
            .line_to(b.x, cy)
            .close();
        out.push(shape.clone().fill(t.card));
        out.push(shape.stroke(t.border_hover, 1.0));
    }
    for [x, y0, y1] in &d.lifelines {
        let path = Path::builder()
            .move_to(*x, *y0)
            .line_to(*x, *y1)
            .build()
            .dashed(&Dash::default().array(vec![4.0, 4.0]));
        out.push(Figure::new(
            path,
            gui::PathStyle::stroke(gui::scene::Gradient::Solid(t.border), gui::Stroke::round(1.0)),
        ));
    }
    for w in &d.wires {
        let mut points = w.points.iter();
        let Some(first) = points.next() else {
            continue;
        };
        let mut path = Path::builder().move_to(first[0], first[1]);
        for p in points.clone() {
            path = path.line_to(p[0], p[1]);
        }
        let mut built = path.build();
        if w.dashed {
            built = built.dashed(&Dash::default().array(vec![5.0, 4.0]));
        }
        let width = if w.thick { 2.5 } else { 1.25 };
        out.push(Figure::new(
            built,
            gui::PathStyle::stroke(gui::scene::Gradient::Solid(line), gui::Stroke::round(width)),
        ));
        if w.arrow {
            let n = w.points.len();
            if let (Some(a), Some(b)) = (w.points.get(n.saturating_sub(2)), w.points.get(n.saturating_sub(1))) {
                out.push(arrow_head(*a, *b).fill(line));
            }
        }
    }
    out
}

fn arrow_head(a: [f32; 2], b: [f32; 2]) -> gui::PathBuilder {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy).max(f32::EPSILON);
    let (ux, uy) = (dx / len, dy / len);
    let (size, half) = (8.0, 4.0);
    let base = [b[0] - ux * size, b[1] - uy * size];
    Path::builder()
        .move_to(b[0], b[1])
        .line_to(base[0] - uy * half, base[1] + ux * half)
        .line_to(base[0] + uy * half, base[1] - ux * half)
        .close()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flowcharts_read_shapes_labels_and_chains() {
        let d = parse_mermaid(
            "flowchart TD\n  A[Request] --> B{Cached?}\n  B -->|yes| C(Serve)\n  B -- no --> D[Fetch] --> C",
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let MermaidDiagram::Flowchart {
            horizontal,
            nodes,
            edges,
        } = d
        else {
            panic!("not a flowchart");
        };
        assert!(!horizontal);
        assert_eq!(
            nodes.iter().map(|n| n.label.as_str()).collect::<Vec<_>>(),
            ["Request", "Cached?", "Serve", "Fetch"]
        );
        assert_eq!(nodes.get(1).map(|n| n.shape), Some(NodeShape::Diamond));
        assert_eq!(edges.len(), 4);
        assert_eq!(edges.get(1).and_then(|e| e.label.as_deref()), Some("yes"));
        assert_eq!(edges.get(2).and_then(|e| e.label.as_deref()), Some("no"));
        let ranks = ranks(&nodes, &edges);
        assert_eq!(ranks, vec![0, 1, 3, 2]);
    }

    #[test]
    fn sequences_read_participants_and_replies_and_errors_name_the_line() {
        let d = parse_mermaid("sequenceDiagram\n participant U as User\n U->>API: GET /me\n API-->>U: 200")
            .unwrap_or_else(|e| panic!("{e}"));
        let MermaidDiagram::Sequence { participants, messages } = d else {
            panic!("not a sequence");
        };
        assert_eq!(
            participants,
            vec![("U".into(), "User".into()), ("API".into(), "API".into())]
        );
        assert_eq!(messages.get(1).map(|m| m.dashed), Some(true));
        assert_eq!(parse_mermaid("pie\n \"a\": 1").map_err(|e| e.line), Err(1));
        assert_eq!(parse_mermaid("flowchart LR\n A[open --> B").map_err(|e| e.line), Err(2));
    }
}
