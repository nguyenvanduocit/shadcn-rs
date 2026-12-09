//! The generated app's database as tables and relations with crow's foot ends. Pan and zoom, hover a table to trace
//! its relations, open one for sample rows (a real table), and see what the last prompt added.
//!
//! Tables are laid out in screen space at the zoom (sizes and text scale with it), so a press lands on what is drawn
//! at every zoom.

use std::collections::BTreeMap;

use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, DragPhase, Element, Interaction, Key, NamedKey, Role, Signal, div, text, text_bound,
};
use shadcn::ShimmerExt;

use super::glyphs;
use super::parts::{Latest, Mark, Sketch, announcer, col, glyph, icon_button, row, sketch, text_button};
use crate::observability::parts::fl;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// A table's width at zoom 1.
const W: f32 = 232.0;
/// Its head's height.
const HEAD: f32 = 36.0;
/// A column row's height.
const ROW: f32 = 26.0;
/// Space under the last row.
const FOOT: f32 = 6.0;
/// Space between depth columns.
const GAP_X: f32 = 104.0;
/// Space between tables in a column.
const GAP_Y: f32 = 48.0;
/// The least and most zoom.
const ZOOM: (f32, f32) = (0.25, 2.0);
/// What the canvas keeps clear around the schema when it fits.
const MARGIN: f32 = 32.0;
/// The canvas's share of the height while sample rows are open.
const OPEN_SHARE: f32 = 0.4;

/// What the latest generation did to a table or column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SchemaStatus {
    /// As it was.
    #[default]
    Same,
    /// Added by the latest generation.
    New,
    /// Changed by it.
    Changed,
}

/// A column.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DbColumn {
    /// Its name.
    pub name: String,
    /// Its type (`uuid`, `text`).
    pub ty: String,
    /// Part of the primary key.
    pub pk: bool,
    /// The table and column a foreign key references.
    pub references: Option<(String, String)>,
    /// May hold null (written `text?`).
    pub nullable: bool,
    /// New or changed.
    pub status: SchemaStatus,
}

impl DbColumn {
    /// A column `name` of `ty`.
    #[must_use]
    pub fn new(name: impl Into<String>, ty: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ty: ty.into(),
            ..Self::default()
        }
    }

    /// Part of the primary key.
    #[must_use]
    pub const fn pk(mut self) -> Self {
        self.pk = true;
        self
    }

    /// A foreign key to `table`.`column`.
    #[must_use]
    pub fn references(mut self, table: impl Into<String>, column: impl Into<String>) -> Self {
        self.references = Some((table.into(), column.into()));
        self
    }

    /// May hold null.
    #[must_use]
    pub const fn nullable(mut self) -> Self {
        self.nullable = true;
        self
    }

    /// New or changed.
    #[must_use]
    pub const fn status(mut self, status: SchemaStatus) -> Self {
        self.status = status;
        self
    }

    /// What a reader hears: `session_id, uuid, references sessions.id`.
    #[must_use]
    pub fn words(&self) -> String {
        let mut s = format!("{}, {}", self.name, self.ty);
        if self.nullable {
            s.push_str(", nullable");
        }
        if self.pk {
            s.push_str(", primary key");
        }
        if let Some((t, c)) = &self.references {
            s.push_str(&format!(", references {t}.{c}"));
        }
        match self.status {
            SchemaStatus::New => s.push_str(", new"),
            SchemaStatus::Changed => s.push_str(", changed"),
            SchemaStatus::Same => {}
        }
        s
    }
}

/// A table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DbTable {
    /// Its name.
    pub name: String,
    /// Its columns.
    pub columns: Vec<DbColumn>,
    /// Sample rows, a cell per column.
    pub rows: Vec<Vec<String>>,
    /// How many rows it holds, when known.
    pub row_count: Option<u64>,
    /// Where it sits at zoom 1; laid out by relation depth when none.
    pub position: Option<(f32, f32)>,
    /// New or changed.
    pub status: SchemaStatus,
}

impl DbTable {
    /// A table `name` of `columns`.
    #[must_use]
    pub fn new(name: impl Into<String>, columns: Vec<DbColumn>) -> Self {
        Self {
            name: name.into(),
            columns,
            ..Self::default()
        }
    }

    /// Its sample rows.
    #[must_use]
    pub fn rows(mut self, rows: Vec<Vec<String>>) -> Self {
        self.rows = rows;
        self
    }

    /// How many rows it holds.
    #[must_use]
    pub const fn row_count(mut self, n: u64) -> Self {
        self.row_count = Some(n);
        self
    }

    /// Where it sits.
    #[must_use]
    pub const fn at(mut self, x: f32, y: f32) -> Self {
        self.position = Some((x, y));
        self
    }

    /// New or changed.
    #[must_use]
    pub const fn status(mut self, status: SchemaStatus) -> Self {
        self.status = status;
        self
    }
}

/// A foreign key between two tables that are both in the schema.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Relation {
    /// The table holding the key (the many end).
    pub from_table: String,
    /// Its column.
    pub from_column: String,
    /// The referenced table (the one end).
    pub to_table: String,
    /// The referenced column.
    pub to_column: String,
}

/// The relations between tables in `tables`; a key to a table not in it draws nothing.
#[must_use]
pub fn relations(tables: &[DbTable]) -> Vec<Relation> {
    tables
        .iter()
        .flat_map(|t| {
            t.columns.iter().filter_map(move |c| {
                let (to_table, to_column) = c.references.clone()?;
                tables.iter().any(|x| x.name == to_table).then(|| Relation {
                    from_table: t.name.clone(),
                    from_column: c.name.clone(),
                    to_table,
                    to_column,
                })
            })
        })
        .collect()
}

/// A table's height at zoom 1 with at most `max_columns` rows shown.
#[must_use]
pub fn table_height(table: &DbTable, max_columns: usize) -> f32 {
    let shown = table.columns.len().min(max_columns);
    let more = usize::from(table.columns.len() > max_columns);
    HEAD + fl(shown.saturating_add(more)) * ROW + FOOT
}

/// Where each table sits at zoom 1: its own position, or a column by relation depth (a table referencing none at
/// depth 0, else one past the deepest table it references; a cycle counts as depth 0), stacked in the given order.
#[must_use]
pub fn layout_tables(tables: &[DbTable], max_columns: usize) -> Vec<(String, f32, f32)> {
    fn depth<'a>(
        t: &'a DbTable,
        tables: &'a [DbTable],
        memo: &mut BTreeMap<&'a str, usize>,
        on: &mut Vec<&'a str>,
    ) -> usize {
        if let Some(d) = memo.get(t.name.as_str()) {
            return *d;
        }
        if on.contains(&t.name.as_str()) {
            return 0;
        }
        on.push(&t.name);
        let mut d = 0;
        for (to, _) in t.columns.iter().filter_map(|c| c.references.as_ref()) {
            if *to == t.name {
                continue;
            }
            if let Some(next) = tables.iter().find(|x| x.name == *to) {
                d = d.max(depth(next, tables, memo, on).saturating_add(1));
            }
        }
        on.pop();
        memo.insert(&t.name, d);
        d
    }
    let mut memo = BTreeMap::new();
    let mut stack: BTreeMap<usize, f32> = BTreeMap::new();
    tables
        .iter()
        .map(|t| {
            if let Some((x, y)) = t.position {
                return (t.name.clone(), x, y);
            }
            let d = depth(t, tables, &mut memo, &mut Vec::new());
            let y = stack.entry(d).or_insert(0.0);
            let at = (t.name.clone(), fl(d) * (W + GAP_X), *y);
            *y += table_height(t, max_columns) + GAP_Y;
            at
        })
        .collect()
}

/// `3417` as `3,417`.
fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (k, ch) in s.chars().enumerate() {
        if k > 0 && s.len().saturating_sub(k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn rows_words(n: u64) -> String {
    if n == 1 {
        "1 row".to_owned()
    } else {
        format!("{} rows", grouped(n))
    }
}

/// The diagram's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DbSchemaDiagramProps {
    /// The tables.
    pub tables: Vec<DbTable>,
    /// The open table's sample rows are on their way.
    pub rows_loading: bool,
    /// Columns shown before "n more columns". Default 8.
    pub max_columns: usize,
    /// Its height. Default 520.
    pub height: f32,
    /// The schema is being read.
    pub loading: bool,
    /// It could not be read.
    pub error: Option<String>,
    /// What an empty schema says.
    pub empty_state: String,
    /// Hears Retry.
    pub on_retry: Option<Callback<()>>,
}

impl Default for DbSchemaDiagramProps {
    fn default() -> Self {
        Self {
            tables: Vec::new(),
            rows_loading: false,
            max_columns: 8,
            height: 520.0,
            loading: false,
            error: None,
            empty_state: "No tables yet. Ask the agent to add a database and the schema shows here.".to_owned(),
            on_retry: None,
        }
    }
}

impl DbSchemaDiagramProps {
    setters!(
        tables: Vec<DbTable>,
        rows_loading: bool,
        max_columns: usize,
        height: f32,
        loading: bool,
        error: Option<String>,
        empty_state: String
    );

    /// Hear Retry.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// A builder for the diagram.
#[must_use]
pub struct DbSchemaDiagram {
    props: Value<DbSchemaDiagramProps>,
    selected: Bind<Option<String>>,
}

/// The database schema diagram.
pub fn db_schema_diagram<M>(props: impl IntoValue<DbSchemaDiagramProps, M>) -> DbSchemaDiagram {
    DbSchemaDiagram {
        props: props.into_value(),
        selected: Bind::default().with_default(None),
    }
}

impl DbSchemaDiagram {
    bind_setters!(selected: Option<String>, selected_model, selected, default_selected, on_selected_change);
}

/// A table placed at zoom 1.
#[derive(Clone, Debug, PartialEq)]
struct Placed {
    name: String,
    x: f32,
    y: f32,
    h: f32,
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<DbSchemaDiagramProps>,
    placed: Computed<Vec<Placed>>,
    open: Computed<Option<String>>,
    selected: gui::component::once::UseModel<Option<String>>,
    hovered: Signal<Option<String>>,
    zoom: Signal<f32>,
    pan: Signal<(f32, f32)>,
    /// The canvas's width as layout last measured it; none before the first layout.
    seen: Signal<Option<f32>>,
    said: Signal<Option<String>>,
}

impl Cx {
    fn table(self, name: &str) -> Option<DbTable> {
        self.data.with(|p| p.tables.iter().find(|t| t.name == name).cloned())
    }

    fn canvas_height(self) -> f32 {
        let h = self.data.with(|p| p.height);
        if self.open.with(Option::is_some) {
            (h * OPEN_SHARE).round()
        } else {
            h
        }
    }

    fn view(self) -> (f32, f32) {
        let h = self.canvas_height();
        (self.seen.get().unwrap_or(0.0), h)
    }

    /// Zoom and pan so the whole schema shows, at most at zoom 1.
    fn fit(self) {
        let (vw, vh) = gui::untrack(|| self.view());
        let placed = gui::untrack(|| self.placed.get());
        let Some(first) = placed.first() else { return };
        let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x + W, first.y + first.h);
        for p in &placed {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x + W);
            y1 = y1.max(p.y + p.h);
        }
        let (bw, bh) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
        let zh = (vh - 2.0 * MARGIN) / bh;
        let z = if vw > 0.0 { zh.min((vw - 2.0 * MARGIN) / bw) } else { zh };
        let z = (z.min(1.0) * 100.0).floor() / 100.0;
        let z = z.clamp(ZOOM.0, ZOOM.1);
        let px = if vw > 0.0 { (vw - bw * z) / 2.0 } else { MARGIN };
        self.zoom.set(z);
        self.pan.set((px - x0 * z, (vh - bh * z) / 2.0 - y0 * z));
    }

    /// Zoom by `factor` about the canvas's centre.
    fn zoom_by(self, factor: f32) {
        let z = self.zoom.get_untracked();
        let nz = ((z * factor * 100.0).round() / 100.0).clamp(ZOOM.0, ZOOM.1);
        let (vw, vh) = gui::untrack(|| self.view());
        let (cx, cy) = (vw / 2.0, vh / 2.0);
        let (px, py) = self.pan.get_untracked();
        let k = nz / z;
        self.zoom.set(nz);
        self.pan.set((cx - (cx - px) * k, cy - (cy - py) * k));
        self.said.set(Some(format!("Zoom {}%", (nz * 100.0).round())));
    }

    fn toggle(self, name: &str) {
        let now = self.open.get_untracked();
        if now.as_deref() == Some(name) {
            self.selected.set(None);
            self.said.set(Some(format!("Closed {name}")));
        } else {
            self.selected.set(Some(name.to_owned()));
            let rows = gui::untrack(|| self.table(name)).and_then(|t| t.row_count);
            self.said.set(Some(match rows {
                Some(n) => format!("{name}, {}", rows_words(n)),
                None => name.to_owned(),
            }));
        }
    }

    /// Whether `name` stays lit while a table is hovered: it is that table or a relation joins them.
    fn lit(self, name: &str) -> bool {
        let Some(h) = self.hovered.get() else { return true };
        if h == name {
            return true;
        }
        self.data.with(|p| {
            relations(&p.tables)
                .iter()
                .any(|r| (r.from_table == h && r.to_table == name) || (r.to_table == h && r.from_table == name))
        })
    }
}

impl IntoElement for DbSchemaDiagram {
    fn into_element(self) -> Element {
        let Self { props, selected } = self;
        component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let selected = use_model(selected);
            let placed = Computed::new(move || {
                data.with(|p| {
                    layout_tables(&p.tables, p.max_columns)
                        .into_iter()
                        .map(|(name, x, y)| {
                            let h = p
                                .tables
                                .iter()
                                .find(|t| t.name == name)
                                .map_or(0.0, |t| table_height(t, p.max_columns));
                            Placed { name, x, y, h }
                        })
                        .collect::<Vec<_>>()
                })
            });
            // A selection whose table left the schema reads as none.
            let open = Computed::new(move || {
                selected
                    .get()
                    .flatten()
                    .filter(|n| data.with(|p| p.tables.iter().any(|t| t.name == *n)))
            });
            let cx = Cx {
                c,
                data,
                placed,
                open,
                selected,
                hovered: Signal::new(None),
                zoom: Signal::new(1.0),
                pan: Signal::new((MARGIN, MARGIN)),
                seen: Signal::new(None),
                said: Signal::new(None),
            };
            cx.fit();
            // Fit again when the canvas's size or the set of tables changes; a zoom of the user's is kept otherwise.
            let _refit = gui::watch(
                move || {
                    (
                        cx.view(),
                        placed.with(|p| p.iter().map(|x| x.name.clone()).collect::<Vec<_>>()),
                    )
                },
                move |_: &((f32, f32), Vec<String>), _| cx.fit(),
            );
            let state = Computed::new(move || {
                if data.with(|p| p.loading) {
                    0_u8
                } else if data.with(|p| p.error.is_some()) {
                    1
                } else if data.with(|p| p.tables.is_empty()) {
                    2
                } else {
                    3
                }
            });
            col(0.0)
                .named("db-schema-diagram")
                .role(Role::Group)
                .aria_label("Database schema")
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Escape) && open.get_untracked().is_some() {
                        cx.selected.set(None);
                        cx.said.set(Some("Rows closed".to_owned()));
                        return true;
                    }
                    false
                })
                .child(dynamic_view(
                    move || state.get(),
                    move |s: &u8| match s {
                        0 => div()
                            .named("db-schema-diagram-loading")
                            .role(Role::Status)
                            .aria_label("Reading schema")
                            .height(move || data.with(|p| p.height))
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .text_color(move || c.get().fg_muted)
                            .child(text("Reading schema").shimmer(motion::shimmer())),
                        1 => col(12.0)
                            .named("db-schema-diagram-error")
                            .role(Role::Alert)
                            .height(move || data.with(|p| p.height))
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .padding(24.0)
                            .child(
                                row(8.0)
                                    .align_items(Align::Start)
                                    .max_width(420.0)
                                    .child(
                                        glyph(gui::Icon::CircleAlert, 14.0).text_color(move || c.get().status.red.fg),
                                    )
                                    .child(text_bound(move || data.with(|p| p.error.clone()).unwrap_or_default())),
                            )
                            .child(text_button(
                                c,
                                "db-schema-diagram-retry",
                                || "Retry".to_owned(),
                                None,
                                false,
                                move || {
                                    if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                        cb.call(());
                                    }
                                },
                            )),
                        2 => col(10.0)
                            .named("db-schema-diagram-empty")
                            .height(move || data.with(|p| p.height))
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .padding(24.0)
                            .text_color(move || c.get().fg_muted)
                            .child(glyph(glyphs::database(), 18.0))
                            .child(
                                text_bound(move || data.with(|p| p.empty_state.clone()))
                                    .max_width(280.0)
                                    .text_align(gui::TextAlign::Center),
                            ),
                        _ => col(0.0)
                            .child(canvas(cx))
                            .child(show(move || open.with(Option::is_some), move || rows_panel(cx))),
                    },
                ))
                .child(announcer("db-schema-diagram-live", move || cx.said.get()))
        })
        .into_element()
    }
}

/// The relations as curves with crow's foot ends, in canvas pixels.
fn relation_marks(cx: Cx) -> Sketch {
    let t = cx.c.get();
    let z = cx.zoom.get();
    let (px, py) = cx.pan.get();
    let hovered = cx.hovered.get();
    let placed = cx.placed.get();
    let max = cx.data.with(|p| p.max_columns);
    let mut marks = Vec::new();
    cx.data.with(|p| {
        for r in relations(&p.tables) {
            let (Some(from), Some(to)) = (
                placed.iter().find(|x| x.name == r.from_table),
                placed.iter().find(|x| x.name == r.to_table),
            ) else {
                continue;
            };
            let row_y = |table: &str, column: &str| {
                let k = p
                    .tables
                    .iter()
                    .find(|x| x.name == table)
                    .and_then(|x| x.columns.iter().position(|c| c.name == column))
                    .map_or(-0.5, |k| fl(k.min(max)));
                HEAD + k * ROW + ROW / 2.0
            };
            let fy = py + (from.y + row_y(&r.from_table, &r.from_column)) * z;
            let ty = py + (to.y + row_y(&r.to_table, &r.to_column)) * z;
            // The sides that face each other; one column apart or the same column, both on the left.
            let (fx, fs, tx, ts) = if from.x >= to.x + W {
                (px + from.x * z, -1.0, px + (to.x + W) * z, 1.0)
            } else if from.x + W <= to.x {
                (px + (from.x + W) * z, 1.0, px + to.x * z, -1.0)
            } else {
                (px + from.x * z, -1.0, px + to.x * z, -1.0)
            };
            let lit = hovered.as_ref().is_none_or(|h| *h == r.from_table || *h == r.to_table);
            let color = if lit { t.fg_muted } else { t.fg_subtle.opacity(0.25) };
            let w = 1.0;
            let foot = 9.0 * z;
            let spread = 5.0 * z;
            // Many end: three prongs meeting `foot` out from the table.
            let meet = (fx + fs * foot, fy);
            for dy in [-spread, 0.0, spread] {
                marks.push(Mark::Line {
                    pts: vec![meet, (fx, fy + dy)],
                    color,
                    width: w,
                    dash: None,
                });
            }
            // One end: a bar across the line.
            let bar = tx + ts * 5.0 * z;
            marks.push(Mark::Line {
                pts: vec![(bar, ty - spread), (bar, ty + spread)],
                color,
                width: w,
                dash: None,
            });
            let end = (tx + ts * foot, ty);
            let reach = (40.0 * z).max((meet.0 - end.0).abs() / 2.0);
            marks.push(Mark::Curve {
                from: meet,
                c1: (meet.0 + fs * reach, meet.1),
                c2: (end.0 + ts * reach, end.1),
                to: end,
                color,
                width: w,
                dash: None,
            });
            marks.push(Mark::Line {
                pts: vec![end, (tx, ty)],
                color,
                width: w,
                dash: None,
            });
        }
    });
    Sketch { marks, relative: false }
}

/// A pan in progress: where the press started, the pan then, and whether it has passed the slop.
type Grab = (f32, f32, (f32, f32), bool);

fn canvas(cx: Cx) -> Div {
    let c = cx.c;
    let grab: Signal<Option<Grab>> = Signal::new(None);
    let i = Interaction::new();
    let count = move || {
        cx.data.with(|p| {
            let (t, r) = (p.tables.len(), relations(&p.tables).len());
            format!(
                "{t} {}, {r} {}",
                if t == 1 { "table" } else { "tables" },
                if r == 1 { "relation" } else { "relations" }
            )
        })
    };
    div()
        .named("db-schema-diagram-canvas")
        .interaction(i)
        .role(Role::Group)
        .focusable()
        .aria_label(move || {
            Some(format!(
                "Schema, {}. Arrow keys pan, plus and minus zoom, 0 fits.",
                count()
            ))
        })
        .position(Position::Relative)
        .height(move || cx.canvas_height())
        .overflow(Overflow::Hidden)
        .cursor(Cursor::Grab)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        // Fit needs the canvas's width; a plain wheel is left to scroll the page (zoom is the buttons and keys).
        .on_measured(move |gui::Placed { bounds: b, .. }| {
            if cx.seen.get_untracked() != Some(b.width) {
                cx.seen.set(Some(b.width));
            }
        })
        .on_drag(move |e| match e.phase {
            DragPhase::Start => grab.set(Some((e.x, e.y, cx.pan.get_untracked(), false))),
            DragPhase::Move => {
                let Some((sx, sy, (px, py), claimed)) = grab.get_untracked() else {
                    return;
                };
                let (dx, dy) = (e.x - sx, e.y - sy);
                if !claimed {
                    if dx.hypot(dy) < ::primitives::carousel::CLICK_SLOP {
                        return;
                    }
                    gui::interact::claim_press();
                    grab.set(Some((sx, sy, (px, py), true)));
                }
                cx.pan.set((px + dx, py + dy));
            }
            DragPhase::End | DragPhase::Cancel => grab.set(None),
        })
        .on_key_down(move |ev| {
            let step = if ev.modifiers.shift { 160.0 } else { 40.0 };
            let pan = |dx: f32, dy: f32| {
                let (x, y) = cx.pan.get_untracked();
                cx.pan.set((x + dx, y + dy));
            };
            if ev.is(NamedKey::ArrowLeft) {
                pan(step, 0.0);
            } else if ev.is(NamedKey::ArrowRight) {
                pan(-step, 0.0);
            } else if ev.is(NamedKey::ArrowUp) {
                pan(0.0, step);
            } else if ev.is(NamedKey::ArrowDown) {
                pan(0.0, -step);
            } else if let Key::Character(ch) = &ev.key {
                match ch.as_str() {
                    "+" | "=" => cx.zoom_by(1.2),
                    "-" | "_" => cx.zoom_by(1.0 / 1.2),
                    "0" => {
                        cx.fit();
                        cx.said.set(Some("Fit to view".to_owned()));
                    }
                    _ => return false,
                }
            } else {
                return false;
            }
            true
        })
        .child(sketch(move || relation_marks(cx)))
        .child(each(
            move || cx.placed.with(|p| p.iter().map(|x| x.name.clone()).collect::<Vec<_>>()),
            Clone::clone,
            move |item| table_card(cx, item.key()),
        ))
        .child(
            text_bound(count)
                .named("db-schema-diagram-count")
                .aria_hidden(true)
                .position(Position::Absolute)
                .top(10.0)
                .right(12.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(zoom_bar(cx))
}

fn zoom_bar(cx: Cx) -> Div {
    let c = cx.c;
    row(2.0)
        .named("db-schema-diagram-zoom-bar")
        .position(Position::Absolute)
        .left(12.0)
        .bottom(12.0)
        .padding(3.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || Some(c.get().card))
        .child(icon_button(
            c,
            "db-schema-diagram-zoom-out",
            || "Zoom out".to_owned(),
            gui::Icon::Minus,
            move || {
                cx.zoom_by(1.0 / 1.2);
            },
        ))
        .child(
            text_bound(move || format!("{}%", (cx.zoom.get() * 100.0).round()))
                .named("db-schema-diagram-zoom")
                .width(44.0)
                .text_align(gui::TextAlign::Center)
                .text_size(12.0)
                .tabular_nums(true),
        )
        .child(icon_button(
            c,
            "db-schema-diagram-zoom-in",
            || "Zoom in".to_owned(),
            gui::Icon::Plus,
            move || {
                cx.zoom_by(1.2);
            },
        ))
        .child(
            div()
                .width(1.0)
                .height(16.0)
                .margin_x(2.0)
                .background(move || Some(c.get().border)),
        )
        .child(icon_button(
            c,
            "db-schema-diagram-fit",
            || "Fit to view".to_owned(),
            glyphs::scan(),
            move || {
                cx.fit();
                cx.said.set(Some("Fit to view".to_owned()));
            },
        ))
}

fn table_card(cx: Cx, name: String) -> Div {
    let c = cx.c;
    let i = Interaction::new();
    let me = {
        let name = name.clone();
        Computed::new(move || cx.table(&name).unwrap_or_default())
    };
    let at = {
        let name = name.clone();
        Computed::new(move || {
            cx.placed
                .with(|p| p.iter().find(|x| x.name == name).map_or((0.0, 0.0), |x| (x.x, x.y)))
        })
    };
    let lit = {
        let name = name.clone();
        Computed::new(move || cx.lit(&name))
    };
    let is_open = {
        let name = name.clone();
        Computed::new(move || cx.open.get().as_deref() == Some(name.as_str()))
    };
    let z = move || cx.zoom.get();
    let max = move || cx.data.with(|p| p.max_columns);
    let (n_hover, n_click) = (name.clone(), name);
    let words = move || {
        me.with(|t| {
            let mut s = format!("{} table, {} columns", t.name, t.columns.len());
            if let Some(n) = t.row_count {
                s.push_str(&format!(", {}", rows_words(n)));
            }
            match t.status {
                SchemaStatus::New => s.push_str(", new"),
                SchemaStatus::Changed => s.push_str(", changed"),
                SchemaStatus::Same => {}
            }
            if is_open.get() {
                s.push_str(", rows open");
            }
            s
        })
    };
    let status = move || me.with(|t| t.status);
    col(0.0)
        .named("db-schema-diagram-table")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(move || Some(words()))
        .aria_expanded(move || Some(is_open.get()))
        .position(Position::Absolute)
        .left(move || cx.pan.get().0 + at.get().0 * z())
        .top(move || cx.pan.get().1 + at.get().1 * z())
        .width(move || W * z())
        .radius(move || 6.0 * z())
        .border(1.0)
        .border_color(move || {
            let t = c.get();
            if is_open.get() {
                t.fg
            } else if status() == SchemaStatus::New {
                t.status.green.fg.opacity(0.5)
            } else {
                t.border
            }
        })
        .background(move || {
            let t = c.get();
            Some(if status() == SchemaStatus::New {
                t.status.green.bg
            } else {
                t.bg
            })
        })
        .overflow(Overflow::Hidden)
        .cursor(Cursor::Pointer)
        .opacity(move || if lit.get() { 1.0 } else { 0.35 })
        .transition(Properties::OPACITY)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_hover(move |on| {
            if on {
                cx.hovered.set(Some(n_hover.clone()));
            } else if cx.hovered.get_untracked().as_deref() == Some(n_hover.as_str()) {
                cx.hovered.set(None);
            }
        })
        .on_click(move |_| cx.toggle(&n_click))
        .child(
            row(0.0)
                .height(move || HEAD * z())
                .padding_x(move || 10.0 * z())
                .gap(move || 6.0 * z())
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    glyph(glyphs::database(), 12.0)
                        .scale(z)
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    text_bound(move || me.with(|t| t.name.clone()))
                        .flex_grow(1.0)
                        .font_family(move || c.mono())
                        .font_weight(600)
                        .text_size(move || 12.0 * z()),
                )
                .child(dynamic_view(status, move |s: &SchemaStatus| match s {
                    SchemaStatus::Same => text_bound(move || me.with(|t| t.row_count.map(grouped).unwrap_or_default()))
                        .text_size(move || 11.0 * z())
                        .font_family(move || c.mono())
                        .text_color(move || c.get().fg_subtle),
                    SchemaStatus::New | SchemaStatus::Changed => {
                        let new = *s == SchemaStatus::New;
                        text(if new { "New" } else { "Changed" })
                            .named("db-schema-diagram-badge")
                            .text_size(move || 10.0 * z())
                            .font_weight(500)
                            .padding_x(move || 5.0 * z())
                            .radius(move || 4.0 * z())
                            .background(move || {
                                let t = c.get();
                                Some(if new {
                                    t.status.green.fg.opacity(0.18)
                                } else {
                                    t.status.amber.fg.opacity(0.18)
                                })
                            })
                            .text_color(move || {
                                if new {
                                    c.get().status.green.fg
                                } else {
                                    c.get().status.amber.fg
                                }
                            })
                    }
                })),
        )
        .child(each(
            move || me.with(|t| t.columns.iter().take(max()).map(|x| x.name.clone()).collect::<Vec<_>>()),
            Clone::clone,
            move |col_item| column_row(cx, me, z, col_item.key()),
        ))
        .child(show(
            move || me.with(|t| t.columns.len() > max()),
            move || {
                text_bound(move || {
                    let n = me.with(|t| t.columns.len()).saturating_sub(max());
                    format!("{n} more {}", if n == 1 { "column" } else { "columns" })
                })
                .named("db-schema-diagram-more")
                .height(move || ROW * z())
                .padding_x(move || 10.0 * z())
                .text_size(move || 10.0 * z())
                .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(div().height(move || FOOT * z()))
}

fn column_row(cx: Cx, table: Computed<DbTable>, z: impl Fn() -> f32 + Copy + 'static, name: String) -> Div {
    let c = cx.c;
    let me = Computed::new(move || {
        table
            .with(|t| t.columns.iter().find(|x| x.name == name).cloned())
            .unwrap_or_default()
    });
    let status = move || me.with(|x| x.status);
    row(0.0)
        .named("db-schema-diagram-column")
        .aria_label(move || Some(me.with(DbColumn::words)))
        .height(move || ROW * z())
        .padding_x(move || 10.0 * z())
        .gap(move || 6.0 * z())
        .background(move || match status() {
            SchemaStatus::Changed => Some(c.get().status.amber.fg.opacity(0.14)),
            _ => None,
        })
        .text_size(move || 11.0 * z())
        .font_family(move || c.mono())
        .child(
            div()
                .aria_hidden(true)
                .width(move || 12.0 * z())
                .text_color(move || {
                    if status() == SchemaStatus::New {
                        c.get().status.green.fg
                    } else {
                        c.get().fg_subtle
                    }
                })
                .child(dynamic_view(
                    move || me.with(|x| (x.pk, x.references.is_some(), x.status == SchemaStatus::New)),
                    move |k: &(bool, bool, bool)| match k {
                        (true, _, _) => glyph(glyphs::key(), 10.0).scale(z),
                        (false, true, _) => glyph(glyphs::link(), 10.0).scale(z),
                        (false, false, true) => div().child(text("+")),
                        _ => div(),
                    },
                )),
        )
        .child(
            text_bound(move || me.with(|x| x.name.clone()))
                .flex_grow(1.0)
                .aria_hidden(true),
        )
        .child(
            text_bound(move || me.with(|x| format!("{}{}", x.ty, if x.nullable { "?" } else { "" })))
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle),
        )
}

fn rows_panel(cx: Cx) -> Div {
    let c = cx.c;
    let table = Computed::new(move || cx.open.get().and_then(|n| cx.table(&n)).unwrap_or_default());
    // The body is rebuilt when what it shows changes shape; a table's cells read their text live.
    let shape = Computed::new(move || {
        let loading = cx.data.with(|p| p.rows_loading);
        table.with(|t| (t.name.clone(), loading, t.rows.len(), t.columns.len()))
    });
    col(0.0)
        .named("db-schema-diagram-rows")
        .role(Role::Region)
        .aria_label(move || Some(format!("{} sample rows", table.with(|t| t.name.clone()))))
        .height(move || cx.data.with(|p| p.height) - cx.canvas_height())
        .border_top(1.0)
        .border_color(move || c.get().border)
        .animation(motion::enter(motion::DIALOG))
        .child(
            row(8.0)
                .height(48.0)
                .padding_x(14.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(glyph(glyphs::database(), 14.0).text_color(move || c.get().fg_muted))
                .child(
                    text_bound(move || table.with(|t| t.name.clone()))
                        .font_family(move || c.mono())
                        .font_weight(600),
                )
                .child(
                    text_bound(move || table.with(|t| t.row_count.map(rows_words).unwrap_or_default()))
                        .named("db-schema-diagram-row-count")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .flex_grow(1.0),
                )
                .child(icon_button(
                    c,
                    "db-schema-diagram-close",
                    || "Close rows".to_owned(),
                    gui::Icon::X,
                    move || {
                        cx.selected.set(None);
                        cx.said.set(Some("Rows closed".to_owned()));
                    },
                )),
        )
        .child(dynamic_view(
            move || shape.get(),
            move |(name, loading, rows, _): &(String, bool, usize, usize)| {
                if *loading {
                    div()
                        .named("db-schema-diagram-rows-loading")
                        .role(Role::Status)
                        .aria_label("Reading rows")
                        .flex_grow(1.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .text_color(move || c.get().fg_muted)
                        .child(text("Reading rows").shimmer(motion::shimmer()))
                } else if *rows == 0 {
                    div()
                        .named("db-schema-diagram-rows-empty")
                        .padding(16.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                        .child(text(format!("No rows yet. Rows appear once the app writes to {name}.")))
                } else {
                    rows_table(cx, table)
                }
            },
        ))
}

fn rows_table(cx: Cx, table: Computed<DbTable>) -> Div {
    let c = cx.c;
    let cols = gui::untrack(|| table.with(|t| t.columns.clone()));
    let n = gui::untrack(|| table.with(|t| t.rows.len()));
    let header = row(0.0)
        .role(Role::Row)
        .height(30.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .children(cols.iter().map(|x| {
            text(x.name.clone())
                .role(Role::ColumnHeader)
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(0.0)
                .padding_x(12.0)
                .font_family(move || c.mono())
                .text_size(11.0)
                .font_weight(600)
                .text_color(move || c.get().fg_muted)
        }));
    let k_cols = cols.len();
    col(0.0)
        .named("db-schema-diagram-rows-table")
        .role(Role::Table)
        .aria_label(move || Some(table.with(|t| t.name.clone())))
        .flex_grow(1.0)
        .overflow(Overflow::Hidden)
        .child(header)
        .children((0..n).map(move |r| {
            row(0.0)
                .role(Role::Row)
                .named("db-schema-diagram-row")
                .height(28.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .children((0..k_cols).map(move |k| {
                    text_bound(move || {
                        table.with(|t| t.rows.get(r).and_then(|x| x.get(k)).cloned().unwrap_or_default())
                    })
                    .role(Role::Cell)
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .min_width(0.0)
                    .padding_x(12.0)
                    .font_family(move || c.mono())
                    .text_size(12.0)
                }))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> Vec<DbTable> {
        vec![
            DbTable::new("members", vec![DbColumn::new("id", "uuid").pk()]),
            DbTable::new(
                "bookings",
                vec![
                    DbColumn::new("id", "uuid").pk(),
                    DbColumn::new("member_id", "uuid").references("members", "id"),
                ],
            ),
            DbTable::new(
                "payments",
                vec![
                    DbColumn::new("id", "uuid").pk(),
                    DbColumn::new("booking_id", "uuid").references("bookings", "id"),
                    DbColumn::new("ghost_id", "uuid").references("ghosts", "id"),
                ],
            ),
        ]
    }

    #[test]
    fn lays_out_by_relation_depth() {
        let at = layout_tables(&schema(), 8);
        let x = |n: &str| at.iter().find(|a| a.0 == n).map(|a| a.1);
        assert_eq!(x("members"), Some(0.0));
        assert_eq!(x("bookings"), Some(W + GAP_X));
        assert_eq!(x("payments"), Some(2.0 * (W + GAP_X)));
    }

    #[test]
    fn a_cycle_does_not_loop() {
        let t = vec![
            DbTable::new("a", vec![DbColumn::new("b_id", "uuid").references("b", "id")]),
            DbTable::new("b", vec![DbColumn::new("a_id", "uuid").references("a", "id")]),
        ];
        assert_eq!(layout_tables(&t, 8).len(), 2);
    }

    #[test]
    fn a_key_to_a_missing_table_draws_nothing() {
        assert_eq!(relations(&schema()).len(), 2);
    }

    #[test]
    fn counts_group_thousands() {
        assert_eq!(grouped(3417), "3,417");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(rows_words(1), "1 row");
        assert_eq!(grouped(57), "57");
    }

    #[test]
    fn the_more_row_counts_in_the_height() {
        let t = DbTable::new("t", (0..10).map(|k| DbColumn::new(format!("c{k}"), "text")).collect());
        assert!((table_height(&t, 8) - (HEAD + 9.0 * ROW + FOOT)).abs() < 0.01);
    }
}
