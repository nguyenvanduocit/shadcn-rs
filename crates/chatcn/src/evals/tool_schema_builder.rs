//! Tool schema builder: a function or tool definition as a parameter table (name, type, required, description and
//! allowed values) with the generated JSON schema live beside it. The lines that belong to the row being edited are
//! marked, so each field shows what it turns into. The output switches between the parameters schema, the whole
//! tool definition and a typed signature.
//!
//! Problems sit on their row: duplicate or empty names and enums without values are errors; names that are not
//! snake_case and missing descriptions are warnings, because models pick and fill tools by description. Problems
//! differ by icon as well as colour, and the error count is a polite live region. [`to_parameters_schema`] and
//! [`tool_issues`] work on their own for saving and server checks.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Computed, Div, Element, FocusHandle, Icon, Interaction, Role, Signal, TextField, div, icon, text,
    text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, FormControl, button, native_select, native_select_option};

use crate::data::parts::now;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A parameter's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToolParamType {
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
    /// A list of strings.
    StringList,
}

impl ToolParamType {
    const ALL: [Self; 6] = [
        Self::String,
        Self::Number,
        Self::Integer,
        Self::Boolean,
        Self::Enum,
        Self::StringList,
    ];

    const fn key(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::Enum => "enum",
            Self::StringList => "string[]",
        }
    }

    fn from_key(k: &str) -> Self {
        Self::ALL.into_iter().find(|t| t.key() == k).unwrap_or_default()
    }
}

/// One parameter.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ToolParam {
    /// Stable id.
    pub id: String,
    /// Its name in the schema.
    pub name: String,
    /// Its type.
    pub ty: ToolParamType,
    /// The model must fill it.
    pub required: bool,
    /// What it is, for the model.
    pub description: String,
    /// The allowed values of an enum.
    pub options: Vec<String>,
}

impl ToolParam {
    /// Parameter `name` of type `ty` under `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, ty: ToolParamType) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ty,
            ..Self::default()
        }
    }
    setters!(required: bool, description: String, options: Vec<String>);
}

/// A tool definition.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ToolDefinition {
    /// Its name.
    pub name: String,
    /// What it does, for the model.
    pub description: String,
    /// Its parameters.
    pub params: Vec<ToolParam>,
}

impl ToolDefinition {
    /// Tool `name` described by `description`.
    #[must_use]
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            params: Vec::new(),
        }
    }
    setters!(params: Vec<ToolParam>);
}

/// How bad a problem is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolIssueLevel {
    /// The schema is wrong.
    Error,
    /// The model may fill it badly.
    Warning,
}

/// A problem with a tool definition.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ToolIssue {
    /// The parameter's id; `None` for the tool itself.
    pub param: Option<String>,
    /// How bad.
    pub level: ToolIssueLevel,
    /// What is wrong and how to fix it.
    pub message: String,
}

fn is_snake(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Every problem in `tool`, errors first within each parameter.
#[must_use]
pub fn tool_issues(tool: &ToolDefinition) -> Vec<ToolIssue> {
    let mut out = Vec::new();
    let mut add = |param: Option<&str>, level, message: String| {
        out.push(ToolIssue {
            param: param.map(str::to_owned),
            level,
            message,
        });
    };
    if tool.name.trim().is_empty() {
        add(None, ToolIssueLevel::Error, "Name the tool.".into());
    } else if !is_snake(&tool.name) {
        add(
            None,
            ToolIssueLevel::Warning,
            "Use snake_case for the tool name.".into(),
        );
    }
    if tool.description.trim().is_empty() {
        add(
            None,
            ToolIssueLevel::Warning,
            "Describe the tool: models pick tools by description.".into(),
        );
    }
    for p in &tool.params {
        let id = Some(p.id.as_str());
        if p.name.trim().is_empty() {
            add(id, ToolIssueLevel::Error, "Name this parameter.".into());
        } else if tool.params.iter().filter(|q| q.name == p.name).count() > 1 {
            add(
                id,
                ToolIssueLevel::Error,
                format!("“{}” is used twice. Rename one.", p.name),
            );
        }
        if p.ty == ToolParamType::Enum && p.options.iter().all(|o| o.trim().is_empty()) {
            add(
                id,
                ToolIssueLevel::Error,
                "Add the allowed values, separated by commas.".into(),
            );
        }
        if !p.name.trim().is_empty() && !is_snake(&p.name) {
            add(
                id,
                ToolIssueLevel::Warning,
                format!("Use snake_case: {}.", snake(&p.name)),
            );
        }
        if p.description.trim().is_empty() {
            add(
                id,
                ToolIssueLevel::Warning,
                "Describe it so the model knows what to put here.".into(),
            );
        }
    }
    out
}

fn snake(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.trim().chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A line of output and the parameter it belongs to.
type Line = (String, Option<String>);

fn schema_lines(tool: &ToolDefinition, strict: bool, indent: usize) -> Vec<Line> {
    let pad = |n: usize| " ".repeat(indent.saturating_add(n));
    let mut out: Vec<Line> = vec![
        (format!("{}{{", pad(0)), None),
        (format!("{}\"type\": \"object\",", pad(2)), None),
    ];
    out.push((format!("{}\"properties\": {{", pad(2)), None));
    let n = tool.params.len();
    for (k, p) in tool.params.iter().enumerate() {
        let id = Some(p.id.clone());
        let comma = if k.saturating_add(1) < n { "," } else { "" };
        out.push((format!("{}{}: {{", pad(4), quote(&p.name)), id.clone()));
        let mut body: Vec<String> = Vec::new();
        match p.ty {
            ToolParamType::Enum => {
                body.push("\"type\": \"string\"".into());
                let opts: Vec<String> = p
                    .options
                    .iter()
                    .filter(|o| !o.trim().is_empty())
                    .map(|o| quote(o.trim()))
                    .collect();
                body.push(format!("\"enum\": [{}]", opts.join(", ")));
            }
            ToolParamType::StringList => {
                body.push("\"type\": \"array\"".into());
                body.push("\"items\": { \"type\": \"string\" }".into());
            }
            t => body.push(format!("\"type\": \"{}\"", t.key())),
        }
        if !p.description.trim().is_empty() {
            body.push(format!("\"description\": {}", quote(p.description.trim())));
        }
        let b = body.len();
        for (j, line) in body.into_iter().enumerate() {
            out.push((
                format!("{}{line}{}", pad(6), if j.saturating_add(1) < b { "," } else { "" }),
                id.clone(),
            ));
        }
        out.push((format!("{}}}{comma}", pad(4)), id));
    }
    out.push((format!("{}}},", pad(2)), None));
    let required: Vec<String> = tool
        .params
        .iter()
        .filter(|p| p.required)
        .map(|p| quote(&p.name))
        .collect();
    let req_line = format!(
        "{}\"required\": [{}]{}",
        pad(2),
        required.join(", "),
        if strict { "," } else { "" }
    );
    out.push((req_line, None));
    if strict {
        out.push((format!("{}\"additionalProperties\": false", pad(2)), None));
    }
    out.push((format!("{}}}", pad(0)), None));
    out
}

/// The parameters JSON schema of `tool`; `strict` closes it with `additionalProperties: false`.
#[must_use]
pub fn to_parameters_schema(tool: &ToolDefinition, strict: bool) -> String {
    schema_lines(tool, strict, 0)
        .into_iter()
        .map(|l| l.0)
        .collect::<Vec<_>>()
        .join("\n")
}

fn tool_lines(tool: &ToolDefinition, strict: bool) -> Vec<Line> {
    let mut out: Vec<Line> = vec![
        ("{".into(), None),
        (format!("  \"name\": {},", quote(&tool.name)), None),
        (format!("  \"description\": {},", quote(&tool.description)), None),
    ];
    let mut schema = schema_lines(tool, strict, 2);
    if let Some(first) = schema.first_mut() {
        first.0 = format!("  \"parameters\": {}", first.0.trim_start());
    }
    out.extend(schema);
    out.push(("}".into(), None));
    out
}

fn signature_lines(tool: &ToolDefinition) -> Vec<Line> {
    let mut out: Vec<Line> = vec![(
        format!("{}(", if tool.name.is_empty() { "tool" } else { &tool.name }),
        None,
    )];
    for p in &tool.params {
        let ty = match p.ty {
            ToolParamType::Enum => p
                .options
                .iter()
                .filter(|o| !o.trim().is_empty())
                .map(|o| quote(o.trim()))
                .collect::<Vec<_>>()
                .join(" | "),
            ToolParamType::Integer | ToolParamType::Number => "number".into(),
            t => t.key().to_owned(),
        };
        let line = format!("  {}{}: {ty},", p.name, if p.required { "" } else { "?" });
        out.push((line, Some(p.id.clone())));
    }
    out.push((")".into(), None));
    out
}

/// What the output shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToolSchemaView {
    /// The parameters JSON schema.
    #[default]
    Schema,
    /// The whole tool definition.
    Tool,
    /// A typed signature.
    Signature,
}

/// A tool schema builder's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToolSchemaBuilderProps {
    /// The tool, controlled.
    pub value: Option<ToolDefinition>,
    /// The first tool when the element keeps it.
    pub default_value: ToolDefinition,
    /// Told each change.
    pub on_value_change: Option<Callback<ToolDefinition>>,
    /// The output, controlled.
    pub view: Option<ToolSchemaView>,
    /// The first output.
    pub default_view: ToolSchemaView,
    /// Told each output switch.
    pub on_view_change: Option<Callback<ToolSchemaView>>,
    /// Adds `additionalProperties: false`. Default true.
    pub strict: bool,
    /// Locks editing; the output stays.
    pub read_only: bool,
}

impl Default for ToolSchemaBuilderProps {
    fn default() -> Self {
        Self {
            value: None,
            default_value: ToolDefinition::default(),
            on_value_change: None,
            view: None,
            default_view: ToolSchemaView::Schema,
            on_view_change: None,
            strict: true,
            read_only: false,
        }
    }
}

impl ToolSchemaBuilderProps {
    /// A builder starting from `tool`.
    #[must_use]
    pub fn new(tool: ToolDefinition) -> Self {
        Self {
            default_value: tool,
            ..Self::default()
        }
    }
    setters!(value: Option<ToolDefinition>, view: Option<ToolSchemaView>, default_view: ToolSchemaView, strict: bool, read_only: bool);

    /// Tell `f` each change.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(ToolDefinition) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// Tell `f` each output switch.
    #[must_use]
    pub fn on_view_change(mut self, f: impl Fn(ToolSchemaView) + 'static) -> Self {
        self.on_view_change = Some(Callback::new(f));
        self
    }
}

/// A text field kept in step with a value read from props, committing each edit.
fn synced(read: impl Fn() -> String + 'static) -> TextField {
    let field = TextField::new(gui::untracked(&read));
    let _ = gui::watch(read, move |v: &String, _| {
        if field.with_value(|t| t != v) {
            field.set_text(v.clone());
        }
    });
    field
}

/// A tool schema builder.
#[must_use]
pub fn tool_schema_builder<M>(props: impl IntoValue<ToolSchemaBuilderProps, M>) -> Element {
    let source: Value<ToolSchemaBuilderProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local = Signal::new(gui::untracked(|| data.with(|p| p.default_value.clone())));
        let tool = Computed::new(move || data.with(|p| p.value.clone()).unwrap_or_else(|| local.get()));
        let local_view = Signal::new(gui::untracked(|| data.with(|p| p.default_view)));
        let view = Computed::new(move || data.with(|p| p.view).unwrap_or_else(|| local_view.get()));
        let issues = Computed::new(move || tool.with(tool_issues));
        let active: Signal<Option<String>> = Signal::new(None);
        let focus_new: Signal<Option<String>> = Signal::new(None);
        let next_id = Signal::new(0_u32);
        let s1 = source.clone();
        let set: std::rc::Rc<dyn Fn(ToolDefinition)> = std::rc::Rc::new(move |t: ToolDefinition| {
            let p = now(&s1);
            if p.value.is_none() {
                local.set(t.clone());
            }
            if let Some(f) = p.on_value_change {
                let _ = f.call(t);
            }
        });
        let edit = {
            let set = set.clone();
            std::rc::Rc::new(move |f: &dyn Fn(&mut ToolDefinition)| {
                let mut t = tool.get_untracked();
                f(&mut t);
                set(t);
            })
        };
        let s2 = source;
        let set_view = move |v| {
            let p = now(&s2);
            if p.view.is_none() {
                local_view.set(v);
            }
            if let Some(f) = p.on_view_change {
                let _ = f.call(v);
            }
        };
        let add = {
            let edit = edit.clone();
            move || {
                let n = next_id.get_untracked();
                next_id.set(n.wrapping_add(1));
                let taken = tool.with_untracked(|t| t.params.iter().map(|p| p.id.clone()).collect::<Vec<_>>());
                let mut k = n;
                let mut id = format!("param-{k}");
                while taken.contains(&id) {
                    k = k.wrapping_add(1);
                    id = format!("param-{k}");
                }
                let new = id.clone();
                edit(&move |t: &mut ToolDefinition| {
                    t.params.push(ToolParam::new(new.clone(), "", ToolParamType::String))
                });
                active.set(Some(id.clone()));
                focus_new.set(Some(id));
            }
        };
        let name_field = synced(move || tool.with(|t| t.name.clone()));
        let desc_field = synced(move || tool.with(|t| t.description.clone()));
        let e1 = edit.clone();
        let e2 = edit.clone();
        let tool_issue_text = Computed::new(move || {
            issues.with(|v| {
                v.iter()
                    .filter(|i| i.param.is_none())
                    .map(|i| i.message.clone())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
        });
        let view_button = move |label: &'static str, name: &'static str, v: ToolSchemaView| {
            let set = set_view.clone();
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named(name)
                .child(text(label))
                .on_click(move |_| set(v))
                .into_div()
                .aria_pressed(move || Some(view.get() == v))
                .background(move || {
                    if view.get() == v {
                        c.get().fill_active
                    } else {
                        gui::Color::TRANSPARENT
                    }
                })
        };
        let lines = Computed::new(move || {
            let strict = data.with(|p| p.strict);
            tool.with(|t| match view.get() {
                ToolSchemaView::Schema => schema_lines(t, strict, 0),
                ToolSchemaView::Tool => tool_lines(t, strict),
                ToolSchemaView::Signature => signature_lines(t),
            })
        });
        let read_only = move || data.with(|p| p.read_only);
        div()
            .named("tool-schema-builder")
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
                    .flex_basis(360.0)
                    .min_width(0.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(10.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .gap(8.0)
                            .child(
                                shadcn::input()
                                    .field(name_field)
                                    .named("tool-schema-builder-name")
                                    .placeholder("tool_name")
                                    .read_only(read_only)
                                    .on_change(move |v: String| e1(&move |t: &mut ToolDefinition| t.name = v.clone()))
                                    .map(|t| t.aria_label("Tool name").width(200.0)),
                            )
                            .child(
                                shadcn::input()
                                    .field(desc_field)
                                    .named("tool-schema-builder-description")
                                    .placeholder("What the tool does")
                                    .read_only(read_only)
                                    .on_change(move |v: String| {
                                        e2(&move |t: &mut ToolDefinition| t.description = v.clone())
                                    })
                                    .map(|t| t.aria_label("Tool description").flex_grow(1.0)),
                            ),
                    )
                    .child(show(
                        move || !tool_issue_text.with(String::is_empty),
                        move || {
                            text_bound(move || tool_issue_text.get())
                                .named("tool-schema-builder-tool-issue")
                                .text_size(12.0)
                                .text_color(move || c.get().status.amber.fg)
                        },
                    ))
                    .child(
                        div()
                            .named("tool-schema-builder-params")
                            .role(Role::List)
                            .aria_label("Parameters")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(8.0)
                            .child(each(
                                move || tool.with(|t| t.params.iter().map(|p| p.id.clone()).collect::<Vec<_>>()),
                                Clone::clone,
                                move |row| param_row(c, data, tool, issues, active, focus_new, edit.clone(), row.key()),
                            )),
                    )
                    .child(show(
                        move || !read_only(),
                        move || {
                            let add = add.clone();
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("tool-schema-builder-add")
                                .child(icon(Icon::Plus).aria_hidden(true))
                                .child(text("Add parameter"))
                                .on_click(move |_| add())
                        },
                    ))
                    .child(
                        text_bound(move || {
                            issues.with(|v| {
                                let e = v.iter().filter(|i| i.level == ToolIssueLevel::Error).count();
                                let w = v.len().saturating_sub(e);
                                match (e, w) {
                                    (0, 0) => "No problems".to_owned(),
                                    _ => format!(
                                        "{e} {}, {w} {}",
                                        if e == 1 { "error" } else { "errors" },
                                        if w == 1 { "warning" } else { "warnings" }
                                    ),
                                }
                            })
                        })
                        .named("tool-schema-builder-count")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                    ),
            )
            .child(
                div()
                    .flex_grow(2.0)
                    .flex_basis(280.0)
                    .min_width(0.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .child(
                        div()
                            .role(Role::Group)
                            .aria_label("Output")
                            .display(Display::Flex)
                            .gap(2.0)
                            .child(view_button(
                                "Schema",
                                "tool-schema-builder-view-schema",
                                ToolSchemaView::Schema,
                            ))
                            .child(view_button(
                                "Tool",
                                "tool-schema-builder-view-tool",
                                ToolSchemaView::Tool,
                            ))
                            .child(view_button(
                                "Signature",
                                "tool-schema-builder-view-signature",
                                ToolSchemaView::Signature,
                            )),
                    )
                    .child(
                        div()
                            .named("tool-schema-builder-output")
                            .role(Role::Region)
                            .aria_label("Generated output")
                            .padding_y(8.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().inset)
                            .max_height(420.0)
                            .overflow_y(Overflow::Scroll)
                            .child(each(
                                move || lines.with(|l| (0..l.len()).collect::<Vec<_>>()),
                                |i| *i,
                                move |row| {
                                    let i = row.key();
                                    let line =
                                        Computed::new(move || lines.with(|l| l.get(i).cloned()).unwrap_or_default());
                                    let marked = move || {
                                        let a = active.get();
                                        a.is_some() && line.with(|l| l.1 == a)
                                    };
                                    let m2 = marked;
                                    div()
                                        .padding_x(10.0)
                                        .border_left(2.0)
                                        .border_color(move || {
                                            if marked() {
                                                c.get().primary
                                            } else {
                                                gui::Color::TRANSPARENT
                                            }
                                        })
                                        .background(move || {
                                            if m2() {
                                                c.get().fill_active
                                            } else {
                                                gui::Color::TRANSPARENT
                                            }
                                        })
                                        .child(
                                            text_bound(move || line.with(|l| l.0.clone()))
                                                .named("tool-schema-builder-line")
                                                .text_size(12.0)
                                                .font_family(move || c.mono())
                                                .text_color(move || c.get().fg),
                                        )
                                },
                            )),
                    ),
            )
            .into_element()
    })
    .into_element()
}

type Edit = std::rc::Rc<dyn Fn(&dyn Fn(&mut ToolDefinition))>;

#[expect(clippy::too_many_arguments, reason = "one row reads the builder's shared state")]
#[expect(
    clippy::too_many_lines,
    reason = "one row: its fields left to right, then its problems"
)]
fn param_row(
    c: ChatcnHandle,
    data: Computed<ToolSchemaBuilderProps>,
    tool: Computed<ToolDefinition>,
    issues: Computed<Vec<ToolIssue>>,
    active: Signal<Option<String>>,
    focus_new: Signal<Option<String>>,
    edit: Edit,
    id: String,
) -> Div {
    let param = {
        let id = id.clone();
        Computed::new(move || {
            tool.with(|t| t.params.iter().find(|p| p.id == id).cloned())
                .unwrap_or_default()
        })
    };
    let mine = {
        let id = id.clone();
        Computed::new(move || {
            issues.with(|v| {
                v.iter()
                    .filter(|i| i.param.as_deref() == Some(id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
            })
        })
    };
    let label = move || {
        param.with(|p| {
            if p.name.is_empty() {
                "new parameter".to_owned()
            } else {
                p.name.clone()
            }
        })
    };
    let remove = {
        let edit = edit.clone();
        let id = id.clone();
        move || {
            let id = id.clone();
            edit(&move |t: &mut ToolDefinition| t.params.retain(|p| p.id != id));
        }
    };
    let change = {
        let id = id.clone();
        move |f: std::rc::Rc<dyn Fn(&mut ToolParam)>| {
            let id = id.clone();
            edit(&move |t: &mut ToolDefinition| {
                if let Some(p) = t.params.iter_mut().find(|p| p.id == id) {
                    f(p);
                }
            });
        }
    };
    let i = Interaction::new();
    {
        let id = id.clone();
        let _ = gui::watch(
            move || i.focus_within(),
            move |&on, _| {
                if on {
                    active.set(Some(id.clone()));
                }
            },
        );
    }
    let name_focus = FocusHandle::new();
    {
        // Add parameter focuses the new row's name once it is laid out.
        let id = id.clone();
        if gui::untracked(|| focus_new.get()).as_deref() == Some(id.as_str()) {
            let f = name_focus;
            let _ = gui::clock::after(std::time::Duration::ZERO, move || {
                if focus_new.is_alive() && focus_new.get_untracked().as_deref() == Some(id.as_str()) {
                    focus_new.set(None);
                    f.focus();
                }
            });
        }
    }
    let name_field = synced(move || param.with(|p| p.name.clone()));
    let desc_field = synced(move || param.with(|p| p.description.clone()));
    let opts_field = synced(move || param.with(|p| p.options.join(", ")));
    let read_only = move || data.with(|p| p.read_only);
    let (c1, c2, c3, c4, c5) = (change.clone(), change.clone(), change.clone(), change.clone(), change);
    let row_id = id;
    let name_bad = move || {
        mine.with(|v| {
            v.iter()
                .any(|i| i.level == ToolIssueLevel::Error && !i.message.starts_with("Add the allowed"))
        })
    };
    div()
        .named("tool-schema-builder-param")
        .role(Role::ListItem)
        .aria_label(move || Some(label()))
        .interaction(i)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .padding(8.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || {
            if active.get().as_deref() == Some(row_id.as_str()) {
                c.get().border_strong
            } else {
                c.get().border
            }
        })
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .child(
                    shadcn::input()
                        .field(name_field)
                        .named("tool-schema-builder-param-name")
                        .placeholder("name")
                        .read_only(read_only)
                        .invalid(name_bad)
                        .on_change(move |v: String| c1(std::rc::Rc::new(move |p: &mut ToolParam| p.name = v.clone())))
                        .map(move |t| {
                            t.aria_label(move || Some(format!("Name of {}", label())))
                                .track_focus(name_focus)
                                .width(150.0)
                        }),
                )
                .child(
                    native_select(|| {
                        ToolParamType::ALL
                            .iter()
                            .map(|t| native_select_option(t.key(), t.key()))
                            .collect::<Vec<_>>()
                    })
                    .value(move || param.with(|p| p.ty.key().to_owned()))
                    .disabled(read_only)
                    .on_change(move |v: String| {
                        let t = ToolParamType::from_key(&v);
                        c2(std::rc::Rc::new(move |p: &mut ToolParam| p.ty = t));
                    })
                    .class(move |d, chevron| {
                        (
                            d.named("tool-schema-builder-param-type")
                                .aria_label(move || Some(format!("Type of {}", label())))
                                .width(110.0),
                            chevron,
                        )
                    }),
                )
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("tool-schema-builder-param-required")
                        .child(text("Required"))
                        .on_click(move |_| {
                            if !read_only() {
                                c3(std::rc::Rc::new(|p: &mut ToolParam| p.required = !p.required));
                            }
                        })
                        .into_div()
                        .aria_label(move || Some(format!("Required, {}", label())))
                        .aria_pressed(move || Some(param.with(|p| p.required)))
                        .background(move || {
                            if param.with(|p| p.required) {
                                c.get().fill_active
                            } else {
                                gui::Color::TRANSPARENT
                            }
                        }),
                )
                .child(
                    shadcn::input()
                        .field(desc_field)
                        .named("tool-schema-builder-param-description")
                        .placeholder("What the model should put here")
                        .read_only(read_only)
                        .on_change(move |v: String| {
                            c4(std::rc::Rc::new(move |p: &mut ToolParam| p.description = v.clone()))
                        })
                        .map(move |t| {
                            t.aria_label(move || Some(format!("Description of {}", label())))
                                .flex_grow(1.0)
                        }),
                )
                .child(show(
                    move || !read_only(),
                    move || {
                        let remove = remove.clone();
                        button(ButtonVariant::Ghost, ButtonSize::IconSm)
                            .named("tool-schema-builder-param-remove")
                            .aria_label(move || Some(format!("Remove {}", label())))
                            .child(icon(Icon::Trash2).aria_hidden(true))
                            .on_click(move |_| remove())
                    },
                )),
        )
        .child(show(
            move || param.with(|p| p.ty == ToolParamType::Enum),
            move || {
                let c6 = c5.clone();
                shadcn::input()
                    .field(opts_field)
                    .named("tool-schema-builder-param-options")
                    .placeholder("economy, business, first")
                    .read_only(read_only)
                    .on_change(move |v: String| {
                        c6(std::rc::Rc::new(move |p: &mut ToolParam| {
                            p.options = v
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
                let issue = Computed::new(move || mine.with(|v| v.get(k).cloned()));
                let err = move || issue.with(|i| i.as_ref().is_some_and(|i| i.level == ToolIssueLevel::Error));
                let (e2, e3) = (err, err);
                div()
                    .named("tool-schema-builder-issue")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(
                        show(err, move || {
                            icon(Icon::CircleX)
                                .aria_hidden(true)
                                .size(13.0)
                                .text_color(move || c.get().status.red.fg)
                        })
                        .or_else(move || {
                            icon(Icon::TriangleAlert)
                                .aria_hidden(true)
                                .size(13.0)
                                .text_color(move || c.get().status.amber.fg)
                        })
                        .into_element(),
                    )
                    .child(
                        text_bound(move || {
                            let word = if e2() { "Error" } else { "Warning" };
                            format!(
                                "{word}: {}",
                                issue.with(|i| i.as_ref().map(|i| i.message.clone()).unwrap_or_default())
                            )
                        })
                        .text_size(12.0)
                        .text_color(move || {
                            if e3() {
                                c.get().status.red.fg
                            } else {
                                c.get().status.amber.fg
                            }
                        }),
                    )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flights() -> ToolDefinition {
        ToolDefinition::new("search_flights", "Find flights").params(vec![
            ToolParam::new("a", "origin", ToolParamType::String)
                .required(true)
                .description("IATA code".into()),
            ToolParam::new("b", "cabin", ToolParamType::Enum).options(vec!["economy".into(), "business".into()]),
        ])
    }

    #[test]
    fn schema_lists_required_and_closes_when_strict() {
        let s = to_parameters_schema(&flights(), true);
        assert!(s.contains("\"origin\": {"));
        assert!(s.contains("\"enum\": [\"economy\", \"business\"]"));
        assert!(s.contains("\"required\": [\"origin\"],"));
        assert!(s.ends_with("  \"additionalProperties\": false\n}"));
        assert!(!to_parameters_schema(&flights(), false).contains("additionalProperties"));
    }

    #[test]
    fn issues_flag_duplicates_empty_enums_and_case() {
        let mut t = flights();
        t.params.push(ToolParam::new("c", "origin", ToolParamType::Enum));
        t.params
            .push(ToolParam::new("d", "returnDate", ToolParamType::String).description("Date".into()));
        let v = tool_issues(&t);
        assert!(
            v.iter()
                .any(|i| i.param.as_deref() == Some("c") && i.message.contains("used twice"))
        );
        assert!(
            v.iter()
                .any(|i| i.param.as_deref() == Some("c") && i.message.starts_with("Add the allowed"))
        );
        assert!(
            v.iter()
                .any(|i| i.message == "Use snake_case: return_date." && i.level == ToolIssueLevel::Warning)
        );
    }
}
