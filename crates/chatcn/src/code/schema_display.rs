//! Schema display: an endpoint or a tool's input as its fields. It reads the JSON Schema subset tool and API
//! schemas use (`type`, `properties`, `required`, `items`, `enum`, `format`, `default`, `nullable`): each field
//! shows its type and format, Required as a word, the values it allows and its default. Nested objects and
//! arrays of objects fold behind buttons that say whether they are open; `default_depth` sets how much opens on
//! mount. The method's colour always has its name beside it; path parameters in braces are marked, and a long
//! path wraps at its slashes.
//!
//! The fields are one flat keyed list per section, so opening a level adds rows and moves nothing else.

use std::collections::{BTreeSet, HashMap};

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Div, Element, NamedKey, Role, Signal, Span, div, span, text, text_bound, text_spans};

use crate::Json;
use crate::code::parts::{card, chevron};
use crate::theme::{ChatcnHandle, ChatcnTokens, StatusTone, use_chatcn};

/// An HTTP method.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HttpMethod {
    /// GET.
    Get,
    /// POST.
    Post,
    /// PUT.
    Put,
    /// PATCH.
    Patch,
    /// DELETE.
    Delete,
    /// HEAD.
    Head,
    /// OPTIONS.
    Options,
}

impl HttpMethod {
    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
        }
    }

    /// Its tint, always beside its name.
    #[must_use]
    pub fn tone(self, t: &ChatcnTokens) -> StatusTone {
        match self {
            Self::Get | Self::Head | Self::Options => t.status.blue,
            Self::Post => t.status.green,
            Self::Put | Self::Patch => t.status.amber,
            Self::Delete => t.status.red,
        }
    }
}

/// A request parameter.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SchemaParameter {
    /// Its name.
    pub name: String,
    /// Where it goes: `path`, `query`, `header` or `cookie`.
    pub location: String,
    /// Whether it must be sent.
    pub required: bool,
    /// Its schema.
    pub schema: Option<Json>,
    /// What it is for.
    pub description: Option<String>,
}

impl SchemaParameter {
    setters!(name: String, location: String, required: bool, schema: Option<Json>, description: Option<String>);

    /// Parameter `name` in `location`.
    #[must_use]
    pub fn new(name: impl Into<String>, location: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            location: location.into(),
            ..Self::default()
        }
    }
}

/// What a schema display shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SchemaDisplayProps {
    /// The method.
    pub method: Option<HttpMethod>,
    /// The path; `{name}` marks a path parameter.
    pub path: Option<String>,
    /// A tool's name, when there is no method and path.
    pub title: Option<String>,
    /// What it does.
    pub description: Option<String>,
    /// Its parameters.
    pub parameters: Vec<SchemaParameter>,
    /// The request body's schema.
    pub request_body: Option<Json>,
    /// The response body's schema.
    pub response_body: Option<Json>,
    /// Levels open on mount. 1 by default.
    pub default_depth: usize,
}

impl Default for SchemaDisplayProps {
    fn default() -> Self {
        Self {
            method: None,
            path: None,
            title: None,
            description: None,
            parameters: Vec::new(),
            request_body: None,
            response_body: None,
            default_depth: 1,
        }
    }
}

impl SchemaDisplayProps {
    setters!(
        method: Option<HttpMethod>,
        path: Option<String>,
        title: Option<String>,
        description: Option<String>,
        parameters: Vec<SchemaParameter>,
        request_body: Option<Json>,
        response_body: Option<Json>,
        default_depth: usize,
    );

    /// `method` on `path`.
    #[must_use]
    pub fn endpoint(method: HttpMethod, path: impl Into<String>) -> Self {
        Self {
            method: Some(method),
            path: Some(path.into()),
            ..Self::default()
        }
    }

    /// A tool's input, `title` and its schema.
    #[must_use]
    pub fn tool(title: impl Into<String>, input: Json) -> Self {
        Self {
            title: Some(title.into()),
            request_body: Some(input),
            ..Self::default()
        }
    }
}

/// One field of a schema, flattened.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SchemaField {
    /// A path that names it in its section: `customer.address.city`, `items[]`.
    pub id: String,
    /// Its parent's id; empty at the top.
    pub parent: String,
    /// Its name.
    pub name: String,
    /// How deep it sits; 0 at the top.
    pub depth: usize,
    /// Its type: `string`, `array<object>`, `integer | null`.
    pub ty: String,
    /// Its format (`email`, `date-time`).
    pub format: Option<String>,
    /// Whether it must be there.
    pub required: bool,
    /// The values it allows.
    pub allowed: Vec<String>,
    /// Its default, as JSON.
    pub default: Option<String>,
    /// What it is for.
    pub description: Option<String>,
    /// Whether it has fields of its own (an object, or an array of objects).
    pub folds: bool,
    /// Where a parameter goes, for a parameter.
    pub location: Option<String>,
}

fn type_of(s: &Json) -> String {
    let base = match s.get("type") {
        Some(Json::String(t)) => t.clone(),
        Some(Json::Array(ts)) => ts.iter().filter_map(Json::as_str).collect::<Vec<_>>().join(" | "),
        _ if s.get("properties").is_some() => "object".to_owned(),
        _ if s.get("enum").is_some() => "enum".to_owned(),
        _ => "any".to_owned(),
    };
    let base = if base == "array" {
        match s.get("items") {
            Some(items) => format!("array<{}>", type_of(items)),
            None => "array".to_owned(),
        }
    } else {
        base
    };
    if s.get("nullable").and_then(Json::as_bool) == Some(true) {
        format!("{base} | null")
    } else {
        base
    }
}

/// The schema whose properties `s` holds: itself, or its items for an array.
fn fields_of(s: &Json) -> Option<&serde_json::Map<String, Json>> {
    s.get("properties")
        .and_then(Json::as_object)
        .or_else(|| s.get("items").and_then(fields_of))
}

fn push_field(out: &mut Vec<SchemaField>, parent: &str, name: &str, s: &Json, required: bool, depth: usize) {
    let id = if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}.{name}")
    };
    let kids = fields_of(s);
    out.push(SchemaField {
        id: id.clone(),
        parent: parent.to_owned(),
        name: name.to_owned(),
        depth,
        ty: type_of(s),
        format: s.get("format").and_then(Json::as_str).map(str::to_owned),
        required,
        allowed: s
            .get("enum")
            .and_then(Json::as_array)
            .map(|vs| {
                vs.iter()
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
        default: s.get("default").map(ToString::to_string),
        description: s.get("description").and_then(Json::as_str).map(str::to_owned),
        folds: kids.is_some_and(|k| !k.is_empty()),
        location: None,
    });
    if let Some(kids) = kids {
        push_object(out, &id, s, kids, depth.saturating_add(1));
    }
}

fn push_object(out: &mut Vec<SchemaField>, parent: &str, s: &Json, kids: &serde_json::Map<String, Json>, depth: usize) {
    let owner = if s.get("properties").is_some() {
        s
    } else {
        s.get("items").unwrap_or(s)
    };
    let required: Vec<&str> = owner
        .get("required")
        .and_then(Json::as_array)
        .map(|r| r.iter().filter_map(Json::as_str).collect())
        .unwrap_or_default();
    for (name, child) in kids {
        push_field(out, parent, name, child, required.contains(&name.as_str()), depth);
    }
}

/// A schema's fields in order, parents before their children. A schema that is not an object is one row named
/// `body`.
#[must_use]
pub fn schema_fields(schema: &Json) -> Vec<SchemaField> {
    let mut out = Vec::new();
    match fields_of(schema) {
        Some(kids) if schema.get("properties").is_some() => push_object(&mut out, "", schema, kids, 0),
        _ => push_field(&mut out, "", "body", schema, true, 0),
    }
    out
}

/// The parameters as fields, each with its location.
#[must_use]
pub fn parameter_fields(params: &[SchemaParameter]) -> Vec<SchemaField> {
    let mut out = Vec::new();
    for p in params {
        let s = p.schema.clone().unwrap_or(Json::Null);
        let at = out.len();
        push_field(&mut out, "", &p.name, &s, p.required, 0);
        if let Some(f) = out.get_mut(at) {
            f.location = Some(p.location.clone());
            if f.description.is_none() {
                f.description.clone_from(&p.description);
            }
            if s.is_null() {
                f.ty = "string".to_owned();
            }
        }
    }
    out
}

/// The ids of folding fields shallower than `depth`: what opens on mount.
#[must_use]
pub fn open_to(fields: &[SchemaField], depth: usize) -> BTreeSet<String> {
    fields
        .iter()
        .filter(|f| f.folds && f.depth < depth)
        .map(|f| f.id.clone())
        .collect()
}

/// The fields whose every ancestor is open.
#[must_use]
pub fn visible_fields(fields: &[SchemaField], open: &BTreeSet<String>) -> Vec<SchemaField> {
    let mut shut: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for f in fields {
        shut.retain(|p| f.parent.as_str() == *p || f.parent.starts_with(&format!("{p}.")));
        if !shut.is_empty() {
            continue;
        }
        out.push(f.clone());
        if f.folds && !open.contains(&f.id) {
            shut.push(&f.id);
        }
    }
    out
}

/// A schema display showing `props`.
pub fn schema_display<M>(props: impl IntoValue<SchemaDisplayProps, M>) -> Element {
    let props: Value<SchemaDisplayProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let endpoint = move || data.with(|p| p.method.is_some() || p.path.is_some());
        card(c, "schema-display")
            .child(
                div()
                    .named("schema-display-header")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .padding(12.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Start)
                            .gap(8.0)
                            .child(show(
                                move || data.with(|p| p.method.is_some()),
                                move || {
                                    let m = move || data.with(|p| p.method.unwrap_or(HttpMethod::Get));
                                    text_bound(move || m().name().to_owned())
                                        .named("schema-display-method")
                                        .font_family(move || c.mono())
                                        .text_size(11.0)
                                        .font_weight(600)
                                        .padding_x(6.0)
                                        .height(20.0)
                                        .flex_shrink(0.0)
                                        .radius(move || c.get().radius.sm)
                                        .border(1.0)
                                        .border_color(move || m().tone(&c.get()).border)
                                        .background(move || m().tone(&c.get()).bg)
                                        .text_color(move || m().tone(&c.get()).fg)
                                },
                            ))
                            .child(show(endpoint, move || path_text(c, data)).or_else(move || {
                                text_bound(move || data.with(|p| p.title.clone().unwrap_or_else(|| "Input".to_owned())))
                                    .named("schema-display-title")
                                    .role(Role::Heading)
                                    .font_family(move || c.mono())
                                    .text_size(13.0)
                                    .font_weight(600)
                            })),
                    )
                    .child(show(
                        move || data.with(|p| p.description.is_some()),
                        move || {
                            text_bound(move || data.with(|p| p.description.clone().unwrap_or_default()))
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    )),
            )
            .child(show(
                move || data.with(|p| !p.parameters.is_empty()),
                move || {
                    section(
                        c,
                        "Parameters",
                        "schema-display-parameters",
                        move || data.with(|p| parameter_fields(&p.parameters)),
                        data,
                    )
                },
            ))
            .child(show(
                move || data.with(|p| p.request_body.is_some()),
                move || {
                    let title = if endpoint() { "Request body" } else { "Input" };
                    section(
                        c,
                        title,
                        "schema-display-request",
                        move || data.with(|p| p.request_body.as_ref().map(schema_fields).unwrap_or_default()),
                        data,
                    )
                },
            ))
            .child(
                show(
                    move || data.with(|p| p.response_body.is_some()),
                    move || {
                        section(
                            c,
                            "Response",
                            "schema-display-response",
                            move || data.with(|p| p.response_body.as_ref().map(schema_fields).unwrap_or_default()),
                            data,
                        )
                    },
                )
                .or_else(move || {
                    show(endpoint, move || {
                        div()
                            .named("schema-display-no-response")
                            .padding(12.0)
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(text("Response: returns nothing"))
                    })
                }),
            )
    })
    .into_element()
}

/// The path, its `{params}` marked, breakable after each slash.
fn path_text(c: ChatcnHandle, data: Computed<SchemaDisplayProps>) -> gui::Text {
    text_spans(move || {
        let t = c.get();
        let path = data.with(|p| p.path.clone().unwrap_or_default());
        let mut out: Vec<Span> = Vec::new();
        for (i, seg) in path.split('/').enumerate() {
            if i > 0 {
                out.push(span("/\u{200b}").text_color(t.fg_subtle));
            }
            if seg.starts_with('{') && seg.ends_with('}') {
                out.push(
                    span(seg.to_owned())
                        .text_color(t.status.blue.fg)
                        .background(t.status.blue.bg),
                );
            } else {
                out.push(span(seg.to_owned()).text_color(t.fg));
            }
        }
        out
    })
    .named("schema-display-path")
    .font_family(move || c.mono())
    .text_size(13.0)
    .min_width(0.0)
}

/// A titled list of fields that fold.
fn section(
    c: ChatcnHandle,
    title: &'static str,
    name: &'static str,
    fields: impl Fn() -> Vec<SchemaField> + 'static,
    data: Computed<SchemaDisplayProps>,
) -> Div {
    let all = Computed::new(fields);
    let depth = gui::untrack(|| data.with(|p| p.default_depth));
    let open = Signal::new(gui::untrack(|| all.with(|f| open_to(f, depth))));
    // An open field that left the schema is forgotten.
    let _prune = gui::watch(
        move || all.with(|f| f.iter().map(|x| x.id.clone()).collect::<BTreeSet<String>>()),
        move |ids, _| {
            if open.with_untracked(|o| !o.is_subset(ids)) {
                open.update(|o| o.retain(|id| ids.contains(id)));
            }
        },
    );
    let rows = Computed::new(move || all.with(|f| open.with(|o| visible_fields(f, o))));
    // Each field's name for relations: a fold controls its own fields (`aria-controls`), told while they show.
    let refs = Computed::new(move || {
        all.with(|f| {
            f.iter()
                .map(|x| (x.id.clone(), gui::access::NodeRef::new()))
                .collect::<HashMap<String, gui::access::NodeRef>>()
        })
    });
    let relate = Relate { all, refs };
    div()
        .named(name)
        .aria_label(title)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .padding_y(6.0)
        .child(
            text(title)
                .role(Role::Heading)
                .text_size(11.0)
                .font_weight(600)
                .padding_x(12.0)
                .padding_y(4.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            div()
                .role(Role::List)
                .aria_label(title)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(each(
                    move || rows.get(),
                    |f| f.id.clone(),
                    move |row| field_row(c, open, relate, row),
                )),
        )
}

/// A section's fields and their names for relations.
#[derive(Clone, Copy)]
struct Relate {
    all: Computed<Vec<SchemaField>>,
    refs: Computed<HashMap<String, gui::access::NodeRef>>,
}

impl Relate {
    /// The name of the field `id`.
    fn of(self, id: &str) -> Option<gui::access::NodeRef> {
        self.refs.with(|r| r.get(id).copied())
    }

    /// The names of the fields directly under `id`.
    fn under(self, id: &str) -> Vec<gui::access::NodeRef> {
        self.all.with(|f| {
            self.refs.with(|r| {
                f.iter()
                    .filter(|x| x.parent == id)
                    .filter_map(|x| r.get(&x.id).copied())
                    .collect()
            })
        })
    }
}

fn field_row(c: ChatcnHandle, open: Signal<BTreeSet<String>>, relate: Relate, row: Row<SchemaField, String>) -> Div {
    let id = row.key();
    let (named, folds_over) = (id.clone(), id.clone());
    let f = Computed::new(move || row.with_item(Clone::clone));
    let id2 = id.clone();
    let is_open = Computed::new(move || open.with(|o| o.contains(&id2)));
    let toggle = move || {
        let id = id.clone();
        open.update(move |o| {
            if !o.remove(&id) {
                o.insert(id);
            }
        });
    };
    let t2 = toggle.clone();
    let i = Interaction::new();
    let folds = move || f.with(|f| f.folds);
    let indent = move || f.with(|f| f32::from(u16::try_from(f.depth).unwrap_or(0)) * 16.0 + 12.0);
    div()
        .named("schema-field")
        .role(Role::ListItem)
        .node_ref(move || relate.of(&named))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .padding_y(6.0)
        .padding_right(12.0)
        .padding_left(indent)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .flex_wrap(true)
                .gap(6.0)
                .font_family(move || c.mono())
                .text_size(12.0)
                .child(
                    show(folds, move || {
                        let toggle = toggle.clone();
                        let t2 = t2.clone();
                        let folds_over = folds_over.clone();
                        div()
                            .named("schema-field-fold")
                            .role(Role::Button)
                            .interaction(i)
                            .focusable()
                            .aria_expanded(move || Some(is_open.get()))
                            .controls(move || relate.under(&folds_over))
                            .aria_label(move || Some(f.with(|f| format!("{} fields", f.name))))
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(2.0)
                            .radius(move || c.get().radius.sm)
                            .cursor(Cursor::Pointer)
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| toggle())
                            .on_key_down(move |ev| {
                                if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                                    t2();
                                    return true;
                                }
                                false
                            })
                            .child(chevron(c, move || is_open.get()))
                            .child(text_bound(move || f.with(|f| f.name.clone())).font_weight(500))
                    })
                    .or_else(move || {
                        text_bound(move || f.with(|f| f.name.clone()))
                            .named("schema-field-name")
                            .font_weight(500)
                    }),
                )
                .child(
                    text_bound(move || {
                        f.with(|f| match &f.format {
                            Some(fmt) => format!("{} ({fmt})", f.ty),
                            None => f.ty.clone(),
                        })
                    })
                    .named("schema-field-type")
                    .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || f.with(|f| f.location.is_some()),
                    move || {
                        text_bound(move || f.with(|f| f.location.clone().unwrap_or_default()))
                            .named("schema-field-in")
                            .text_size(11.0)
                            .padding_x(4.0)
                            .radius(move || c.get().radius.sm)
                            .background(move || c.get().fill)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(
                    move || f.with(|f| f.required),
                    move || {
                        text("required")
                            .named("schema-field-required")
                            .text_size(11.0)
                            .text_color(move || c.get().status.red.fg)
                    },
                ))
                .child(show(
                    move || f.with(|f| f.default.is_some()),
                    move || {
                        text_bound(move || f.with(|f| format!("default {}", f.default.clone().unwrap_or_default())))
                            .named("schema-field-default")
                            .text_size(11.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(show(
            move || f.with(|f| f.description.is_some()),
            move || {
                text_bound(move || f.with(|f| f.description.clone().unwrap_or_default()))
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || f.with(|f| !f.allowed.is_empty()),
            move || {
                text_bound(move || f.with(|f| format!("One of: {}", f.allowed.join(", "))))
                    .named("schema-field-allowed")
                    .font_family(move || c.mono())
                    .text_size(11.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invoice() -> Json {
        serde_json::json!({
            "type": "object",
            "required": ["amount"],
            "properties": {
                "amount": { "type": "integer", "description": "In cents" },
                "currency": { "type": "string", "enum": ["usd", "eur"], "default": "usd" },
                "customer": {
                    "type": "object",
                    "properties": { "email": { "type": "string", "format": "email" }, "address": {
                        "type": "object", "properties": { "city": { "type": "string" } } } }
                },
                "lines": { "type": "array", "items": { "type": "object", "required": ["sku"], "properties": { "sku": { "type": "string" } } } },
                "memo": { "type": "string", "nullable": true }
            }
        })
    }

    #[test]
    fn fields_flatten_with_their_types_and_required_words() {
        let f = schema_fields(&invoice());
        let ids: Vec<&str> = f.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "amount",
                "currency",
                "customer",
                "customer.email",
                "customer.address",
                "customer.address.city",
                "lines",
                "lines.sku",
                "memo"
            ]
        );
        let by = |id: &str| f.iter().find(|f| f.id == id).cloned().unwrap_or_default();
        assert!(by("amount").required);
        assert_eq!(by("currency").allowed, ["usd", "eur"]);
        assert_eq!(by("currency").default.as_deref(), Some("\"usd\""));
        assert_eq!(by("lines").ty, "array<object>");
        assert!(by("lines").folds && by("lines.sku").required);
        assert_eq!(by("memo").ty, "string | null");
        assert_eq!(by("customer.email").format.as_deref(), Some("email"));
    }

    #[test]
    fn folded_fields_hide_their_descendants() {
        let f = schema_fields(&invoice());
        let open = open_to(&f, 1);
        assert_eq!(open, ["customer".to_owned(), "lines".to_owned()].into_iter().collect());
        let shown: Vec<String> = visible_fields(&f, &open).into_iter().map(|f| f.id).collect();
        assert!(shown.contains(&"customer.address".to_owned()));
        assert!(!shown.contains(&"customer.address.city".to_owned()));
        assert_eq!(visible_fields(&f, &BTreeSet::new()).len(), 5);
    }
}
