//! JSX preview: renders JSX a model wrote without running it. A small parser ([`parse_jsx`]) turns the string into
//! plain data ([`JsxNode`]) and this element draws it with `gui`; nothing is evaluated.
//!
//! A whole component is fine: [`extract_jsx`] takes the JSX after `return`, and while the component is still
//! arriving nothing renders until its return does. While `streaming`, every token renders the finished part: open
//! tags close themselves and a half-written tag is left out; should the input not parse mid-stream, the last good
//! tree stays up until a later token fixes it. Finished input that cannot parse shows a calm fallback (an alert)
//! with the error's line and Show source (a button with its expanded state).
//!
//! Expressions are values: `{user.name}` reads `bindings`, `{flag && <Note />}` renders when the binding is
//! truthy, `{items.map((item) => <Row />)}` repeats its template for each item of a bound array; anything else in
//! braces renders nothing.
//!
//! Safety: only allowlisted tags render; `script`, `style`, `iframe`, `object`, `embed` and their like are dropped
//! with their contents. Capitalized tags render only from `components`; an unknown one renders its children (or
//! nothing, [`UnknownComponent::Omit`]). Event handlers, `ref`, `dangerouslySetInnerHTML` and unknown attributes are
//! dropped. Links must be `http`, `https`, `mailto` or `tel` and open through the app ([`JsxPreview::on_link`]);
//! images `http`, `https` or `data:image/`. Buttons and forms are inert. Styles drop `url()`, `expression()`,
//! `behavior` and fixed or sticky positioning; the root clips its content, so nothing paints over the app. Class
//! names are read as chatcn's own utility names (`flex`, `gap-3`, `p-4`, `rounded-chatcn-lg`, `bg-chatcn-card`,
//! `text-chatcn-fg-muted`, `chatcn-text-13`, …), since `gui` has no stylesheet; unknown ones are ignored. `gui`
//! fetches no images: an allowed remote image shows as its alt text in a frame (`allow_images(false)` drops them).
//!
//! No motion: elements appear as they parse, as streaming text does.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, Span, div, icon, span, text, text_bound};

use crate::Json;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::workspace::parts::call;

/// Deeper nesting than this is refused: untrusted input cannot exhaust the stack.
pub const MAX_DEPTH: usize = 64;

/// A parsed attribute value.
#[derive(Clone, Debug, PartialEq)]
pub enum JsxValue {
    /// `"text"`.
    Str(String),
    /// An attribute given with no value: `disabled`.
    True,
    /// `{expression}`.
    Expr(JsxExpr),
}

/// An expression in braces.
#[derive(Clone, Debug, PartialEq)]
pub enum JsxExpr {
    /// `user.name`: a path into the bindings or a `map` item.
    Path(Vec<String>),
    /// A literal: a string, a number, `true`, `false`, `null`, or an object such as a `style`.
    Literal(Json),
    /// `cond && <X />`.
    And(Box<JsxExpr>, Vec<JsxNode>),
    /// `list.map((item) => <X />)`.
    Map {
        /// The list.
        list: Box<JsxExpr>,
        /// The item's name.
        item: String,
        /// The template.
        body: Vec<JsxNode>,
    },
    /// Anything else: renders nothing.
    Other,
}

/// A parsed node.
#[derive(Clone, Debug, PartialEq)]
pub enum JsxNode {
    /// A tag with its attributes and children.
    Element {
        /// Its name (`div`, `Button`); empty for a fragment.
        tag: String,
        /// Its attributes, in order.
        attrs: Vec<(String, JsxValue)>,
        /// Its children.
        children: Vec<JsxNode>,
    },
    /// Text.
    Text(String),
    /// `{expression}`.
    Expr(JsxExpr),
}

/// Why JSX did not parse: the line (from 1) and what was wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct JsxError {
    /// The line it happened on.
    pub line: usize,
    /// What went wrong: "Expected </li> but found </ul>".
    pub message: String,
}

impl std::fmt::Display for JsxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Line {}: {}", self.line, self.message)
    }
}

/// The JSX in `source`: the JSX after the first `return` of a component (its parentheses taken off), or the
/// source itself when it starts with a tag; `None` while a component has not reached its return yet.
#[must_use]
pub fn extract_jsx(source: &str) -> Option<String> {
    let trimmed = source.trim_start();
    if trimmed.starts_with('<') {
        return Some(trimmed.to_owned());
    }
    let at = find_return(source)?;
    let rest = source.get(at..)?.trim_start();
    let (body, wrapped) = match rest.strip_prefix('(') {
        Some(inner) => (inner.trim_start(), true),
        None => (rest, false),
    };
    if !body.starts_with('<') {
        return wrapped.then(|| body.trim().to_owned());
    }
    // The JSX ends where its root element closes, found by the parser itself: it knows JSX text, attribute
    // strings and expressions, so a `)` or a quote in any of them is not mistaken for the end.
    let mut p = Parser {
        src: body,
        at: 0,
        tolerant: true,
        depth: 0,
    };
    let end = match p.element() {
        Ok(_) => p.at,
        // A mismatched tag: up to the last parenthesis (or the whole return), for the parser to name the problem.
        Err(_) if wrapped => body.rfind(')').unwrap_or(body.len()),
        Err(_) => body.len(),
    };
    let jsx = body.get(..end).unwrap_or(body).trim_end();
    Some(if wrapped { jsx } else { jsx.trim_end_matches(';') }.to_owned())
}

/// Where the JSX after `return` starts, if a `return` is followed by `(` or `<`.
fn find_return(source: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = source.get(from..).and_then(|s| s.find("return")) {
        let at = from.saturating_add(i);
        let before = source.get(..at).and_then(|s| s.chars().next_back());
        let end = at.saturating_add("return".len());
        let after = source.get(end..).unwrap_or("").trim_start();
        let word_start = before.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        if word_start && (after.starts_with('(') || after.starts_with('<')) {
            return Some(end);
        }
        from = end;
    }
    None
}

/// The parser over one source.
struct Parser<'a> {
    src: &'a str,
    at: usize,
    tolerant: bool,
    depth: usize,
}

type Parsed<T> = Result<T, JsxError>;

impl<'a> Parser<'a> {
    fn line(&self) -> usize {
        self.src
            .get(..self.at)
            .map_or(1, |s| s.matches('\n').count().saturating_add(1))
    }

    fn err<T>(&self, message: impl Into<String>) -> Parsed<T> {
        Err(JsxError {
            line: self.line(),
            message: message.into(),
        })
    }

    fn rest(&self) -> &'a str {
        self.src.get(self.at..).unwrap_or("")
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at = self.at.saturating_add(c.len_utf8());
        Some(c)
    }

    fn eat(&mut self, s: &str) -> bool {
        if self.rest().starts_with(s) {
            self.at = self.at.saturating_add(s.len());
            true
        } else {
            false
        }
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }

    fn done(&self) -> bool {
        self.at >= self.src.len()
    }

    /// Past the string at the quote `q`, its escapes taken whole; to the end when it is not closed yet.
    fn skip_string(&mut self, q: char) {
        self.bump();
        while let Some(c) = self.bump() {
            if c == '\\' {
                self.bump();
            } else if c == q {
                return;
            }
        }
    }

    /// Whether the `<` here opens a JSX tag inside an expression that began at `start`: it is followed by a name or
    /// `>` (a fragment) and comes where a value starts (after `(`, `&&`, `?`, `:`, `,`, `=>`, `{` or `return`), not
    /// after a value as a comparison does.
    fn tag_may_start(&self, prev: char, start: usize) -> bool {
        let opens = self
            .rest()
            .chars()
            .nth(1)
            .is_some_and(|c| c.is_alphabetic() || c == '>');
        let before = self.src.get(start..self.at).unwrap_or("").trim_end();
        opens && ("({[,&|?:=>!".contains(prev) || before.ends_with("return") || before.is_empty())
    }

    fn name(&mut self) -> String {
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || "-_.:".contains(c) {
                out.push(c);
                self.bump();
            } else {
                break;
            }
        }
        out
    }

    /// Nodes until a closing tag or the end.
    fn nodes(&mut self) -> Parsed<Vec<JsxNode>> {
        let mut out = Vec::new();
        loop {
            if self.done() || self.rest().starts_with("</") {
                return Ok(out);
            }
            if self.rest().starts_with('<') {
                let mark = self.at;
                match self.element()? {
                    Some(n) => out.push(n),
                    None => {
                        // A half-written tag at the end, left out.
                        self.at = self.src.len();
                        let _ = mark;
                        return Ok(out);
                    }
                }
            } else if self.rest().starts_with('{') {
                match self.braces()? {
                    Some(text) => {
                        let e = parse_expr(&text, self.tolerant, self.depth)?;
                        if e != JsxExpr::Other || !is_comment(&text) {
                            out.push(JsxNode::Expr(e));
                        }
                    }
                    None => return Ok(out),
                }
            } else {
                let t = self.text();
                if !t.is_empty() {
                    out.push(JsxNode::Text(t));
                }
            }
        }
    }

    /// Text up to the next tag or brace, with JSX's whitespace rule: lines are trimmed and blank ones dropped.
    fn text(&mut self) -> String {
        let start = self.at;
        while let Some(c) = self.peek() {
            if c == '<' || c == '{' {
                break;
            }
            self.bump();
        }
        let raw = self.src.get(start..self.at).unwrap_or("");
        if !raw.contains('\n') {
            return raw.to_owned();
        }
        let lines: Vec<&str> = raw.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let mut out = lines.join(" ");
        // A run that touches its neighbours on the same line keeps its edge spaces.
        if out.is_empty() {
            return out;
        }
        if raw.starts_with(' ') && !raw.trim_start_matches(' ').starts_with('\n') {
            out.insert(0, ' ');
        }
        if raw.ends_with(' ') && !raw.trim_end_matches(' ').ends_with('\n') {
            out.push(' ');
        }
        out
    }

    /// The text inside balanced braces (the braces taken off); `None` when the input ends first (streaming).
    fn braces(&mut self) -> Parsed<Option<String>> {
        let line = self.line();
        self.bump();
        let start = self.at;
        let mut depth = 1_usize;
        // The last significant character, to tell a JSX tag (`ok && <b>`) from a comparison (`a < b`).
        let mut prev = '{';
        while let Some(c) = self.peek() {
            match c {
                '"' | '\'' | '`' => {
                    self.skip_string(c);
                    prev = c;
                    continue;
                }
                '/' if self.rest().starts_with("//") => {
                    while self.peek().is_some_and(|c| c != '\n') {
                        self.bump();
                    }
                    continue;
                }
                '/' if self.rest().starts_with("/*") => {
                    match self.rest().find("*/") {
                        Some(i) => self.at = self.at.saturating_add(i).saturating_add(2),
                        None => self.at = self.src.len(),
                    }
                    continue;
                }
                '<' if self.tag_may_start(prev, start) => {
                    // JSX inside the expression: its text and strings are the element's, skipped whole. It nests
                    // one level deeper, so tags in attribute expressions meet the depth limit too.
                    self.depth = self.depth.saturating_add(1);
                    let inner = self.element();
                    self.depth = self.depth.saturating_sub(1);
                    if inner?.is_none() {
                        break;
                    }
                    prev = '>';
                    continue;
                }
                '{' => depth = depth.saturating_add(1),
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        let end = self.at;
                        self.bump();
                        return Ok(Some(self.src.get(start..end).unwrap_or("").to_owned()));
                    }
                }
                _ => {}
            }
            if !c.is_whitespace() {
                prev = c;
            }
            self.bump();
        }
        if self.tolerant {
            Ok(None)
        } else {
            Err(JsxError {
                line,
                message: "Expected } to close the expression".to_owned(),
            })
        }
    }

    /// An element at `<`; `None` when it is cut off inside its opening tag (streaming).
    fn element(&mut self) -> Parsed<Option<JsxNode>> {
        if self.depth >= MAX_DEPTH {
            return self.err("Too deeply nested");
        }
        self.bump();
        let tag = self.name();
        if tag.is_empty() && self.peek() != Some('>') {
            if self.done() && self.tolerant {
                return Ok(None);
            }
            return self.err("Expected a tag name after <");
        }
        let mut attrs = Vec::new();
        loop {
            self.skip_space();
            if self.done() {
                return if self.tolerant {
                    Ok(None)
                } else {
                    self.err(format!("Expected > to close <{tag}>"))
                };
            }
            if self.eat("/>") {
                return Ok(Some(JsxNode::Element {
                    tag,
                    attrs,
                    children: Vec::new(),
                }));
            }
            if self.eat(">") {
                break;
            }
            if self.rest().starts_with('{') {
                // A spread (`{...props}`): dropped.
                if self.braces()?.is_none() {
                    return Ok(None);
                }
                continue;
            }
            let name = self.name();
            if name.is_empty() {
                if self.tolerant && self.rest().len() <= 1 {
                    return Ok(None);
                }
                return self.err(format!("Unexpected {:?} in <{tag}>", self.peek().unwrap_or(' ')));
            }
            self.skip_space();
            let value = if self.eat("=") {
                self.skip_space();
                match self.peek() {
                    Some(q @ ('"' | '\'')) => {
                        self.bump();
                        let start = self.at;
                        let mut closed = false;
                        while let Some(c) = self.bump() {
                            if c == q {
                                closed = true;
                                break;
                            }
                        }
                        if !closed {
                            return if self.tolerant {
                                Ok(None)
                            } else {
                                self.err("Expected the attribute's closing quote")
                            };
                        }
                        JsxValue::Str(self.src.get(start..self.at.saturating_sub(1)).unwrap_or("").to_owned())
                    }
                    Some('{') => match self.braces()? {
                        Some(t) => JsxValue::Expr(parse_expr(&t, self.tolerant, self.depth)?),
                        None => return Ok(None),
                    },
                    None if self.tolerant => return Ok(None),
                    _ => return self.err(format!("Expected a value for {name}")),
                }
            } else {
                JsxValue::True
            };
            attrs.push((name, value));
        }
        if is_void(&tag) {
            return Ok(Some(JsxNode::Element {
                tag,
                attrs,
                children: Vec::new(),
            }));
        }
        self.depth = self.depth.saturating_add(1);
        let children = self.nodes();
        self.depth = self.depth.saturating_sub(1);
        let children = children?;
        if self.done() {
            // Still written: the tag closes itself.
            return if self.tolerant {
                Ok(Some(JsxNode::Element { tag, attrs, children }))
            } else {
                self.err(format!("Expected </{tag}> before the end"))
            };
        }
        let close_at = self.at;
        self.eat("</");
        let found = self.name();
        self.skip_space();
        if !self.eat(">") {
            if self.done() && self.tolerant {
                return Ok(Some(JsxNode::Element { tag, attrs, children }));
            }
            return self.err(format!("Expected > to close </{found}>"));
        }
        if found != tag {
            self.at = close_at;
            return self.err(format!("Expected </{tag}> but found </{found}>"));
        }
        Ok(Some(JsxNode::Element { tag, attrs, children }))
    }
}

/// HTML's void tags: they take no children and need no closing tag.
fn is_void(tag: &str) -> bool {
    matches!(
        tag,
        "br" | "hr" | "img" | "input" | "meta" | "link" | "area" | "base" | "col" | "source" | "wbr"
    )
}

fn is_comment(text: &str) -> bool {
    let t = text.trim();
    t.is_empty() || (t.starts_with("/*") && t.ends_with("*/"))
}

/// `a.b.c` as its parts, when it is one.
fn as_path(text: &str) -> Option<Vec<String>> {
    let t = text.trim();
    let parts: Vec<String> = t.split('.').map(|p| p.trim().to_owned()).collect();
    let ok = !t.is_empty()
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
                && !p.chars().next().is_some_and(|c| c.is_ascii_digit())
        });
    ok.then_some(parts)
}

/// The expression `text` (inside braces).
fn parse_expr(text: &str, tolerant: bool, depth: usize) -> Parsed<JsxExpr> {
    let t = text.trim();
    if is_comment(t) {
        return Ok(JsxExpr::Other);
    }
    // A JSON literal: strings, numbers, true/false/null, a style object (keys quoted or not).
    if let Ok(v) = serde_json::from_str::<Json>(t) {
        return Ok(JsxExpr::Literal(v));
    }
    if let Some(inner) = t.strip_prefix('{').and_then(|s| s.strip_suffix('}'))
        && let Some(obj) = loose_object(inner)
    {
        return Ok(JsxExpr::Literal(obj));
    }
    if let Some(s) = t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')).or_else(|| {
        t.strip_prefix('`')
            .and_then(|s| s.strip_suffix('`'))
            .filter(|s| !s.contains("${"))
    }) {
        return Ok(JsxExpr::Literal(Json::String(s.to_owned())));
    }
    if let Some(p) = as_path(t) {
        return Ok(JsxExpr::Path(p));
    }
    if let Some((cond, rest)) = t.split_once("&&") {
        let body = strip_parens(rest.trim());
        if body.starts_with('<') {
            let cond = parse_expr(cond, tolerant, depth)?;
            return Ok(JsxExpr::And(Box::new(cond), parse_nested(body, tolerant, depth)?));
        }
    }
    if let Some((list, rest)) = t.split_once(".map(") {
        let rest = rest.trim();
        let rest = rest.strip_suffix(')').unwrap_or(rest);
        if let Some((params, body)) = rest.split_once("=>") {
            let item = params
                .trim()
                .trim_start_matches('(')
                .trim_end_matches(')')
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_owned();
            let body = strip_parens(body.trim());
            if body.starts_with('<')
                && let Some(list) = as_path(list)
            {
                return Ok(JsxExpr::Map {
                    list: Box::new(JsxExpr::Path(list)),
                    item,
                    body: parse_nested(body, tolerant, depth)?,
                });
            }
        }
    }
    Ok(JsxExpr::Other)
}

/// `( … )` around a JSX body taken off.
fn strip_parens(s: &str) -> &str {
    s.strip_prefix('(')
        .and_then(|s| s.trim_end().strip_suffix(')'))
        .map_or(s, str::trim)
}

fn parse_nested(src: &str, tolerant: bool, depth: usize) -> Parsed<Vec<JsxNode>> {
    let mut p = Parser {
        src,
        at: 0,
        tolerant,
        depth: depth.saturating_add(1),
    };
    if p.depth >= MAX_DEPTH {
        return p.err("Too deeply nested");
    }
    p.nodes()
}

/// `key: "value", other: 2` as an object: keys bare or quoted, values JSON or a single-quoted string.
fn loose_object(inner: &str) -> Option<Json> {
    let mut map = serde_json::Map::new();
    for pair in inner.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once(':')?;
        let k = k.trim().trim_matches('"').trim_matches('\'').to_owned();
        let v = v.trim();
        let value = serde_json::from_str::<Json>(v).ok().or_else(|| {
            v.strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .map(|s| Json::String(s.to_owned()))
        })?;
        map.insert(k, value);
    }
    Some(Json::Object(map))
}

/// Parse JSX `source` into nodes. `tolerant` (streaming) closes open tags at the end and leaves out a tag cut off
/// half way; otherwise the first problem is an error with its line.
pub fn parse_jsx(source: &str, tolerant: bool) -> Result<Vec<JsxNode>, JsxError> {
    let mut p = Parser {
        src: source,
        at: 0,
        tolerant,
        depth: 0,
    };
    let nodes = p.nodes()?;
    if !p.done() {
        // A stray closing tag at the top.
        let found = {
            p.eat("</");
            p.name()
        };
        return Err(JsxError {
            line: p.line(),
            message: format!("Unexpected </{found}>"),
        });
    }
    Ok(nodes)
}

/// What an unknown capitalized tag renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum UnknownComponent {
    /// Its children.
    #[default]
    Unwrap,
    /// Nothing.
    Omit,
}

/// What a component in [`JsxPreview::component`] is given: its attributes as values and its rendered children.
#[derive(Clone)]
#[non_exhaustive]
pub struct JsxProps {
    /// Each attribute, read: strings, numbers, bound values; `true` for a bare one.
    pub attrs: Vec<(String, Json)>,
    /// The children, rendered.
    pub children: Vec<Element>,
}

impl JsxProps {
    /// The attribute `name`, if given.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Json> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// The attribute `name` as text.
    #[must_use]
    pub fn text(&self, name: &str) -> Option<String> {
        self.get(name).map(|v| match v {
            Json::String(s) => s.clone(),
            other => other.to_string(),
        })
    }
}

type Component = Rc<dyn Fn(JsxProps) -> Element>;

/// Every string the preview says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct JsxPreviewLabels {
    /// "This preview could not render".
    pub failed: String,
    /// "Show source".
    pub show_source: String,
    /// "Hide source".
    pub hide_source: String,
}

impl Default for JsxPreviewLabels {
    fn default() -> Self {
        Self {
            failed: "This preview could not render".to_owned(),
            show_source: "Show source".to_owned(),
            hide_source: "Hide source".to_owned(),
        }
    }
}

impl JsxPreviewLabels {
    setters!(failed: String, show_source: String, hide_source: String);
}

/// A JSX preview being built.
#[must_use = "a JSX preview does nothing until it is placed"]
pub struct JsxPreview {
    jsx: Value<String>,
    streaming: Value<bool>,
    components: Vec<(String, Component)>,
    bindings: Value<Json>,
    allow_images: bool,
    unknown: UnknownComponent,
    on_error: Option<Callback<JsxError>>,
    on_link: Option<Callback<String>>,
    render_error: Option<Rc<dyn Fn(JsxError, String) -> Element>>,
    labels: JsxPreviewLabels,
}

/// A preview of `jsx` (JSX, or a component's source).
pub fn jsx_preview<M>(jsx: impl IntoValue<String, M>) -> JsxPreview {
    JsxPreview {
        jsx: jsx.into_value(),
        streaming: Value::Fixed(false),
        components: Vec::new(),
        bindings: Value::Fixed(Json::Null),
        allow_images: true,
        unknown: UnknownComponent::Unwrap,
        on_error: None,
        on_link: None,
        render_error: None,
        labels: JsxPreviewLabels::default(),
    }
}

impl JsxPreview {
    /// Whether more may arrive: render the finished part, hold the last good tree.
    pub fn streaming<M>(mut self, on: impl IntoValue<bool, M>) -> Self {
        self.streaming = on.into_value();
        self
    }

    /// Lets the capitalized tag `name` render as `f` draws it.
    pub fn component<E: IntoElement>(mut self, name: impl Into<String>, f: impl Fn(JsxProps) -> E + 'static) -> Self {
        self.components
            .push((name.into(), Rc::new(move |p| f(p).into_element())));
        self
    }

    /// The values expressions read (an object).
    pub fn bindings<M>(mut self, bindings: impl IntoValue<Json, M>) -> Self {
        self.bindings = bindings.into_value();
        self
    }

    /// Whether images render (true by default).
    pub fn allow_images(mut self, on: bool) -> Self {
        self.allow_images = on;
        self
    }

    /// What an unknown capitalized tag renders.
    pub fn unknown_component(mut self, unknown: UnknownComponent) -> Self {
        self.unknown = unknown;
        self
    }

    /// Hears a parse error of finished input, once per error.
    pub fn on_error(mut self, f: impl Fn(JsxError) + 'static) -> Self {
        self.on_error = Some(Callback::new(f));
        self
    }

    /// Hears a link pressed, with its address (already checked).
    pub fn on_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_link = Some(Callback::new(f));
        self
    }

    /// Replaces the fallback.
    pub fn render_error<E: IntoElement>(mut self, f: impl Fn(JsxError, String) -> E + 'static) -> Self {
        self.render_error = Some(Rc::new(move |e, s| f(e, s).into_element()));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: JsxPreviewLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// Whether `url` may be a link.
#[must_use]
pub fn safe_link(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:", "tel:"]
        .iter()
        .any(|s| u.starts_with(s))
}

/// Whether `url` may be an image.
#[must_use]
pub fn safe_image(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    ["http://", "https://", "data:image/"].iter().any(|s| u.starts_with(s))
}

/// Tags dropped with everything inside.
fn dropped(tag: &str) -> bool {
    matches!(
        tag,
        "script"
            | "style"
            | "iframe"
            | "object"
            | "embed"
            | "frame"
            | "frameset"
            | "applet"
            | "noscript"
            | "template"
            | "link"
            | "meta"
            | "base"
            | "svg"
            | "math"
            | "portal"
    )
}

/// Tags whose content flows as text.
fn inline(tag: &str) -> bool {
    matches!(
        tag,
        "span"
            | "strong"
            | "b"
            | "em"
            | "i"
            | "u"
            | "s"
            | "code"
            | "a"
            | "small"
            | "mark"
            | "kbd"
            | "sub"
            | "sup"
            | "abbr"
    )
}

/// What the renderer reads: the tokens, the bindings, the components and the rules.
#[derive(Clone)]
struct Scene {
    c: ChatcnHandle,
    bindings: Json,
    scope: Vec<(String, Json)>,
    components: Rc<Vec<(String, Component)>>,
    allow_images: bool,
    unknown: UnknownComponent,
    on_link: Option<Callback<String>>,
}

impl Scene {
    /// The value at `path`: a `map` item first, then the bindings.
    fn lookup(&self, path: &[String]) -> Json {
        let Some((head, rest)) = path.split_first() else {
            return Json::Null;
        };
        let root = self
            .scope
            .iter()
            .rev()
            .find(|(k, _)| k == head)
            .map(|(_, v)| v)
            .or_else(|| self.bindings.get(head));
        let mut at = match root {
            Some(v) => v,
            None => return Json::Null,
        };
        for p in rest {
            let next = match at {
                Json::Array(a) if p == "length" => return Json::from(a.len()),
                Json::String(s) if p == "length" => return Json::from(s.chars().count()),
                Json::Array(a) => p.parse::<usize>().ok().and_then(|i| a.get(i)),
                Json::Object(_) => at.get(p.as_str()),
                _ => None,
            };
            match next {
                Some(v) => at = v,
                None => return Json::Null,
            }
        }
        at.clone()
    }

    fn value(&self, e: &JsxExpr) -> Json {
        match e {
            JsxExpr::Path(p) => self.lookup(p),
            JsxExpr::Literal(v) => v.clone(),
            _ => Json::Null,
        }
    }

    fn attr(&self, v: &JsxValue) -> Json {
        match v {
            JsxValue::Str(s) => Json::String(s.clone()),
            JsxValue::True => Json::Bool(true),
            JsxValue::Expr(e) => self.value(e),
        }
    }
}

fn truthy(v: &Json) -> bool {
    match v {
        Json::Null => false,
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Json::String(s) => !s.is_empty(),
        Json::Array(_) | Json::Object(_) => true,
    }
}

/// A value as React prints it: strings and numbers; nothing for the rest.
fn printed(v: &Json) -> Option<String> {
    match v {
        Json::String(s) => Some(s.clone()),
        Json::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// An attribute a safe element keeps.
fn kept_attr(name: &str) -> bool {
    !(name.starts_with("on") && name.chars().nth(2).is_some_and(char::is_uppercase))
        && !matches!(name, "ref" | "dangerouslySetInnerHTML" | "key")
}

/// A spacing utility's prefix and what it sets, in px (its number times 4).
type Spacing = (&'static str, fn(Div, f32) -> Div);

/// One utility class applied to `d`: chatcn's own names and a few layout ones.
fn class_style(scene: &Scene, d: Div, class: &str) -> Div {
    let c = scene.c;
    let n = |s: &str| s.parse::<f32>().ok().map(|v| v * 4.0);
    let tone = |name: &str| -> Option<fn(&crate::theme::ChatcnTokens) -> gui::Color> {
        Some(match name {
            "fg" => |t| t.fg,
            "fg-muted" => |t| t.fg_muted,
            "fg-subtle" => |t| t.fg_subtle,
            "fg-faint" => |t| t.fg_faint,
            "bg" => |t| t.bg,
            "bg-subtle" => |t| t.bg_subtle,
            "surface" => |t| t.surface,
            "card" => |t| t.card,
            "inset" => |t| t.inset,
            "fill" => |t| t.fill,
            "fill-hover" => |t| t.fill_hover,
            "border" => |t| t.border,
            "border-strong" => |t| t.border_strong,
            "primary" => |t| t.primary,
            "primary-fg" => |t| t.primary_fg,
            _ => return None,
        })
    };
    match class {
        "flex" => return d.display(Display::Flex).flex_direction(FlexDirection::Row),
        "flex-col" => return d.flex_direction(FlexDirection::Column),
        "items-center" => return d.align_items(Align::Center),
        "items-start" => return d.align_items(Align::Start),
        "items-end" => return d.align_items(Align::End),
        "justify-between" => return d.justify_content(Justify::Between),
        "justify-center" => return d.justify_content(Justify::Center),
        "justify-end" => return d.justify_content(Justify::End),
        "flex-1" | "grow" => return d.flex_grow(1.0).min_width(0.0),
        "shrink-0" => return d.flex_shrink(0.0),
        "w-full" => return d.width(pct(100.0)),
        "h-full" => return d.height(pct(100.0)),
        "border" => return d.border(1.0).border_color(move || c.get().border),
        "border-b" => return d.border_bottom(1.0).border_color(move || c.get().border),
        "border-t" => return d.border_top(1.0).border_color(move || c.get().border),
        "rounded" | "rounded-md" | "rounded-chatcn-md" => return d.radius(move || c.get().radius.md),
        "rounded-sm" | "rounded-chatcn-sm" => return d.radius(move || c.get().radius.sm),
        "rounded-lg" | "rounded-chatcn-lg" => return d.radius(move || c.get().radius.lg),
        "rounded-xl" | "rounded-chatcn-xl" => return d.radius(move || c.get().radius.xl),
        "rounded-full" => return d.radius(9999.0),
        "font-medium" => return d.font_weight(500),
        "font-semibold" => return d.font_weight(600),
        "font-bold" => return d.font_weight(700),
        "font-mono" => return d.font_family(move || c.mono()),
        "text-center" => return d.text_align(TextAlign::Center),
        "truncate" => return d.truncate(true).nowrap(true).min_width(0.0),
        "tabular-nums" => return d.tabular_nums(true),
        "text-xs" => return d.text_size(12.0),
        "text-sm" => return d.text_size(14.0),
        "text-base" => return d.text_size(16.0),
        "text-lg" => return d.text_size(18.0),
        "text-xl" => return d.text_size(20.0),
        "text-2xl" => return d.text_size(24.0),
        "shadow-chatcn-sm" | "shadow-sm" => {
            return d.shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Sm));
        }
        _ => {}
    }
    if let Some(size) = class.strip_prefix("chatcn-text-").and_then(|s| s.parse::<f32>().ok()) {
        return d.text_size(size);
    }
    if let Some(t) = class.strip_prefix("bg-chatcn-").and_then(tone) {
        return d.background(move || t(&c.get()));
    }
    if let Some(t) = class.strip_prefix("text-chatcn-").and_then(tone) {
        return d.text_color(move || t(&c.get()));
    }
    if let Some(t) = class.strip_prefix("border-chatcn-").and_then(tone) {
        return d.border_color(move || t(&c.get()));
    }
    let spacing: [Spacing; 10] = [
        ("gap-", |d, v| d.gap(v)),
        ("p-", |d, v| d.padding(v)),
        ("px-", |d, v| d.padding_x(v)),
        ("py-", |d, v| d.padding_y(v)),
        ("pt-", |d, v| d.padding_top(v)),
        ("pb-", |d, v| d.padding_bottom(v)),
        ("mt-", |d, v| d.margin_top(v)),
        ("mb-", |d, v| d.margin_bottom(v)),
        ("w-", |d, v| d.width(v)),
        ("h-", |d, v| d.height(v)),
    ];
    for (prefix, apply) in spacing {
        if let Some(v) = class.strip_prefix(prefix).and_then(n) {
            return apply(d, v);
        }
    }
    d
}

/// A `style` object's safe parts applied to `d`: colours are left to the theme; sizes, spacing, weight, radius and
/// alignment pass; `url()`, `expression()`, `behavior` and fixed or sticky positions are dropped.
fn style_object(d: Div, style: &Json) -> Div {
    let Json::Object(map) = style else {
        return d;
    };
    let mut d = d;
    for (k, v) in map {
        let text = match v {
            Json::String(s) => s.clone(),
            other => other.to_string(),
        };
        let lower = text.to_ascii_lowercase();
        if lower.contains("url(") || lower.contains("expression(") || k == "behavior" {
            continue;
        }
        let px = text.trim_end_matches("px").trim().parse::<f32>().ok();
        d = match (k.as_str(), px) {
            ("padding", Some(p)) => d.padding(p),
            ("gap", Some(p)) => d.gap(p),
            ("width", Some(p)) => d.width(p),
            ("height", Some(p)) => d.height(p),
            ("maxWidth", Some(p)) => d.max_width(p),
            ("borderRadius", Some(p)) => d.radius(p),
            ("fontSize", Some(p)) => d.text_size(p),
            ("opacity", Some(p)) => d.opacity(p.clamp(0.0, 1.0)),
            ("fontWeight", Some(p)) => {
                // The nearest of the nine weights.
                let w = [100_u16, 200, 300, 400, 500, 600, 700, 800]
                    .into_iter()
                    .find(|w| f32::from(*w) + 50.0 > p)
                    .unwrap_or(900);
                d.font_weight(w)
            }
            // `position` other than static or relative is never honoured: fixed and sticky are dropped.
            _ => d,
        };
    }
    d
}

/// The spans of an inline run, or `None` when it holds a block.
fn spans_of(scene: &Scene, nodes: &[JsxNode], out: &mut Vec<Span>, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return true;
    }
    for n in nodes {
        match n {
            JsxNode::Text(t) => out.push(span(t.clone())),
            JsxNode::Expr(JsxExpr::Path(p)) => {
                if let Some(t) = printed(&scene.lookup(p)) {
                    out.push(span(t));
                }
            }
            JsxNode::Expr(JsxExpr::Literal(v)) => {
                if let Some(t) = printed(v) {
                    out.push(span(t));
                }
            }
            JsxNode::Expr(JsxExpr::Other) => {}
            JsxNode::Expr(_) => return false,
            JsxNode::Element { tag, attrs, children } => {
                if dropped(tag) {
                    continue;
                }
                if tag == "br" {
                    out.push(span("\n"));
                    continue;
                }
                if !inline(tag) {
                    return false;
                }
                let from = out.len();
                if !spans_of(scene, children, out, depth.saturating_add(1)) {
                    return false;
                }
                let c = scene.c;
                let href = attrs
                    .iter()
                    .find(|(k, _)| k == "href")
                    .map(|(_, v)| scene.attr(v))
                    .and_then(|v| printed(&v))
                    .filter(|u| safe_link(u));
                for s in out.iter_mut().skip(from) {
                    let taken = std::mem::replace(s, span(""));
                    *s = match tag.as_str() {
                        "strong" | "b" => taken.font_weight(600),
                        "em" | "i" => taken.italic(true),
                        "u" => taken.underline(true),
                        "s" => taken.line_through(true),
                        "code" | "kbd" => taken.font_family(move || c.mono()),
                        "small" => taken.text_size(12.0),
                        "a" => match &href {
                            Some(u) => {
                                let u = u.clone();
                                let f = scene.on_link.clone();
                                taken
                                    .underline(true)
                                    .text_color(move || c.get().fg)
                                    .on_click(move |_| call(f.as_ref(), u.clone()))
                            }
                            None => taken,
                        },
                        _ => taken,
                    };
                }
            }
        }
    }
    true
}

/// Whether an inline run shows nothing: only whitespace text and empty expressions.
fn blank(nodes: &[JsxNode]) -> bool {
    nodes.iter().all(|n| match n {
        JsxNode::Text(t) => t.trim().is_empty(),
        JsxNode::Expr(JsxExpr::Other) => true,
        _ => false,
    })
}

/// `nodes` drawn into `parent`.
fn render_into(scene: &Scene, parent: Div, nodes: &[JsxNode], depth: usize) -> Div {
    if depth > MAX_DEPTH {
        return parent;
    }
    // A run of inline content becomes one paragraph of spans.
    let mut spans = Vec::new();
    if !nodes.is_empty() && spans_of(scene, nodes, &mut spans, depth) {
        if blank(nodes) {
            return parent;
        }
        return parent.child(text("").spans(spans));
    }
    let mut parent = parent;
    let mut run: Vec<JsxNode> = Vec::new();
    let flush = |parent: Div, run: &mut Vec<JsxNode>| -> Div {
        if run.is_empty() {
            return parent;
        }
        let mut spans = Vec::new();
        let _ = spans_of(scene, run, &mut spans, depth);
        let empty = blank(run);
        run.clear();
        if empty {
            parent
        } else {
            parent.child(text("").spans(spans))
        }
    };
    for n in nodes {
        let is_inline = match n {
            JsxNode::Text(_) => true,
            JsxNode::Expr(JsxExpr::Path(_) | JsxExpr::Literal(_) | JsxExpr::Other) => true,
            JsxNode::Element { tag, .. } => inline(tag) || tag == "br",
            JsxNode::Expr(_) => false,
        };
        if is_inline {
            run.push(n.clone());
            continue;
        }
        parent = flush(parent, &mut run);
        parent = render_node(scene, parent, n, depth);
    }
    flush(parent, &mut run)
}

/// One block node drawn into `parent`.
fn render_node(scene: &Scene, parent: Div, node: &JsxNode, depth: usize) -> Div {
    let c = scene.c;
    match node {
        JsxNode::Expr(JsxExpr::And(cond, body)) => {
            if truthy(&scene.value(cond)) {
                render_into(scene, parent, body, depth.saturating_add(1))
            } else {
                parent
            }
        }
        JsxNode::Expr(JsxExpr::Map { list, item, body }) => {
            let Json::Array(items) = scene.value(list) else {
                return parent;
            };
            let mut parent = parent;
            for it in items.into_iter().take(1_000) {
                let mut inner = scene.clone();
                inner.scope.push((item.clone(), it));
                parent = render_into(&inner, parent, body, depth.saturating_add(1));
            }
            parent
        }
        JsxNode::Expr(_) | JsxNode::Text(_) => render_into(scene, parent, std::slice::from_ref(node), depth),
        JsxNode::Element { tag, attrs, children } => {
            if dropped(tag) {
                return parent;
            }
            let first = tag.chars().next();
            if tag.is_empty() {
                return render_into(scene, parent, children, depth.saturating_add(1));
            }
            if first.is_some_and(char::is_uppercase) {
                let found = scene
                    .components
                    .iter()
                    .find(|(n, _)| n == tag)
                    .map(|(_, f)| Rc::clone(f));
                return match (found, scene.unknown) {
                    (Some(f), _) => {
                        let kids = render_into(
                            scene,
                            div().display(Display::Flex).flex_direction(FlexDirection::Column),
                            children,
                            depth.saturating_add(1),
                        );
                        let props = JsxProps {
                            attrs: attrs
                                .iter()
                                .filter(|(k, _)| kept_attr(k))
                                .map(|(k, v)| (k.clone(), scene.attr(v)))
                                .collect(),
                            children: vec![kids.into_element()],
                        };
                        parent.child(f(props))
                    }
                    (None, UnknownComponent::Unwrap) => render_into(scene, parent, children, depth.saturating_add(1)),
                    (None, UnknownComponent::Omit) => parent,
                };
            }
            let attr = |name: &str| attrs.iter().find(|(k, _)| k == name).map(|(_, v)| scene.attr(v));
            match tag.as_str() {
                "hr" => {
                    return parent.child(div().height(1.0).width(pct(100.0)).background(move || c.get().border));
                }
                "br" => return parent,
                "img" => {
                    if !scene.allow_images {
                        return parent;
                    }
                    let src = attr("src").and_then(|v| printed(&v)).unwrap_or_default();
                    if !safe_image(&src) {
                        return parent;
                    }
                    let alt = attr("alt").and_then(|v| printed(&v)).unwrap_or_default();
                    return parent.child(
                        div()
                            .named("jsx-preview-image")
                            .role(Role::Image)
                            .aria_label(alt.clone())
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .padding(8.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .text_size(12.0)
                            .icon_size(14.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(icon(Icon::Image).aria_hidden(true))
                            .child(text(alt).aria_hidden(true)),
                    );
                }
                "input" | "textarea" => {
                    let hint = attr("placeholder").and_then(|v| printed(&v)).unwrap_or_default();
                    return parent.child(
                        div()
                            .height(32.0)
                            .padding_x(10.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(text(hint)),
                    );
                }
                _ => {}
            }
            let mut d = div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0);
            d = match tag.as_str() {
                "h1" => d.text_size(24.0).font_weight(600).role(Role::Heading),
                "h2" => d.text_size(20.0).font_weight(600).role(Role::Heading),
                "h3" => d.text_size(16.0).font_weight(600).role(Role::Heading),
                "h4" | "h5" | "h6" => d.text_size(14.0).font_weight(600).role(Role::Heading),
                "p" => d.role(Role::Paragraph),
                "ul" | "ol" => d.role(Role::List).gap(4.0),
                "li" => d.role(Role::ListItem),
                "pre" => d.font_family(move || c.mono()).text_size(12.5),
                "blockquote" => d
                    .padding_left(12.0)
                    .border_left(2.0)
                    .border_color(move || c.get().border_strong)
                    .text_color(move || c.get().fg_muted),
                "button" => d
                    .role(Role::Button)
                    .unavailable(true)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Row)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center),
                "table" => d.role(Role::Table),
                "tr" => d.role(Role::Row).flex_direction(FlexDirection::Row).gap(12.0),
                "td" | "th" => d.role(Role::Cell).flex_grow(1.0),
                _ => d,
            };
            let classes = match attr("className").or_else(|| attr("class")) {
                Some(Json::String(classes)) => classes,
                _ => String::new(),
            };
            let has = |name: &str| classes.split_whitespace().any(|k| k == name);
            for class in classes.split_whitespace() {
                d = class_style(scene, d, class);
            }
            if let Some(style) = attr("style") {
                d = style_object(d, &style);
            }
            if let Some(label) = attr("aria-label").and_then(|v| printed(&v)) {
                d = d.aria_label(label);
            }
            // Lists are unmarked unless they ask for markers, as Tailwind's preflight leaves them.
            let ordered = has("list-decimal");
            if (tag == "ul" || tag == "ol") && (ordered || has("list-disc")) {
                // Each item gets its marker.
                let mut n = 0_usize;
                for child in children {
                    if let JsxNode::Element {
                        tag: t, children: kids, ..
                    } = child
                        && t == "li"
                    {
                        n = n.saturating_add(1);
                        let marker = if ordered {
                            format!("{n}.")
                        } else {
                            "\u{2022}".to_owned()
                        };
                        let row = div().role(Role::ListItem).display(Display::Flex).gap(8.0).child(
                            text(marker)
                                .aria_hidden(true)
                                .flex_shrink(0.0)
                                .text_color(move || c.get().fg_subtle),
                        );
                        let body = render_into(
                            scene,
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .min_width(0.0)
                                .flex_grow(1.0),
                            kids,
                            depth.saturating_add(2),
                        );
                        d = d.child(row.child(body));
                    } else {
                        d = render_node(scene, d, child, depth.saturating_add(1));
                    }
                }
                return parent.child(d);
            }
            if has("flex") {
                // A flex container's children are its items, each on its own, never one paragraph.
                for child in children {
                    d = render_into(scene, d, std::slice::from_ref(child), depth.saturating_add(1));
                }
                return parent.child(d);
            }
            parent.child(render_into(scene, d, children, depth.saturating_add(1)))
        }
    }
}

/// The last parse: a good tree, or an error with the source it came from.
#[derive(Clone, Debug, PartialEq)]
enum Outcome {
    Waiting,
    Tree(Rc<Vec<JsxNode>>),
    Failed(JsxError),
}

impl IntoElement for JsxPreview {
    fn into_element(self) -> Element {
        let Self {
            jsx,
            streaming,
            components,
            bindings,
            allow_images,
            unknown,
            on_error,
            on_link,
            render_error,
            labels,
        } = self;
        let components = Rc::new(components);
        once::component(move || {
            let c = use_chatcn();
            let src = jsx.clone();
            let source = Computed::new(move || crate::read(&src));
            let st = streaming.clone();
            let live = Computed::new(move || crate::read(&st));
            let parsed = Computed::new(move || {
                let tolerant = live.get();
                source.with(|s| match extract_jsx(s) {
                    None => Outcome::Waiting,
                    Some(j) => match parse_jsx(&j, tolerant) {
                        Ok(t) => Outcome::Tree(Rc::new(t)),
                        Err(e) => Outcome::Failed(e),
                    },
                })
            });
            // While it streams, an error keeps the last good tree up.
            let good: Signal<Rc<Vec<JsxNode>>> = Signal::new(Rc::new(Vec::new()));
            let rev = Signal::new(0_u64);
            let keep = move |o: &Outcome| {
                if let Outcome::Tree(t) = o
                    && gui::untracked(|| good.with(|g| g != t))
                {
                    good.set(Rc::clone(t));
                    rev.update(|r| *r = r.wrapping_add(1));
                }
            };
            keep(&gui::untrack(|| parsed.get()));
            let _keep = gui::watch(move || parsed.get(), move |o, _| keep(o));
            let failed = Computed::new(move || match parsed.get() {
                Outcome::Failed(e) if !live.get() => Some(e),
                _ => None,
            });
            let told: Signal<Option<JsxError>> = Signal::new(None);
            let tell = on_error.clone();
            let report = move |e: &Option<JsxError>| {
                if let Some(e) = e
                    && told.get_untracked().as_ref() != Some(e)
                {
                    told.set(Some(e.clone()));
                    call(tell.as_ref(), e.clone());
                }
            };
            report(&gui::untrack(|| failed.get()));
            let _told = gui::watch(move || failed.get(), move |e, _| report(e));
            let bd = bindings.clone();
            let scene_bindings = Computed::new(move || crate::read(&bd));
            let comps = Rc::clone(&components);
            let link = on_link.clone();
            let tree = dynamic_view(
                move || {
                    (
                        rev.get(),
                        scene_bindings.get().to_string(),
                        failed.with(Option::is_some),
                    )
                },
                move |key| {
                    if key.2 {
                        return div();
                    }
                    let scene = Scene {
                        c,
                        bindings: gui::untrack(|| scene_bindings.get()),
                        scope: Vec::new(),
                        components: Rc::clone(&comps),
                        allow_images,
                        unknown,
                        on_link: link.clone(),
                    };
                    let nodes = good.get_untracked();
                    render_into(
                        &scene,
                        div()
                            .named("jsx-preview-tree")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(0.0),
                        &nodes,
                        0,
                    )
                },
            );
            let fallback_l = labels.clone();
            let custom = render_error.clone();
            let fallback = dynamic_view(
                move || failed.get(),
                move |e| match e {
                    None => div().into_element(),
                    Some(e) => match &custom {
                        Some(f) => f(e.clone(), gui::untrack(|| source.get())),
                        None => fallback_view(c, e.clone(), source, &fallback_l).into_element(),
                    },
                },
            );
            div()
                .named("jsx-preview")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .overflow(Overflow::Hidden)
                .text_size(14.0)
                .text_color(move || c.get().fg)
                .child(tree)
                .child(fallback)
                .into_element()
        })
        .into_element()
    }
}

/// The calm fallback: an alert naming the line and the problem, Show source one press away.
fn fallback_view(c: ChatcnHandle, e: JsxError, source: Computed<String>, l: &JsxPreviewLabels) -> Div {
    let open = Signal::new(false);
    let (show_w, hide_w) = (l.show_source.clone(), l.hide_source.clone());
    let i = Interaction::new();
    div()
        .named("jsx-preview-fallback")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding(14.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .child(
            div()
                .role(Role::Alert)
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(10.0)
                .icon_size(14.0)
                .child(
                    div()
                        .margin_top(2.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(icon(Icon::CircleAlert)),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(
                            text(l.failed.clone())
                                .text_size(13.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg),
                        )
                        .child(
                            text("")
                                .named("jsx-preview-error")
                                .text_size(12.0)
                                .font_family(move || c.mono())
                                .text_color(move || c.get().fg_muted)
                                .span(span(format!("Line {}: ", e.line)).text_color(move || c.get().fg))
                                .span(span(e.message)),
                        ),
                )
                .child(
                    div()
                        .named("jsx-preview-show-source")
                        .interaction(i)
                        .role(Role::Button)
                        .focusable()
                        .aria_expanded(move || Some(open.get()))
                        .flex_shrink(0.0)
                        .padding_x(8.0)
                        .height(24.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .radius(move || c.get().radius.sm)
                        .text_size(12.0)
                        .font_weight(500)
                        .cursor(Cursor::Pointer)
                        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
                        .background(move || i.hovered().then(|| c.get().fill_hover))
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| open.set(!open.get_untracked()))
                        .child(text_bound(
                            move || if open.get() { hide_w.clone() } else { show_w.clone() },
                        )),
                ),
        )
        .child(show(
            move || open.get(),
            move || {
                div()
                    .named("jsx-preview-source")
                    .role(Role::ScrollView)
                    .focusable()
                    .max_height(240.0)
                    .overflow(Overflow::Scroll)
                    .padding(10.0)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().inset)
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .child(text_bound(move || source.get()))
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(n: &JsxNode) -> &str {
        match n {
            JsxNode::Element { tag, .. } => tag,
            _ => "",
        }
    }

    #[test]
    fn a_return_is_extracted_and_waits_until_it_arrives() {
        assert_eq!(extract_jsx("function A() {\n  const x = 1;"), None);
        let j = extract_jsx("function A() {\n  return (\n    <div>hi</div>\n  );\n}");
        assert_eq!(j.as_deref(), Some("<div>hi</div>"));
        assert_eq!(extract_jsx("  <p>x</p>").as_deref(), Some("<p>x</p>"));
    }

    #[test]
    fn streaming_closes_open_tags_and_leaves_out_a_half_written_one() {
        let t = parse_jsx("<div><p>Hello <strong>wor", true).unwrap_or_default();
        assert_eq!(t.len(), 1);
        assert_eq!(tag(&t[0]), "div");
        let t = parse_jsx("<div><p>Hi</p><butt", true).unwrap_or_default();
        let JsxNode::Element { children, .. } = &t[0] else {
            panic!("an element");
        };
        assert_eq!(children.len(), 1, "the cut tag is left out");
    }

    #[test]
    fn a_mismatched_close_names_its_line() {
        let e = parse_jsx("<ul>\n<li>a\n</ul>", false).err();
        assert_eq!(
            e,
            Some(JsxError {
                line: 3,
                message: "Expected </li> but found </ul>".to_owned()
            })
        );
    }

    #[test]
    fn nesting_past_the_limit_is_refused() {
        let deep = "<div>".repeat(MAX_DEPTH.saturating_add(5));
        assert!(parse_jsx(&deep, true).is_err());
    }

    #[test]
    fn expressions_are_values() {
        let t = parse_jsx(
            "<p>{user.name}{ok && <b>yes</b>}{items.map((it) => <i>{it}</i>)}{fetch()}</p>",
            false,
        )
        .unwrap_or_default();
        let JsxNode::Element { children, .. } = &t[0] else {
            panic!("an element");
        };
        assert!(matches!(&children[0], JsxNode::Expr(JsxExpr::Path(p)) if p == &["user", "name"]));
        assert!(matches!(&children[1], JsxNode::Expr(JsxExpr::And(..))));
        assert!(matches!(&children[2], JsxNode::Expr(JsxExpr::Map { item, .. }) if item == "it"));
        assert!(matches!(&children[3], JsxNode::Expr(JsxExpr::Other)));
    }

    #[test]
    fn only_safe_addresses_pass() {
        assert!(safe_link("https://a.dev") && safe_link("mailto:a@b.c") && !safe_link("javascript:alert(1)"));
        assert!(safe_image("data:image/png;base64,xx") && !safe_image("x") && !safe_image("data:text/html,x"));
    }
}
