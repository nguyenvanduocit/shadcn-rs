//! Aggregate records into a windowed pivot table with editable placements.

use std::{collections::BTreeMap, rc::Rc};

use gui::component::{each, once};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Computed, DragPhase, Element, Key, NamedKey, Role, Signal, div, text, text_bound};

use super::{DataTableColumn, DataTableKind, DataTableProps, DataTableRow, data_table};
use crate::Json;

/// Divides a measure into a single number at each coordinate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum PivotAggregate {
    /// Count non-null values.
    Count,
    /// Add numeric values.
    #[default]
    Sum,
    /// Mean of numeric values.
    Average,
    /// Smallest numeric value.
    Minimum,
    /// Largest numeric value.
    Maximum,
}

impl PivotAggregate {
    fn label(self) -> &'static str {
        match self {
            Self::Count => "Count",
            Self::Sum => "Sum",
            Self::Average => "Average",
            Self::Minimum => "Minimum",
            Self::Maximum => "Maximum",
        }
    }
    fn next(self) -> Self {
        match self {
            Self::Sum => Self::Average,
            Self::Average => Self::Count,
            Self::Count => Self::Minimum,
            Self::Minimum => Self::Maximum,
            Self::Maximum => Self::Sum,
        }
    }
}

/// Field metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PivotField {
    /// Key on each input record.
    pub id: String,
    /// Display name.
    pub label: String,
    /// True for quantities that default to sum.
    pub numeric: bool,
    /// Format of the result.
    pub format: DataTableKind,
}

impl PivotField {
    /// Describe a dimension.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        let id = id.into();
        Self {
            label: id.clone(),
            id,
            numeric: false,
            format: DataTableKind::Number,
        }
    }
    setters!(label: String, numeric: bool, format: DataTableKind);
}

/// A placed measure and its aggregation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub struct PivotValue {
    /// Input field.
    pub field: String,
    /// Aggregation to apply.
    pub aggregate: PivotAggregate,
}

impl PivotValue {
    /// Use an aggregate for a field.
    #[must_use]
    pub fn new(field: impl Into<String>, aggregate: PivotAggregate) -> Self {
        Self {
            field: field.into(),
            aggregate,
        }
    }
}

/// Active pivot placements in display order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PivotConfig {
    /// Row dimensions.
    pub rows: Vec<String>,
    /// Column dimensions.
    pub columns: Vec<String>,
    /// Values shown for each intersection.
    pub values: Vec<PivotValue>,
}

impl PivotConfig {
    setters!(rows: Vec<String>, columns: Vec<String>, values: Vec<PivotValue>);
}

/// Inputs and presentation settings.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PivotTableProps {
    /// Raw objects used for aggregation.
    pub data: Rc<Vec<Json>>,
    /// The selectable fields.
    pub fields: Vec<PivotField>,
    /// Heading.
    pub title: String,
    /// Tint higher values.
    pub heat: bool,
    /// Maximum body height.
    pub max_height: f32,
    /// Waiting for records.
    pub loading: bool,
    /// Load failure.
    pub error: Option<String>,
}

impl Default for PivotTableProps {
    fn default() -> Self {
        Self {
            data: Rc::default(),
            fields: Vec::new(),
            title: "Pivot table".into(),
            heat: true,
            max_height: 360.0,
            loading: false,
            error: None,
        }
    }
}

impl PivotTableProps {
    setters!(fields: Vec<PivotField>, title: String, heat: bool, max_height: f32, loading: bool, error: Option<String>);
    /// Set the input records.
    #[must_use]
    pub fn data(mut self, records: impl Into<Rc<Vec<Json>>>) -> Self {
        self.data = records.into();
        self
    }
}

#[derive(Default)]
struct Accumulator {
    present: u64,
    /// The distinct values seen, kept only for a dimension placed in Values (it counts distinct values).
    distinct: Option<std::collections::BTreeSet<Cell>>,
    numeric: usize,
    sum: f64,
    min: Option<f64>,
    max: Option<f64>,
}

impl Accumulator {
    /// An accumulator for `field`: a dimension (not numeric) counts distinct values.
    fn for_field(dimension: bool) -> Self {
        Self {
            distinct: dimension.then(Default::default),
            ..Self::default()
        }
    }

    fn add(&mut self, value: Option<&Json>) {
        let Some(value) = value.filter(|v| !v.is_null()) else {
            return;
        };
        self.present = self.present.saturating_add(1);
        if let Some(seen) = &mut self.distinct {
            seen.insert(Cell::of(value));
        }
        let Some(value) = value.as_f64() else { return };
        self.sum += value;
        self.numeric = self.numeric.saturating_add(1);
        self.min = Some(self.min.map_or(value, |old| old.min(value)));
        self.max = Some(self.max.map_or(value, |old| old.max(value)));
    }

    fn result(&self, aggregate: PivotAggregate) -> Json {
        if aggregate == PivotAggregate::Count {
            return match &self.distinct {
                Some(seen) => u64::try_from(seen.len()).unwrap_or(u64::MAX).into(),
                None => self.present.into(),
            };
        }
        if self.numeric == 0 {
            return Json::Null;
        }
        match aggregate {
            PivotAggregate::Count => None,
            PivotAggregate::Sum => Some(self.sum),
            PivotAggregate::Average => Some(self.sum / super::parts::fl(self.numeric)),
            PivotAggregate::Minimum => self.min,
            PivotAggregate::Maximum => self.max,
        }
        .map_or(Json::Null, Json::from)
    }
}

/// One coordinate of a group, typed so groups sort as their values do: numbers by value, then text, then other
/// values (booleans, arrays, objects) by their JSON text, and a missing or null value last.
#[derive(Clone, Debug)]
enum Cell {
    /// Its value, and its text as given (so `9` reads `9`, not `9.0`).
    Number(f64, String),
    Text(String),
    Other(String),
    Null,
}

impl Cell {
    fn of(value: &Json) -> Self {
        match value {
            Json::Null => Self::Null,
            Json::String(s) => Self::Text(s.clone()),
            Json::Number(n) => n
                .as_f64()
                .map_or_else(|| Self::Other(n.to_string()), |v| Self::Number(v, n.to_string())),
            other => Self::Other(other.to_string()),
        }
    }

    fn rank(&self) -> u8 {
        match self {
            Self::Number(..) => 0,
            Self::Text(_) => 1,
            Self::Other(_) => 2,
            Self::Null => 3,
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Number(_, s) | Self::Text(s) | Self::Other(s) => s.clone(),
            Self::Null => "null".to_owned(),
        }
    }
}

impl Ord for Cell {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Self::Number(a, _), Self::Number(b, _)) => a.total_cmp(b),
            (Self::Text(a), Self::Text(b)) | (Self::Other(a), Self::Other(b)) => a.cmp(b),
            _ => self.rank().cmp(&other.rank()),
        }
    }
}

impl PartialOrd for Cell {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Cell {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for Cell {}

fn dimension(record: &Json, fields: &[String]) -> Vec<Cell> {
    fields
        .iter()
        .map(|field| Cell::of(record.get(field).unwrap_or(&Json::Null)))
        .collect()
}

fn label(key: &[Cell]) -> String {
    key.iter().map(Cell::label).collect::<Vec<_>>().join(" / ")
}

/// A row id from its group key, stable while other groups come and go (FNV-1a over the key's typed parts).
fn row_id(key: &[Cell]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    eat(&u64::try_from(key.len()).unwrap_or(u64::MAX).to_le_bytes());
    for cell in key {
        eat(&[cell.rank()]);
        match cell {
            Cell::Number(n, _) => eat(&n.to_bits().to_le_bytes()),
            Cell::Text(s) | Cell::Other(s) => {
                eat(&u64::try_from(s.len()).unwrap_or(u64::MAX).to_le_bytes());
                eat(s.as_bytes());
            }
            Cell::Null => {}
        }
    }
    h
}

type PivotGroup = BTreeMap<(Vec<Cell>, PivotValue), Accumulator>;

/// Build aggregate rows and columns once for a data snapshot and placement.
#[must_use]
pub fn pivot_result(props: &PivotTableProps, config: &PivotConfig) -> DataTableProps {
    let view = DataTableProps::default()
        .title(None)
        .density_toggle(false)
        .plain(true)
        .max_height(props.max_height)
        .loading(props.loading)
        .error(props.error.clone())
        .empty_text("Choose fields to summarize".into());
    if config.values.is_empty() || props.loading || props.error.is_some() {
        return view;
    }
    let keys: BTreeMap<_, _> = props
        .data
        .iter()
        .map(|record| (dimension(record, &config.columns), ()))
        .collect();
    let measures: Vec<_> = keys
        .keys()
        .flat_map(|key| config.values.iter().map(move |value| (key.clone(), value.clone())))
        .collect();
    // A field not described as numeric is a dimension: placed in Values, it counts distinct values.
    let is_dimension = |id: &str| !props.fields.iter().any(|f| f.id == id && f.numeric);
    let mut groups = BTreeMap::<Vec<Cell>, PivotGroup>::new();
    for record in props.data.iter() {
        let row = dimension(record, &config.rows);
        let column = dimension(record, &config.columns);
        for prefix in 0..=row.len() {
            let Some(key) = row.get(..prefix) else { continue };
            let group = groups.entry(key.to_vec()).or_default();
            for value in &config.values {
                group
                    .entry((column.clone(), value.clone()))
                    .or_insert_with(|| Accumulator::for_field(is_dimension(&value.field)))
                    .add(record.get(&value.field));
            }
        }
    }
    let mut columns = vec![DataTableColumn::new(
        "group",
        if config.rows.is_empty() {
            "Group".into()
        } else {
            config.rows.join(" / ")
        },
    )];
    columns.extend(measures.iter().enumerate().map(|(i, (key, value))| {
        let field = props.fields.iter().find(|field| field.id == value.field);
        let prefix = if key.is_empty() {
            String::new()
        } else {
            format!("{} · ", label(key))
        };
        let name = field.map_or(value.field.as_str(), |f| f.label.as_str());
        let kind = if value.aggregate == PivotAggregate::Count {
            DataTableKind::Number
        } else {
            field.map_or(DataTableKind::Number, |f| f.format.clone())
        };
        DataTableColumn::new(i.to_string(), format!("{prefix}{} {name}", value.aggregate.label()))
            .kind(kind)
            .decimals(if value.aggregate == PivotAggregate::Count { 0 } else { 2 })
    }));
    let rows = groups
        .into_iter()
        .map(|(key, group)| {
            let name = if key.is_empty() {
                "Total".into()
            } else if key.len() < config.rows.len() {
                format!("{} subtotal", label(&key))
            } else {
                label(&key)
            };
            let mut record = serde_json::Map::new();
            record.insert("group".into(), name.into());
            for (index, key) in measures.iter().enumerate() {
                let value = group.get(key).map_or(Json::Null, |acc| acc.result(key.1.aggregate));
                record.insert(index.to_string(), value);
            }
            // Keyed by the group, so a selection or kept row state stays on its group as others come and go.
            DataTableRow::new(row_id(&key), Json::Object(record))
        })
        .collect::<Vec<_>>();
    if props.heat {
        for column in &mut columns {
            let max = rows
                .iter()
                .filter_map(|row| column.cell(row).and_then(Json::as_f64))
                .map(f64::abs)
                .fold(0.0, f64::max);
            *column = column.clone().heat_range(max);
        }
    }
    view.columns(columns).rows(rows)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zone {
    Available,
    Rows,
    Columns,
    Values,
}

const ZONES: [Zone; 4] = [Zone::Available, Zone::Rows, Zone::Columns, Zone::Values];

impl Zone {
    fn title(self) -> &'static str {
        match self {
            Self::Available => "Fields",
            Self::Rows => "Rows",
            Self::Columns => "Columns",
            Self::Values => "Values",
        }
    }
}

fn zone(config: &PivotConfig, field: &str) -> Zone {
    if config.rows.iter().any(|id| id == field) {
        Zone::Rows
    } else if config.columns.iter().any(|id| id == field) {
        Zone::Columns
    } else if config.values.iter().any(|value| value.field == field) {
        Zone::Values
    } else {
        Zone::Available
    }
}

/// `field` moved `step` places inside its well (Rows, Columns or Values; Fields keeps the fields' own order).
fn reorder(mut config: PivotConfig, field: &str, step: isize) -> PivotConfig {
    fn shift<T>(list: &mut [T], at: Option<usize>, step: isize) {
        if let Some(i) = at
            && let Some(j) = i.checked_add_signed(step)
            && j < list.len()
        {
            list.swap(i, j);
        }
    }
    let at_row = config.rows.iter().position(|id| id == field);
    shift(&mut config.rows, at_row, step);
    let at_column = config.columns.iter().position(|id| id == field);
    shift(&mut config.columns, at_column, step);
    let at_value = config.values.iter().position(|v| v.field == field);
    shift(&mut config.values, at_value, step);
    config
}

fn place(mut config: PivotConfig, field: &PivotField, target: Zone) -> PivotConfig {
    config.rows.retain(|id| id != &field.id);
    config.columns.retain(|id| id != &field.id);
    config.values.retain(|measure| measure.field != field.id);
    match target {
        Zone::Available => {}
        Zone::Rows => config.rows.push(field.id.clone()),
        Zone::Columns => config.columns.push(field.id.clone()),
        Zone::Values => config.values.push(PivotValue::new(
            field.id.clone(),
            if field.numeric {
                PivotAggregate::Sum
            } else {
                PivotAggregate::Count
            },
        )),
    }
    config
}

/// A pivot editor and result.
#[must_use]
pub struct PivotTable {
    props: gui::value::Value<PivotTableProps>,
    value: Bind<PivotConfig>,
    retry: Option<gui::Callback<()>>,
}

/// Build the pivot control.
pub fn pivot_table<M>(props: impl IntoValue<PivotTableProps, M>) -> PivotTable {
    PivotTable {
        props: props.into_value(),
        value: Bind::default(),
        retry: None,
    }
}

impl PivotTable {
    /// Bind placement state.
    pub fn value(mut self, model: impl Into<gui::Model<PivotConfig>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }
    /// Set initial field placements.
    pub fn default_value(mut self, value: PivotConfig) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Hear placement and aggregation changes.
    pub fn on_value_change(mut self, f: impl Fn(PivotConfig) + 'static) -> Self {
        self.value = self.value.on_change(f);
        self
    }
    /// Request fresh data.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.retry = Some(gui::Callback::new(move |()| f()));
        self
    }
}

impl IntoElement for PivotTable {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let config = once::use_model(self.value.clone());
            let result =
                Computed::new(move || data.with(|props| pivot_result(props, &config.get().unwrap_or_default())));
            let grabbed = Signal::new(None::<String>);
            // Where the held field's placements were when it was picked up, for Escape.
            let origin = Signal::new(None::<PivotConfig>);
            let grab_focus = gui::FocusHandle::new();
            let grabbed_node = gui::NodeRef::new();
            let targets = ZONES.map(|zone| (zone, Signal::new(gui::Bounds::default())));
            let retry = self.retry;
            div()
                .named("pivot-table")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .role(Role::Group)
                        .aria_label("Pivot field placements")
                        .track_focus(grab_focus)
                        .tab_stop(false)
                        .active_descendant(move || grabbed.with(|id| id.as_ref().map(|_| grabbed_node)))
                        .on_key_down(move |event| {
                            let Some(id) = grabbed.get_untracked() else {
                                return false;
                            };
                            let current = config.get_untracked().unwrap_or_default();
                            match event.key {
                                // Space or Enter drops it where it is.
                                Key::Named(NamedKey::Space | NamedKey::Enter) => {
                                    grabbed.set(None);
                                    origin.set(None);
                                }
                                // Escape puts it back where it was picked up.
                                Key::Named(NamedKey::Escape) => {
                                    if let Some(start) = origin.get_untracked()
                                        && start != current
                                    {
                                        config.set(start);
                                    }
                                    grabbed.set(None);
                                    origin.set(None);
                                }
                                // Up and Down move it to the previous or next well.
                                Key::Named(k @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) => {
                                    let step = if k == NamedKey::ArrowUp { -1 } else { 1 };
                                    let from = zone(&current, &id);
                                    let index = ZONES.iter().position(|zone| *zone == from).unwrap_or_default();
                                    if let Some(&next) = index.checked_add_signed(step).and_then(|i| ZONES.get(i))
                                        && next != from
                                        && let Some(field) = data
                                            .with_untracked(|p| p.fields.iter().find(|field| field.id == id).cloned())
                                    {
                                        config.set(place(current, &field, next));
                                    }
                                }
                                // Left and Right reorder it inside its well.
                                Key::Named(k @ (NamedKey::ArrowLeft | NamedKey::ArrowRight)) => {
                                    let step = if k == NamedKey::ArrowLeft { -1 } else { 1 };
                                    let next = reorder(current.clone(), &id, step);
                                    if next != current {
                                        config.set(next);
                                    }
                                }
                                _ => return false,
                            }
                            true
                        })
                        .children(targets.map(|(target, bounds)| {
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(4.0)
                                .min_width(92.0)
                                .on_measured(move |gui::Placed { bounds: b, .. }| bounds.set(*b))
                                .child(text(target.title()).font_weight(600))
                                .child(each(
                                    move || {
                                        let cfg = config.get().unwrap_or_default();
                                        data.with(|p| {
                                            p.fields
                                                .iter()
                                                .filter(|f| zone(&cfg, &f.id) == target)
                                                .cloned()
                                                .collect()
                                        })
                                    },
                                    |field| field.id.clone(),
                                    move |row| {
                                        let id = move || row.key();
                                        div()
                                            .named("pivot-table-field")
                                            .role(Role::Button)
                                            .focusable()
                                            .node_ref(move || {
                                                grabbed.with(|grab| {
                                                    grab.as_ref().filter(|key| *key == &id()).map(|_| grabbed_node)
                                                })
                                            })
                                            .padding(6.0)
                                            .aria_label(move || {
                                                Some(row.with_item(|field| {
                                                    format!("{} in {}", field.label, target.title())
                                                }))
                                            })
                                            .child(text_bound(move || row.with_item(|field| field.label.clone())))
                                            // A value field's aggregate changes from its own control, so Space and
                                            // Enter on the field stay pick up and drop.
                                            .children((target == Zone::Values).then(|| {
                                                let aggregate = move || {
                                                    config
                                                        .with(|c| {
                                                            c.values
                                                                .iter()
                                                                .find(|v| v.field == id())
                                                                .map_or(PivotAggregate::Sum, |v| v.aggregate)
                                                        })
                                                        .unwrap_or_default()
                                                };
                                                let cycle = move || {
                                                    let mut value = config.get_untracked().unwrap_or_default();
                                                    if let Some(measure) =
                                                        value.values.iter_mut().find(|value| value.field == id())
                                                    {
                                                        measure.aggregate = measure.aggregate.next();
                                                        config.set(value);
                                                    }
                                                };
                                                div()
                                                    .named("pivot-table-aggregate")
                                                    .role(Role::Button)
                                                    .focusable()
                                                    .padding_x(4.0)
                                                    .aria_label(move || {
                                                        Some(format!(
                                                            "{} of {}, change the aggregate",
                                                            aggregate().label(),
                                                            row.with_item(|field| field.label.clone())
                                                        ))
                                                    })
                                                    .child(text_bound(move || aggregate().label().to_owned()))
                                                    .on_click(move |_| cycle())
                                                    .on_key_down(move |e| match e.key {
                                                        Key::Named(NamedKey::Space | NamedKey::Enter) => {
                                                            cycle();
                                                            true
                                                        }
                                                        _ => false,
                                                    })
                                            }))
                                            .on_key_down(move |e| {
                                                match e.key {
                                                    // Space or Enter picks it up.
                                                    Key::Named(NamedKey::Space | NamedKey::Enter) => {
                                                        origin.set(config.get_untracked());
                                                        grabbed.set(Some(id()));
                                                        grab_focus.focus();
                                                    }
                                                    // Delete on a placed field returns it to Fields.
                                                    Key::Named(NamedKey::Delete) if target != Zone::Available => {
                                                        config.set(place(
                                                            config.get_untracked().unwrap_or_default(),
                                                            &row.item_untracked(),
                                                            Zone::Available,
                                                        ));
                                                    }
                                                    _ => return false,
                                                }
                                                true
                                            })
                                            .on_drag(move |event| {
                                                if event.phase != DragPhase::End {
                                                    return;
                                                }
                                                if let Some((next, _)) = targets.iter().find(|(_, bounds)| {
                                                    let b = bounds.get_untracked();
                                                    event.x >= b.x
                                                        && event.x <= b.x + b.width
                                                        && event.y >= b.y
                                                        && event.y <= b.y + b.height
                                                }) && *next != target
                                                {
                                                    config.set(place(
                                                        config.get_untracked().unwrap_or_default(),
                                                        &row.item_untracked(),
                                                        *next,
                                                    ));
                                                }
                                            })
                                    },
                                ))
                        })),
                )
                .child(
                    text_bound(move || {
                        grabbed.with(|id| {
                            id.as_ref().map_or_else(String::new, |id| {
                                format!(
                                    "Moving {id} · Up and Down change the well, Left and Right reorder, Escape puts \
                                         it back"
                                )
                            })
                        })
                    })
                    .role(Role::Status),
                )
                .child(data_table(move || result.get()).on_retry(move || {
                    if let Some(retry) = &retry {
                        let _called = retry.call(());
                    }
                }))
        })
        .into_element()
    }
}
