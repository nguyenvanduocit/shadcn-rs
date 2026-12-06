//! Schema builder: a JSON Schema for structured output built from named fields, lists, nested objects and allowed
//! values, with a live example, the schema itself, and a check for real responses.
//!
//! Strict mode (on by default) follows the structured output rules most providers use: every property is listed as
//! required, objects are closed with `additionalProperties: false`, and optional fields accept `null` instead. The
//! example guesses believable values from field names. Check output parses a pasted response and lists every problem
//! by path, keys the schema does not have included, in a polite live region. [`to_json_schema`], [`example_for`]
//! and [`validate_output`] work on their own.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, NamedKey, Role, Signal, TextField, div, icon, text, text_bound};
use serde_json::{Map, Value as Json, json};
use shadcn::{ButtonSize, ButtonVariant, FormControl, button, native_select, native_select_option};

use crate::data::parts::now;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A field's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SchemaFieldType {
    /// Text.
    #[default]
    String,
    /// Any number.
    Number,
    /// A whole number.
    Integer,
    /// True or false.
    Boolean,
    /// One of a list of strings.
    Enum,
    /// Named fields inside.
    Object,
    /// A list of `items`.
    Array,
}

impl SchemaFieldType {
    const ALL: [Self; 7] = [
        Self::String,
        Self::Number,
        Self::Integer,
        Self::Boolean,
        Self::Enum,
        Self::Object,
        Self::Array,
    ];
    const ITEMS: [Self; 5] = [Self::String, Self::Number, Self::Integer, Self::Boolean, Self::Object];

    const fn key(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::Enum => "enum",
            Self::Object => "object",
            Self::Array => "list",
        }
    }

    fn from_key(k: &str) -> Self {
        Self::ALL.into_iter().find(|t| t.key() == k).unwrap_or_default()
    }
}

/// One field.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SchemaField {
    /// Stable id.
    pub id: String,
    /// Its key.
    pub name: String,
    /// Its type.
    pub ty: SchemaFieldType,
    /// What it holds, for the model.
    pub description: Option<String>,
    /// Must be present (in strict mode an optional field accepts `null`).
    pub required: bool,
    /// Allowed values of an enum.
    pub options: Vec<String>,
    /// Fields of an object, or of a list's objects.
    pub fields: Vec<SchemaField>,
    /// What a list holds.
    pub items: SchemaFieldType,
    /// A value the example uses instead of a guess.
    pub example: Option<String>,
}

impl SchemaField {
    /// Field `name` of type `ty` under `id`, required.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, ty: SchemaFieldType) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ty,
            required: true,
            ..Self::default()
        }
    }
    setters!(
        description: Option<String>,
        required: bool,
        options: Vec<String>,
        fields: Vec<SchemaField>,
        items: SchemaFieldType,
        example: Option<String>,
    );
}

fn object_schema(fields: &[SchemaField], strict: bool) -> Json {
    let mut props = Map::new();
    for f in fields {
        props.insert(f.name.clone(), field_schema(f, strict));
    }
    let required: Vec<Json> = fields
        .iter()
        .filter(|f| strict || f.required)
        .map(|f| Json::String(f.name.clone()))
        .collect();
    let mut o = Map::new();
    o.insert("type".into(), json!("object"));
    o.insert("properties".into(), Json::Object(props));
    o.insert("required".into(), Json::Array(required));
    if strict {
        o.insert("additionalProperties".into(), json!(false));
    }
    Json::Object(o)
}

fn type_schema(ty: SchemaFieldType, f: &SchemaField, strict: bool) -> Json {
    match ty {
        SchemaFieldType::Object => object_schema(&f.fields, strict),
        SchemaFieldType::Array => json!({ "type": "array", "items": type_schema(f.items, f, strict) }),
        SchemaFieldType::Enum => json!({ "type": "string", "enum": f.options.clone() }),
        SchemaFieldType::String => json!({ "type": "string" }),
        SchemaFieldType::Number => json!({ "type": "number" }),
        SchemaFieldType::Integer => json!({ "type": "integer" }),
        SchemaFieldType::Boolean => json!({ "type": "boolean" }),
    }
}

fn field_schema(f: &SchemaField, strict: bool) -> Json {
    let mut s = type_schema(f.ty, f, strict);
    if let Json::Object(o) = &mut s {
        if let Some(d) = f.description.as_ref().filter(|d| !d.trim().is_empty()) {
            o.insert("description".into(), json!(d.trim()));
        }
        // Strict mode lists every field as required; an optional one accepts null instead.
        if strict && !f.required {
            if let Some(t) = o.get("type").cloned() {
                o.insert("type".into(), json!([t, "null"]));
            }
            if let Some(Json::Array(e)) = o.get_mut("enum") {
                e.push(Json::Null);
            }
        }
    }
    s
}

/// The JSON Schema of `fields` as pretty JSON, titled `title` when it is not empty.
#[must_use]
pub fn to_json_schema(fields: &[SchemaField], strict: bool, title: &str) -> String {
    let mut s = object_schema(fields, strict);
    if let Json::Object(o) = &mut s
        && !title.is_empty()
    {
        let mut titled = Map::new();
        titled.insert("title".into(), json!(title));
        titled.extend(std::mem::take(o));
        *o = titled;
    }
    serde_json::to_string_pretty(&s).unwrap_or_default()
}

fn guess(f: &SchemaField, ty: SchemaFieldType) -> Json {
    let n = f.name.to_ascii_lowercase();
    if let Some(e) = &f.example {
        return match ty {
            SchemaFieldType::Number | SchemaFieldType::Integer => {
                e.parse::<f64>().map_or_else(|_| json!(e), |v| json!(v))
            }
            SchemaFieldType::Boolean => json!(e == "true"),
            _ => json!(e),
        };
    }
    match ty {
        SchemaFieldType::Object => example_object(&f.fields),
        SchemaFieldType::Array => json!([guess(f, f.items)]),
        SchemaFieldType::Enum => f.options.first().map_or(Json::Null, |o| json!(o)),
        SchemaFieldType::Boolean => json!(true),
        SchemaFieldType::Integer => {
            if n.contains("year") {
                json!(2026)
            } else if n.contains("qty") || n.contains("quantity") || n.contains("count") {
                json!(2)
            } else {
                json!(3)
            }
        }
        SchemaFieldType::Number => {
            if n.contains("price") || n.contains("amount") || n.contains("total") {
                json!(42.5)
            } else if n.contains("score") || n.contains("confidence") {
                json!(0.82)
            } else {
                json!(12.5)
            }
        }
        SchemaFieldType::String => json!(if n.contains("email") {
            "ana.silva@example.com"
        } else if n.contains("url") || n.contains("link") {
            "https://example.com/orders/1042"
        } else if n.contains("date") || n.ends_with("_at") || n.ends_with("_on") {
            "2026-12-05"
        } else if n.ends_with("id") {
            "ord_1042"
        } else if n.contains("name") {
            "Ana Silva"
        } else if n.contains("phone") {
            "+351 912 345 678"
        } else if n.contains("reason") || n.contains("summary") || n.contains("note") {
            "The jacket arrived in the wrong size."
        } else {
            "example"
        }),
    }
}

fn example_object(fields: &[SchemaField]) -> Json {
    let mut o = Map::new();
    for f in fields {
        o.insert(f.name.clone(), guess(f, f.ty));
    }
    Json::Object(o)
}

/// A believable example response for `fields`, guessed from their names, as pretty JSON.
#[must_use]
pub fn example_for(fields: &[SchemaField]) -> String {
    serde_json::to_string_pretty(&example_object(fields)).unwrap_or_default()
}

/// A problem in a checked response.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OutputProblem {
    /// Where, such as `$.items[0].qty`.
    pub path: String,
    /// What is wrong.
    pub message: String,
}

fn check_type(f: &SchemaField, ty: SchemaFieldType, v: &Json, path: &str, strict: bool, out: &mut Vec<OutputProblem>) {
    let mut bad = |m: String| {
        out.push(OutputProblem {
            path: path.to_owned(),
            message: m,
        });
    };
    match (ty, v) {
        (SchemaFieldType::String, Json::String(_))
        | (SchemaFieldType::Boolean, Json::Bool(_))
        | (SchemaFieldType::Number, Json::Number(_)) => {}
        (SchemaFieldType::Integer, Json::Number(n)) if n.is_i64() || n.is_u64() => {}
        (SchemaFieldType::Integer, Json::Number(_)) => bad("Expected a whole number.".into()),
        (SchemaFieldType::Enum, Json::String(s)) => {
            if !f.options.contains(s) {
                bad(format!("“{s}” is not allowed. Use one of: {}.", f.options.join(", ")));
            }
        }
        (SchemaFieldType::Object, Json::Object(o)) => check_object(&f.fields, o, path, strict, out),
        (SchemaFieldType::Array, Json::Array(a)) => {
            for (i, item) in a.iter().enumerate() {
                check_type(f, f.items, item, &format!("{path}[{i}]"), strict, out);
            }
        }
        (t, _) => bad(format!(
            "Expected {}.",
            match t {
                SchemaFieldType::String | SchemaFieldType::Enum => "text",
                SchemaFieldType::Number => "a number",
                SchemaFieldType::Integer => "a whole number",
                SchemaFieldType::Boolean => "true or false",
                SchemaFieldType::Object => "an object",
                SchemaFieldType::Array => "a list",
            }
        )),
    }
}

fn check_object(fields: &[SchemaField], o: &Map<String, Json>, path: &str, strict: bool, out: &mut Vec<OutputProblem>) {
    for f in fields {
        let p = format!("{path}.{}", f.name);
        match o.get(&f.name) {
            None if f.required || strict => out.push(OutputProblem {
                path: p,
                message: "Missing.".into(),
            }),
            None => {}
            Some(Json::Null) if !f.required => {}
            Some(v) => check_type(f, f.ty, v, &p, strict, out),
        }
    }
    for k in o.keys() {
        if !fields.iter().any(|f| f.name == *k) {
            out.push(OutputProblem {
                path: format!("{path}.{k}"),
                message: "Not in the schema.".into(),
            });
        }
    }
}

/// Every problem with `output` against `fields`; an empty list means it fits.
#[must_use]
pub fn validate_output(fields: &[SchemaField], strict: bool, output: &str) -> Vec<OutputProblem> {
    let mut out = Vec::new();
    match serde_json::from_str::<Json>(output) {
        Err(e) => out.push(OutputProblem {
            path: "$".into(),
            message: format!("Not valid JSON: {e}."),
        }),
        Ok(Json::Object(o)) => check_object(fields, &o, "$", strict, &mut out),
        Ok(_) => out.push(OutputProblem {
            path: "$".into(),
            message: "Expected an object.".into(),
        }),
    }
    out
}

/// A field problem: its id and how to fix it.
fn field_problems(fields: &[SchemaField], out: &mut Vec<(String, String)>) {
    for f in fields {
        if f.name.trim().is_empty() {
            out.push((f.id.clone(), "Name this field.".into()));
        } else if fields.iter().filter(|g| g.name == f.name).count() > 1 {
            out.push((f.id.clone(), format!("“{}” is used twice here. Rename one.", f.name)));
        }
        if f.ty == SchemaFieldType::Enum && f.options.is_empty() {
            out.push((f.id.clone(), "Add the allowed values, separated by commas.".into()));
        }
        let nested =
            f.ty == SchemaFieldType::Object || (f.ty == SchemaFieldType::Array && f.items == SchemaFieldType::Object);
        if nested && f.fields.is_empty() {
            out.push((f.id.clone(), "Add a field inside.".into()));
        }
        field_problems(&f.fields, out);
    }
}

fn find_mut<'a>(fields: &'a mut [SchemaField], id: &str) -> Option<&'a mut SchemaField> {
    for f in fields.iter_mut() {
        if f.id == id {
            return Some(f);
        }
        if let Some(x) = find_mut(&mut f.fields, id) {
            return Some(x);
        }
    }
    None
}

fn find<'a>(fields: &'a [SchemaField], id: &str) -> Option<&'a SchemaField> {
    fields
        .iter()
        .find_map(|f| if f.id == id { Some(f) } else { find(&f.fields, id) })
}

/// The sibling list holding `id`.
fn siblings_mut<'a>(fields: &'a mut Vec<SchemaField>, id: &str) -> Option<&'a mut Vec<SchemaField>> {
    if fields.iter().any(|f| f.id == id) {
        return Some(fields);
    }
    fields.iter_mut().find_map(|f| siblings_mut(&mut f.fields, id))
}

fn max_id(fields: &[SchemaField]) -> u64 {
    fields
        .iter()
        .map(|f| {
            f.id.strip_prefix("field-")
                .and_then(|n| n.parse().ok())
                .unwrap_or(0)
                .max(max_id(&f.fields))
        })
        .max()
        .unwrap_or(0)
}

/// Which pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SchemaTab {
    /// A believable response.
    #[default]
    Example,
    /// The JSON Schema.
    Schema,
    /// Check a pasted response.
    Check,
}

/// A schema builder's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SchemaBuilderProps {
    /// The fields, controlled.
    pub value: Option<Vec<SchemaField>>,
    /// The first fields when the element keeps them.
    pub default_value: Vec<SchemaField>,
    /// Told each change.
    pub on_value_change: Option<Callback<Vec<SchemaField>>>,
    /// Strict, controlled.
    pub strict: Option<bool>,
    /// Default true.
    pub default_strict: bool,
    /// The pane, controlled.
    pub tab: Option<SchemaTab>,
    /// The first pane.
    pub default_tab: SchemaTab,
    /// Pre-fills Check output.
    pub default_output: String,
    /// The schema's title.
    pub title: String,
    /// Locks the fields.
    pub read_only: bool,
}

impl Default for SchemaBuilderProps {
    fn default() -> Self {
        Self {
            value: None,
            default_value: Vec::new(),
            on_value_change: None,
            strict: None,
            default_strict: true,
            tab: None,
            default_tab: SchemaTab::Example,
            default_output: String::new(),
            title: String::new(),
            read_only: false,
        }
    }
}

impl SchemaBuilderProps {
    /// A builder starting from `fields`.
    #[must_use]
    pub fn new(fields: Vec<SchemaField>) -> Self {
        Self {
            default_value: fields,
            ..Self::default()
        }
    }
    setters!(
        value: Option<Vec<SchemaField>>,
        strict: Option<bool>,
        default_strict: bool,
        tab: Option<SchemaTab>,
        default_tab: SchemaTab,
        default_output: String,
        title: String,
        read_only: bool,
    );

    /// Tell `f` each change.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(Vec<SchemaField>) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }
}

type Edit = Rc<dyn Fn(&dyn Fn(&mut Vec<SchemaField>))>;

/// Shared state a field row reads.
#[derive(Clone)]
struct Ctx {
    c: ChatcnHandle,
    fields: Computed<Vec<SchemaField>>,
    problems: Computed<Vec<(String, String)>>,
    read_only: Computed<bool>,
    edit: Edit,
    next: Signal<u64>,
}

/// A schema builder.
#[must_use]
pub fn schema_builder<M>(props: impl IntoValue<SchemaBuilderProps, M>) -> Element {
    let source: Value<SchemaBuilderProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local = Signal::new(gui::untracked(|| data.with(|p| p.default_value.clone())));
        let fields = Computed::new(move || data.with(|p| p.value.clone()).unwrap_or_else(|| local.get()));
        let local_strict = Signal::new(gui::untracked(|| data.with(|p| p.default_strict)));
        let strict = Computed::new(move || data.with(|p| p.strict).unwrap_or_else(|| local_strict.get()));
        let local_tab = Signal::new(gui::untracked(|| data.with(|p| p.default_tab)));
        let tab = Computed::new(move || data.with(|p| p.tab).unwrap_or_else(|| local_tab.get()));
        let problems = Computed::new(move || {
            let mut v = Vec::new();
            fields.with(|f| field_problems(f, &mut v));
            v
        });
        let s1 = source;
        let edit: Edit = Rc::new(move |f: &dyn Fn(&mut Vec<SchemaField>)| {
            let mut all = fields.get_untracked();
            f(&mut all);
            let p = now(&s1);
            if p.value.is_none() {
                local.set(all.clone());
            }
            if let Some(cb) = p.on_value_change {
                let _ = cb.call(all);
            }
        });
        let next = Signal::new(gui::untracked(|| fields.with(|f| max_id(f))).saturating_add(1));
        let ctx = Ctx {
            c,
            fields,
            problems,
            read_only: Computed::new(move || data.with(|p| p.read_only)),
            edit: edit.clone(),
            next,
        };
        let output = TextField::new(gui::untracked(|| data.with(|p| p.default_output.clone())));
        let typed = Computed::new(move || output.text());
        let check = Computed::new(move || {
            let t = typed.get();
            if t.trim().is_empty() {
                None
            } else {
                Some(fields.with(|f| validate_output(f, strict.get(), &t)))
            }
        });
        let pane = Computed::new(move || match tab.get() {
            SchemaTab::Example => fields.with(|f| example_for(f)),
            SchemaTab::Schema => fields.with(|f| to_json_schema(f, strict.get(), &data.with(|p| p.title.clone()))),
            SchemaTab::Check => String::new(),
        });
        let tab_button = move |label: &'static str, name: &'static str, t: SchemaTab| {
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named(name)
                .child(text(label))
                .on_click(move |_| local_tab.set(t))
                .into_div()
                .aria_pressed(move || Some(tab.get() == t))
                .background(move || {
                    if tab.get() == t {
                        c.get().fill_active
                    } else {
                        gui::Color::TRANSPARENT
                    }
                })
        };
        let add_ctx = ctx.clone();
        div()
            .named("schema-builder")
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(14.0)
            .padding(14.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(
                div()
                    .flex_grow(3.0)
                    .flex_basis(380.0)
                    .min_width(0.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .child(
                        show(
                            move || fields.with(Vec::is_empty),
                            move || {
                                text("No fields yet. Add the first one.")
                                    .named("schema-builder-empty")
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted)
                            },
                        )
                        .or_else(move || field_list(ctx.clone(), None, 0))
                        .into_element(),
                    )
                    .child(show(
                        move || !data.with(|p| p.read_only),
                        move || {
                            let ctx = add_ctx.clone();
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("schema-builder-add")
                                .child(icon(Icon::Plus).aria_hidden(true))
                                .child(text("Add field"))
                                .on_click(move |_| add_field(&ctx, None))
                        },
                    ))
                    .child(
                        text_bound(move || match problems.with(Vec::len) {
                            0 => String::new(),
                            1 => "1 field needs fixing".to_owned(),
                            n => format!("{n} fields need fixing"),
                        })
                        .named("schema-builder-problems")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .text_size(12.0)
                        .text_color(move || c.get().status.amber.fg),
                    ),
            )
            .child(
                div()
                    .flex_grow(2.0)
                    .flex_basis(300.0)
                    .min_width(0.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(2.0)
                            .child(tab_button("Example", "schema-builder-tab-example", SchemaTab::Example))
                            .child(tab_button("Schema", "schema-builder-tab-schema", SchemaTab::Schema))
                            .child(tab_button("Check output", "schema-builder-tab-check", SchemaTab::Check))
                            .child(div().flex_grow(1.0))
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("schema-builder-strict")
                                    .child(text("Strict"))
                                    .on_click(move |_| local_strict.set(!local_strict.get_untracked()))
                                    .into_div()
                                    .aria_pressed(move || Some(strict.get())),
                            ),
                    )
                    .child(
                        show(
                            move || tab.get() == SchemaTab::Check,
                            move || {
                                div()
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .gap(6.0)
                                    .child(
                                        shadcn::textarea()
                                            .field(output)
                                            .named("schema-builder-output")
                                            .placeholder("Paste a response")
                                            .map(move |t| {
                                                t.aria_label("Response to check")
                                                    .min_height(120.0)
                                                    .font_family(move || c.mono())
                                                    .text_size(12.0)
                                            }),
                                    )
                                    .child(
                                        text_bound(move || match check.get() {
                                            None => String::new(),
                                            Some(v) if v.is_empty() => "Fits the schema.".to_owned(),
                                            Some(v) => format!(
                                                "{} {}: {}",
                                                v.len(),
                                                if v.len() == 1 { "problem" } else { "problems" },
                                                v.iter()
                                                    .map(|p| format!("{} {}", p.path, p.message))
                                                    .collect::<Vec<_>>()
                                                    .join(" ")
                                            ),
                                        })
                                        .named("schema-builder-check")
                                        .role(Role::Status)
                                        .aria_live(gui::Live::Polite)
                                        .text_size(12.5)
                                        .text_color(move || {
                                            if check.with(|v| v.as_ref().is_some_and(|v| !v.is_empty())) {
                                                c.get().status.red.fg
                                            } else {
                                                c.get().fg_muted
                                            }
                                        }),
                                    )
                                    .into_element()
                            },
                        )
                        .or_else(move || {
                            div()
                                .named("schema-builder-pane")
                                .role(Role::Region)
                                .aria_label(move || {
                                    Some(
                                        if tab.get() == SchemaTab::Schema {
                                            "JSON Schema"
                                        } else {
                                            "Example response"
                                        }
                                        .to_owned(),
                                    )
                                })
                                .padding(10.0)
                                .radius(move || c.get().radius.md)
                                .background(move || c.get().inset)
                                .max_height(460.0)
                                .overflow_y(Overflow::Scroll)
                                .child(
                                    text_bound(move || pane.get())
                                        .named("schema-builder-json")
                                        .text_size(12.0)
                                        .font_family(move || c.mono())
                                        .text_color(move || c.get().fg),
                                )
                                .into_element()
                        })
                        .into_element(),
                    ),
            )
            .into_element()
    })
    .into_element()
}

fn add_field(ctx: &Ctx, parent: Option<String>) {
    let n = ctx.next.get_untracked();
    ctx.next.set(n.saturating_add(1));
    let id = format!("field-{n}");
    (ctx.edit)(&move |all: &mut Vec<SchemaField>| {
        let new = SchemaField::new(id.clone(), "", SchemaFieldType::String);
        match &parent {
            None => all.push(new),
            Some(p) => {
                if let Some(f) = find_mut(all, p) {
                    f.fields.push(new);
                }
            }
        }
    });
}

fn field_list(ctx: Ctx, parent: Option<String>, depth: usize) -> Div {
    let fields = ctx.fields;
    let p2 = parent.clone();
    div()
        .role(Role::List)
        .aria_label(move || {
            Some(
                p2.as_ref()
                    .map_or_else(|| "Fields".to_owned(), |_| "Fields inside".to_owned()),
            )
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .padding_left(if depth == 0 { 0.0 } else { 18.0 })
        .child(each(
            move || {
                fields.with(|all| match &parent {
                    None => all.iter().map(|f| f.id.clone()).collect::<Vec<_>>(),
                    Some(p) => find(all, p)
                        .map(|f| f.fields.iter().map(|g| g.id.clone()).collect())
                        .unwrap_or_default(),
                })
            },
            Clone::clone,
            move |row| field_row(ctx.clone(), row.key(), depth),
        ))
}

#[expect(
    clippy::too_many_lines,
    reason = "one field row: its controls left to right, its problems, its children"
)]
fn field_row(ctx: Ctx, id: String, depth: usize) -> Div {
    let Ctx {
        c,
        fields,
        problems,
        read_only,
        edit,
        ..
    } = ctx.clone();
    let field = {
        let id = id.clone();
        Computed::new(move || fields.with(|f| find(f, &id).cloned()).unwrap_or_default())
    };
    let label = move || {
        field.with(|f| {
            if f.name.is_empty() {
                "new field".to_owned()
            } else {
                f.name.clone()
            }
        })
    };
    let mine = {
        let id = id.clone();
        Computed::new(move || {
            problems.with(|v| {
                v.iter()
                    .filter(|(k, _)| *k == id)
                    .map(|(_, m)| m.clone())
                    .collect::<Vec<_>>()
            })
        })
    };
    let change = {
        let id = id.clone();
        let edit = edit.clone();
        Rc::new(move |f: Rc<dyn Fn(&mut SchemaField)>| {
            let id = id.clone();
            edit(&move |all: &mut Vec<SchemaField>| {
                if let Some(x) = find_mut(all, &id) {
                    f(x);
                }
            });
        })
    };
    let shift = {
        let id = id.clone();
        let edit = edit.clone();
        Rc::new(move |up: bool| {
            let id = id.clone();
            edit(&move |all: &mut Vec<SchemaField>| {
                if let Some(sib) = siblings_mut(all, &id)
                    && let Some(at) = sib.iter().position(|f| f.id == id)
                {
                    let to = if up {
                        at.checked_sub(1)
                    } else {
                        Some(at.saturating_add(1)).filter(|t| *t < sib.len())
                    };
                    if let Some(to) = to {
                        sib.swap(at, to);
                    }
                }
            });
        })
    };
    let remove = {
        let id = id.clone();
        let edit = edit.clone();
        move || {
            let id = id.clone();
            edit(&move |all: &mut Vec<SchemaField>| {
                if let Some(sib) = siblings_mut(all, &id) {
                    sib.retain(|f| f.id != id);
                }
            });
        }
    };
    let name_field = TextField::new(gui::untracked(|| field.with(|f| f.name.clone())));
    let _ = gui::watch(
        move || field.with(|f| f.name.clone()),
        move |v: &String, _| {
            if name_field.with_value(|t| t != v) {
                name_field.set_text(v.clone());
            }
        },
    );
    let opts_field = TextField::new(gui::untracked(|| field.with(|f| f.options.join(", "))));
    let nested = Computed::new(move || {
        field.with(|f| {
            f.ty == SchemaFieldType::Object || (f.ty == SchemaFieldType::Array && f.items == SchemaFieldType::Object)
        })
    });
    let (c1, c2, c3, c4, c5) = (change.clone(), change.clone(), change.clone(), change.clone(), change);
    let s1 = shift.clone();
    let add_ctx = ctx.clone();
    let child_ctx = ctx;
    let my_id = id.clone();
    div()
        .named("schema-builder-field")
        .role(Role::ListItem)
        .aria_label(move || Some(label()))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .child(
                    shadcn::input()
                        .field(name_field)
                        .named("schema-builder-field-name")
                        .placeholder("name")
                        .read_only(move || read_only.get())
                        .invalid(move || !mine.with(Vec::is_empty))
                        .on_change(move |v: String| c1(Rc::new(move |f: &mut SchemaField| f.name = v.clone())))
                        .map(move |t| {
                            let s1 = s1.clone();
                            t.aria_label(move || Some(format!("Name of {}", label())))
                                .width(150.0)
                                .on_key_down(move |ev| {
                                    if ev.modifiers.alt && (ev.is(NamedKey::ArrowUp) || ev.is(NamedKey::ArrowDown)) {
                                        s1(ev.is(NamedKey::ArrowUp));
                                        true
                                    } else {
                                        false
                                    }
                                })
                        }),
                )
                .child(
                    native_select(|| {
                        SchemaFieldType::ALL
                            .iter()
                            .map(|t| native_select_option(t.key(), t.key()))
                            .collect::<Vec<_>>()
                    })
                    .value(move || field.with(|f| f.ty.key().to_owned()))
                    .disabled(move || read_only.get())
                    .on_change(move |v: String| {
                        let t = SchemaFieldType::from_key(&v);
                        c2(Rc::new(move |f: &mut SchemaField| f.ty = t));
                    })
                    .class(move |d, chevron| {
                        (
                            d.named("schema-builder-field-type")
                                .aria_label(move || Some(format!("Type of {}", label())))
                                .width(100.0),
                            chevron,
                        )
                    }),
                )
                .child(show(
                    move || field.with(|f| f.ty == SchemaFieldType::Array),
                    move || {
                        let c3 = c3.clone();
                        native_select(|| {
                            SchemaFieldType::ITEMS
                                .iter()
                                .map(|t| native_select_option(t.key(), &format!("of {}", t.key())))
                                .collect::<Vec<_>>()
                        })
                        .value(move || field.with(|f| f.items.key().to_owned()))
                        .disabled(move || read_only.get())
                        .on_change(move |v: String| {
                            let t = SchemaFieldType::from_key(&v);
                            c3(Rc::new(move |f: &mut SchemaField| f.items = t));
                        })
                        .class(move |d, chevron| {
                            (
                                d.named("schema-builder-field-items")
                                    .aria_label(move || Some(format!("Items of {}", label())))
                                    .width(110.0),
                                chevron,
                            )
                        })
                    },
                ))
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("schema-builder-field-required")
                        .child(text("Required"))
                        .on_click(move |_| {
                            if !read_only.get_untracked() {
                                c4(Rc::new(|f: &mut SchemaField| f.required = !f.required));
                            }
                        })
                        .into_div()
                        .aria_label(move || Some(format!("Required, {}", label())))
                        .aria_pressed(move || Some(field.with(|f| f.required)))
                        .background(move || {
                            if field.with(|f| f.required) {
                                c.get().fill_active
                            } else {
                                gui::Color::TRANSPARENT
                            }
                        }),
                )
                .child(div().flex_grow(1.0))
                .child(show(
                    move || !read_only.get(),
                    move || {
                        let shift = shift.clone();
                        let s2 = shift.clone();
                        let remove = remove.clone();
                        let add_ctx = add_ctx.clone();
                        let my_id = my_id.clone();
                        div()
                            .display(Display::Flex)
                            .gap(2.0)
                            .child(show(
                                move || nested.get(),
                                move || {
                                    let add_ctx = add_ctx.clone();
                                    let my_id = my_id.clone();
                                    button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                        .named("schema-builder-field-add-inside")
                                        .aria_label(move || Some(format!("Add a field inside {}", label())))
                                        .child(icon(Icon::Plus).aria_hidden(true))
                                        .on_click(move |_| add_field(&add_ctx, Some(my_id.clone())))
                                },
                            ))
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                    .named("schema-builder-field-up")
                                    .aria_label(move || Some(format!("Move {} up", label())))
                                    .child(icon(Icon::ChevronUp).aria_hidden(true))
                                    .on_click(move |_| shift(true)),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                    .named("schema-builder-field-down")
                                    .aria_label(move || Some(format!("Move {} down", label())))
                                    .child(icon(Icon::ChevronDown).aria_hidden(true))
                                    .on_click(move |_| s2(false)),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::IconSm)
                                    .named("schema-builder-field-remove")
                                    .aria_label(move || Some(format!("Delete {}", label())))
                                    .child(icon(Icon::Trash2).aria_hidden(true))
                                    .on_click(move |_| remove()),
                            )
                    },
                )),
        )
        .child(show(
            move || field.with(|f| f.ty == SchemaFieldType::Enum),
            move || {
                let c5 = c5.clone();
                shadcn::input()
                    .field(opts_field)
                    .named("schema-builder-field-options")
                    .placeholder("refund, exchange, store_credit")
                    .read_only(move || read_only.get())
                    .on_change(move |v: String| {
                        c5(Rc::new(move |f: &mut SchemaField| {
                            f.options = v
                                .split(',')
                                .map(|s| s.trim().to_owned())
                                .filter(|s| !s.is_empty())
                                .collect();
                        }));
                    })
                    .map(move |t| t.aria_label(move || Some(format!("Allowed values of {}", label()))))
            },
        ))
        .child(each(
            move || mine.with(|v| (0..v.len()).collect::<Vec<_>>()),
            |k| *k,
            move |row| {
                let k = row.key();
                div()
                    .named("schema-builder-field-problem")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(
                        icon(Icon::TriangleAlert)
                            .aria_hidden(true)
                            .size(13.0)
                            .text_color(move || c.get().status.amber.fg),
                    )
                    .child(
                        text_bound(move || mine.with(|v| v.get(k).cloned()).unwrap_or_default())
                            .text_size(12.0)
                            .text_color(move || c.get().status.amber.fg),
                    )
            },
        ))
        .child(show(
            move || nested.get(),
            move || field_list(child_ctx.clone(), Some(id.clone()), depth.saturating_add(1)),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triage() -> Vec<SchemaField> {
        vec![
            SchemaField::new("a", "decision", SchemaFieldType::Enum).options(vec!["refund".into(), "exchange".into()]),
            SchemaField::new("b", "items", SchemaFieldType::Array)
                .items(SchemaFieldType::Object)
                .fields(vec![SchemaField::new("c", "qty", SchemaFieldType::Integer)]),
            SchemaField::new("d", "customer_email", SchemaFieldType::String).required(false),
        ]
    }

    #[test]
    fn strict_schema_requires_all_and_optional_accepts_null() {
        let s = to_json_schema(&triage(), true, "ReturnTriage");
        let v: Json = serde_json::from_str(&s).unwrap_or_default();
        assert_eq!(v["title"], json!("ReturnTriage"));
        assert_eq!(v["required"], json!(["decision", "items", "customer_email"]));
        assert_eq!(v["properties"]["customer_email"]["type"], json!(["string", "null"]));
        assert_eq!(v["properties"]["items"]["items"]["additionalProperties"], json!(false));
        let loose: Json = serde_json::from_str(&to_json_schema(&triage(), false, "")).unwrap_or_default();
        assert_eq!(loose["required"], json!(["decision", "items"]));
    }

    #[test]
    fn example_guesses_from_names_and_fits_its_own_schema() {
        let e = example_for(&triage());
        assert!(e.contains("\"customer_email\": \"ana.silva@example.com\""), "{e}");
        assert!(e.contains("\"qty\": 2"), "{e}");
        assert!(validate_output(&triage(), true, &e).is_empty());
    }

    #[test]
    fn check_lists_every_problem_by_path() {
        let v = validate_output(
            &triage(),
            true,
            r#"{"decision":"keep","items":[{"qty":1.5}],"extra":1}"#,
        );
        let paths: Vec<&str> = v.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(
            paths,
            vec!["$.decision", "$.items[0].qty", "$.customer_email", "$.extra"]
        );
        assert!(
            validate_output(&triage(), true, "{")
                .first()
                .is_some_and(|p| p.message.starts_with("Not valid JSON"))
        );
    }
}
