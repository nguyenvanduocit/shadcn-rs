//! A graph of entities and their relations: a seeded layout that rests before the first frame, search that lights
//! matches and their neighbours, and a focused entity whose relations read as text with links to focus next.

use std::collections::HashSet;

use gui::component::{dynamic_view, each, once};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Calc, Computed, Div, Element, KeyEvent, Live, NamedKey, Role, Signal, div, text, text_bound};

use super::notebook_parts::{col, fd, narrow, row};
use crate::data::parts::{canvas, stroke};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A node of the graph.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GraphEntity {
    /// Unique id.
    pub id: String,
    /// Label shown on the node.
    pub label: String,
    /// Its type (`Company`, `Person`).
    pub kind: String,
}

impl GraphEntity {
    /// An entity.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: kind.into(),
        }
    }
}

/// An edge of the graph, read `from label to` (`Tidewater builds Ledger API`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GraphRelation {
    /// The subject's id.
    pub from: String,
    /// The object's id.
    pub to: String,
    /// The verb.
    pub label: String,
}

impl GraphRelation {
    /// A relation.
    #[must_use]
    pub fn new(from: impl Into<String>, to: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            label: label.into(),
        }
    }
}

/// The graph.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct KnowledgeGraphProps {
    /// The nodes.
    pub entities: Vec<GraphEntity>,
    /// The edges; those naming a missing entity are skipped.
    pub relations: Vec<GraphRelation>,
    /// The layout seed: the same seed lays the same graph out the same way.
    pub seed: u64,
    /// The graph's height in pixels.
    pub height: f32,
}

impl Default for KnowledgeGraphProps {
    fn default() -> Self {
        Self {
            entities: Vec::new(),
            relations: Vec::new(),
            seed: 1,
            height: 420.0,
        }
    }
}

impl KnowledgeGraphProps {
    setters!(entities: Vec<GraphEntity>, relations: Vec<GraphRelation>, seed: u64, height: f32);
}

/// Where an entity rests, in the unit square.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphPoint {
    /// The entity's id.
    pub id: String,
    /// Across, 0 to 1.
    pub x: f64,
    /// Down, 0 to 1.
    pub y: f64,
}

/// A stable 64-bit mix of `seed` and `text` (FNV-1a then SplitMix64's finaliser): where a node starts.
fn mix(seed: u64, text: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ seed;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

fn unit(bits: u64) -> f64 {
    f64::from(u32::try_from(bits >> 40).unwrap_or(0)) / f64::from(1_u32 << 24)
}

/// The resting layout of `entities` joined by `relations`, by a seeded force simulation (Fruchterman and Reingold,
/// 1991) run to rest: the same input and seed always give the same points, fitted to the unit square.
#[must_use]
pub fn knowledge_graph_layout(entities: &[GraphEntity], relations: &[GraphRelation], seed: u64) -> Vec<GraphPoint> {
    const ROUNDS: usize = 300;
    const GRAVITY: f64 = 2.0;
    let n = entities.len();
    if n == 0 {
        return Vec::new();
    }
    let mut pos: Vec<(f64, f64)> = entities
        .iter()
        .map(|e| {
            let h = mix(seed, &e.id);
            (unit(h), unit(h.rotate_left(24)))
        })
        .collect();
    let index = |id: &str| entities.iter().position(|e| e.id == id);
    let edges: Vec<(usize, usize)> = relations
        .iter()
        .filter_map(|r| Some((index(&r.from)?, index(&r.to)?)))
        .filter(|(a, b)| a != b)
        .collect();
    let k = 1.0 / fd(n).sqrt();
    for round in 0..ROUNDS {
        let heat = 0.1 * (1.0 - fd(round) / fd(ROUNDS));
        let mut push = vec![(0.0_f64, 0.0_f64); n];
        for a in 0..n {
            for b in a.saturating_add(1)..n {
                let (Some(pa), Some(pb)) = (pos.get(a).copied(), pos.get(b).copied()) else {
                    continue;
                };
                let (dx, dy) = (pa.0 - pb.0, pa.1 - pb.1);
                let d = (dx * dx + dy * dy).sqrt().max(1e-4);
                let f = k * k / d;
                let (ux, uy) = (dx / d * f, dy / d * f);
                if let Some(p) = push.get_mut(a) {
                    p.0 += ux;
                    p.1 += uy;
                }
                if let Some(p) = push.get_mut(b) {
                    p.0 -= ux;
                    p.1 -= uy;
                }
            }
        }
        for &(a, b) in &edges {
            let (Some(pa), Some(pb)) = (pos.get(a).copied(), pos.get(b).copied()) else {
                continue;
            };
            let (dx, dy) = (pa.0 - pb.0, pa.1 - pb.1);
            let d = (dx * dx + dy * dy).sqrt().max(1e-4);
            let f = d * d / k;
            let (ux, uy) = (dx / d * f, dy / d * f);
            if let Some(p) = push.get_mut(a) {
                p.0 -= ux;
                p.1 -= uy;
            }
            if let Some(p) = push.get_mut(b) {
                p.0 += ux;
                p.1 += uy;
            }
        }
        // Gravity toward the centre keeps parts that share no edge near the rest; positions are free (no clamp to
        // the box, which would pin nodes into its corners and erase the seed), and the fit below scales them in.
        for (p, (fx, fy)) in pos.iter_mut().zip(push) {
            let (fx, fy) = (fx - (p.0 - 0.5) * GRAVITY, fy - (p.1 - 0.5) * GRAVITY);
            let len = (fx * fx + fy * fy).sqrt().max(1e-9);
            let step = len.min(heat);
            p.0 += fx / len * step;
            p.1 += fy / len * step;
        }
    }
    let fit = |values: &mut dyn Iterator<Item = f64>| {
        values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let (x0, x1) = fit(&mut pos.iter().map(|p| p.0));
    let (y0, y1) = fit(&mut pos.iter().map(|p| p.1));
    let scale = |v: f64, lo: f64, hi: f64| if hi - lo > 1e-9 { (v - lo) / (hi - lo) } else { 0.5 };
    entities
        .iter()
        .zip(pos)
        .map(|(e, (x, y))| GraphPoint {
            id: e.id.clone(),
            x: scale(x, x0, x1),
            y: scale(y, y0, y1),
        })
        .collect()
}

/// The ids lit by `focus` (it and its neighbours) or else by `query` (matching labels and their neighbours); none
/// means every entity is lit.
#[must_use]
pub fn knowledge_graph_lit(
    entities: &[GraphEntity],
    relations: &[GraphRelation],
    focus: Option<&str>,
    query: &str,
) -> Option<HashSet<String>> {
    let seeds: HashSet<String> = match focus.filter(|f| entities.iter().any(|e| e.id == *f)) {
        Some(f) => std::iter::once(f.to_owned()).collect(),
        None => {
            let q = query.trim().to_lowercase();
            if q.is_empty() {
                return None;
            }
            entities
                .iter()
                .filter(|e| e.label.to_lowercase().contains(&q))
                .map(|e| e.id.clone())
                .collect()
        }
    };
    let mut lit = seeds.clone();
    for r in relations {
        if seeds.contains(&r.from) {
            lit.insert(r.to.clone());
        }
        if seeds.contains(&r.to) {
            lit.insert(r.from.clone());
        }
    }
    Some(lit)
}

/// A knowledge graph being built.
#[must_use]
pub struct KnowledgeGraph {
    props: gui::value::Value<KnowledgeGraphProps>,
    focus: Bind<Option<String>>,
}

/// Explore entities and how they relate.
pub fn knowledge_graph<M>(props: impl IntoValue<KnowledgeGraphProps, M>) -> KnowledgeGraph {
    KnowledgeGraph {
        props: props.into_value(),
        focus: Bind::default_value(None),
    }
}

impl KnowledgeGraph {
    /// Bind the focused entity's id.
    pub fn focus(mut self, model: impl Into<gui::Model<Option<String>>>) -> Self {
        self.focus = self.focus.with_model(model);
        self
    }
    /// The entity focused at first, kept by the graph.
    pub fn default_focus(mut self, id: Option<String>) -> Self {
        self.focus = self.focus.with_default(id);
        self
    }
    /// Hear focus changes.
    pub fn on_focus_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.focus = self.focus.on_change(f);
        self
    }
}

const PAD_X: f32 = 72.0;
const PAD_Y: f32 = 22.0;

impl IntoElement for KnowledgeGraph {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let model = once::use_model(self.focus);
            let c = use_chatcn();
            let query = Signal::new(String::new());
            let size = Signal::new((0.0_f32, 0.0_f32));
            let layout =
                Computed::new(move || data.with(|p| knowledge_graph_layout(&p.entities, &p.relations, p.seed)));
            // The focus, kept only while its entity is in the data.
            let focus = Computed::new(move || {
                model
                    .get()
                    .flatten()
                    .filter(|id| data.with(|p| p.entities.iter().any(|e| e.id == *id)))
            });
            let lit = Computed::new(move || {
                let q = query.get();
                let f = focus.get();
                data.with(|p| knowledge_graph_lit(&p.entities, &p.relations, f.as_deref(), &q))
            });
            let at = move |id: &str| -> Option<(f32, f32)> {
                let (w, h) = size.get();
                layout.with(|points| {
                    points.iter().find(|p| p.id == id).map(|p| {
                        (
                            PAD_X + narrow(p.x) * (w - 2.0 * PAD_X).max(0.0),
                            PAD_Y + narrow(p.y) * (h - 2.0 * PAD_Y).max(0.0),
                        )
                    })
                })
            };
            let edges = canvas(move || {
                let t = c.get();
                let f = focus.get();
                let lit = lit.get();
                data.with(|p| {
                    p.relations
                        .iter()
                        .filter_map(|r| {
                            let (a, b) = (at(&r.from)?, at(&r.to)?);
                            let strong = match (&f, &lit) {
                                (Some(f), _) => r.from == *f || r.to == *f,
                                (None, Some(lit)) => lit.contains(&r.from) && lit.contains(&r.to),
                                (None, None) => true,
                            };
                            let colour = match (strong, f.is_some() || lit.is_some()) {
                                (true, true) => t.fg_muted,
                                (true, false) => t.border_strong,
                                (false, _) => t.border,
                            };
                            Some(stroke(
                                gui::Path::builder().move_to(a.0, a.1).line_to(b.0, b.1),
                                colour,
                                1.0,
                                None,
                            ))
                        })
                        .collect()
                })
            })
            .position(Position::Absolute)
            .left(0.0)
            .top(0.0)
            .size(pct(100.0))
            .pass_through()
            .aria_hidden(true);
            let set_focus = move |id: Option<String>| model.set(id);
            let graph = div()
                .named("knowledge-graph-canvas")
                .position(Position::Relative)
                .flex_grow(1.0)
                .min_width(0.0)
                .height(move || data.with(|p| p.height))
                .radius(move || c.get().radius.lg)
                .background(move || c.get().inset)
                .overflow(Overflow::Hidden)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    let (w, h) = size.get_untracked();
                    if (w - b.width).abs() > 0.5 || (h - b.height).abs() > 0.5 {
                        size.set((b.width, b.height));
                    }
                })
                .child(edges)
                .child(each(
                    move || data.with(|p| p.entities.clone()),
                    |e| e.id.clone(),
                    move |entity| node(c, entity, at, focus, lit, set_focus),
                ));
            let search = shadcn::input()
                .model(query)
                .named("knowledge-graph-search")
                .placeholder("Search entities…")
                .map(move |input| {
                    input.aria_label("Search entities").on_key_down(move |ev: &KeyEvent| {
                        if ev.is(NamedKey::Escape) {
                            query.set(String::new());
                            true
                        } else {
                            false
                        }
                    })
                });
            let footer = row(16.0)
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let rels = p
                                .relations
                                .iter()
                                .filter(|r| {
                                    p.entities.iter().any(|e| e.id == r.from) && p.entities.iter().any(|e| e.id == r.to)
                                })
                                .count();
                            format!(
                                "{} {}, {rels} {}",
                                p.entities.len(),
                                if p.entities.len() == 1 { "entity" } else { "entities" },
                                if rels == 1 { "relation" } else { "relations" }
                            )
                        })
                    })
                    .named("knowledge-graph-summary")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let mut kinds: Vec<&str> = Vec::new();
                            for e in &p.entities {
                                if !kinds.contains(&e.kind.as_str()) {
                                    kinds.push(&e.kind);
                                }
                            }
                            kinds.join(", ")
                        })
                    })
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
                );
            row(16.0)
                .named("knowledge-graph")
                .align_items(Align::Start)
                .width(pct(100.0))
                .on_key_down(move |ev: &KeyEvent| {
                    if ev.is(NamedKey::Escape) && focus.get_untracked().is_some() {
                        model.set(None);
                        return true;
                    }
                    false
                })
                .child(
                    col(8.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(div().max_width(256.0).child(search))
                        .child(graph)
                        .child(footer),
                )
                .child(panel(c, data, focus, set_focus))
        })
        .into_element()
    }
}

fn node(
    c: ChatcnHandle,
    entity: gui::component::Row<GraphEntity, String>,
    at: impl Fn(&str) -> Option<(f32, f32)> + Copy + 'static,
    focus: Computed<Option<String>>,
    lit: Computed<Option<HashSet<String>>>,
    set_focus: impl Fn(Option<String>) + Copy + 'static,
) -> Div {
    let i = Interaction::new();
    let id = entity.key();
    let (place_id, focus_id, lit_id) = (id.clone(), id.clone(), id.clone());
    let place = move || at(&place_id).unwrap_or_default();
    let place_y = place.clone();
    let focused = move || focus.with(|f| f.as_deref() == Some(focus_id.as_str()));
    let shown = move || lit.with(|lit| lit.as_ref().is_none_or(|lit| lit.contains(&lit_id)));
    let toggle = {
        let focused = focused.clone();
        move || set_focus(if focused() { None } else { Some(id.clone()) })
    };
    let press = toggle.clone();
    let (bg, fg, border) = (focused.clone(), focused.clone(), focused.clone());
    div()
        .named("knowledge-graph-entity")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_pressed(move || Some(focused()))
        .aria_label(move || Some(entity.with_item(|e| format!("{}, {}", e.label, e.kind))))
        .position(Position::Absolute)
        .left(move || place().0)
        .top(move || place_y().1)
        .translate_x(Calc::fraction(-0.5))
        .translate_y(Calc::fraction(-0.5))
        .padding_x(8.0)
        .padding_y(4.0)
        .nowrap(true)
        .radius(move || c.get().radius.xs)
        .border(1.0)
        .border_color(move || if border() { c.get().primary } else { c.get().border })
        .background(move || if bg() { c.get().primary } else { c.get().card })
        .text_color(move || if fg() { c.get().primary_fg } else { c.get().fg })
        .text_size(12.0)
        .font_weight(500)
        .opacity(move || if shown() { 1.0 } else { 0.35 })
        .cursor(Cursor::Pointer)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| toggle())
        .on_key_down(move |ev: &KeyEvent| {
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                press();
                return true;
            }
            false
        })
        .child(text_bound(move || entity.with_item(|e| e.label.clone())).aria_hidden(true))
}

/// One line of the relations panel: the verb, and the other entity as a link.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    key: (usize, String),
    verb: String,
    other: String,
    other_label: String,
}

fn panel(
    c: ChatcnHandle,
    data: Computed<KnowledgeGraphProps>,
    focus: Computed<Option<String>>,
    set_focus: impl Fn(Option<String>) + Copy + 'static,
) -> Div {
    let lines = Computed::new(move || {
        let Some(f) = focus.get() else { return Vec::new() };
        data.with(|p| {
            let label = |id: &str| p.entities.iter().find(|e| e.id == id).map(|e| e.label.clone());
            p.relations
                .iter()
                .enumerate()
                .filter_map(|(i, r)| {
                    if r.from == f {
                        Some(Line {
                            key: (i, r.to.clone()),
                            verb: r.label.clone(),
                            other: r.to.clone(),
                            other_label: label(&r.to)?,
                        })
                    } else if r.to == f {
                        Some(Line {
                            key: (i, r.from.clone()),
                            verb: format!("{} by", r.label),
                            other: r.from.clone(),
                            other_label: label(&r.from)?,
                        })
                    } else {
                        None
                    }
                })
                .collect()
        })
    });
    col(10.0)
        .named("knowledge-graph-panel")
        .role(Role::Status)
        .aria_live(Live::Polite)
        .width(256.0)
        .flex_shrink(0.0)
        .child(dynamic_view(
            move || focus.get().is_some(),
            move |has: &bool| {
                if !*has {
                    return text("Choose an entity to see what it is connected to. Search to light up matches and their neighbors.")
                        .named("knowledge-graph-hint")
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                        .into_element();
                }
                col(10.0)
                    .child(
                        col(2.0)
                            .child(
                                text_bound(move || {
                                    let f = focus.get().unwrap_or_default();
                                    data.with(|p| p.entities.iter().find(|e| e.id == f).map(|e| e.label.clone()))
                                        .unwrap_or_default()
                                })
                                .named("knowledge-graph-focused")
                                .text_size(14.0)
                                .font_weight(600)
                                .text_color(move || c.get().fg),
                            )
                            .child(
                                text_bound(move || {
                                    let f = focus.get().unwrap_or_default();
                                    let kind = data
                                        .with(|p| p.entities.iter().find(|e| e.id == f).map(|e| e.kind.clone()))
                                        .unwrap_or_default();
                                    let n = lines.with(Vec::len);
                                    format!("{kind}, {n} {}", if n == 1 { "relation" } else { "relations" })
                                })
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                            ),
                    )
                    .child(col(0.0).child(each(
                        move || lines.get(),
                        |l| l.key.clone(),
                        move |line| {
                            let i = Interaction::new();
                            let go = move || set_focus(Some(line.with_item(|l| l.other.clone())));
                            row(4.0)
                                .named("knowledge-graph-relation")
                                .padding_y(6.0)
                                .border_bottom(1.0)
                                .border_color(move || c.get().border)
                                .child(
                                    text_bound(move || line.with_item(|l| l.verb.clone()))
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_muted),
                                )
                                .child(
                                    text_bound(move || line.with_item(|l| l.other_label.clone()))
                                        .named("knowledge-graph-link")
                                        .interaction(i)
                                        .role(Role::Link)
                                        .focusable()
                                        .aria_label(move || Some(line.with_item(|l| format!("Focus {}", l.other_label))))
                                        .text_size(13.0)
                                        .underline(true)
                                        .cursor(Cursor::Pointer)
                                        .text_color(move || c.get().fg)
                                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                        .on_click(move |_| go())
                                        .on_key_down(move |ev: &KeyEvent| {
                                            if ev.is(NamedKey::Enter) {
                                                go();
                                                return true;
                                            }
                                            false
                                        }),
                                )
                        },
                    )))
                    .into_element()
            },
        ))
}
