//! The Generative UI spec: what a model writes (JSON text, possibly half written, or an A2UI message list) read
//! into a tree of widgets and stacks. Pure and bounded: untrusted text never panics, nests at most
//! [`MAX_DEPTH`] deep and is at most [`MAX_LEN`] bytes.
//!
//! While it streams, a field is kept once it parses, the newest item of an array waits until the next one starts
//! (or the array closes), and a number or literal still being written is left out, so no bar is drawn from `2`
//! of `268`. A string being written is kept as far as it goes.

use std::collections::BTreeSet;

use crate::Json;

/// The longest spec read, in bytes.
pub const MAX_LEN: usize = 512 * 1024;
/// The deepest nesting read.
pub const MAX_DEPTH: usize = 64;

/// What the renderer is given: JSON text (whole, or as far as it has streamed), or a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GenUiInput {
    /// Text, maybe half written.
    Text(String),
    /// A parsed value: a spec, or A2UI.
    Json(Json),
}

impl Default for GenUiInput {
    fn default() -> Self {
        Self::Json(Json::Null)
    }
}

impl From<&str> for GenUiInput {
    fn from(s: &str) -> Self {
        Self::Text(s.to_owned())
    }
}

impl From<String> for GenUiInput {
    fn from(s: String) -> Self {
        Self::Text(s)
    }
}

impl From<Json> for GenUiInput {
    fn from(v: Json) -> Self {
        Self::Json(v)
    }
}

/// How a stack lays out its children.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum StackDirection {
    /// One under another.
    #[default]
    Vertical,
    /// Side by side.
    Horizontal,
}

/// A resolved spec: widgets in stacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GenUiNode {
    /// One widget: its type (`chart`), id and props.
    Widget {
        /// The widget type.
        kind: String,
        /// Its id, when the spec gave one.
        id: Option<String>,
        /// Its props, as written.
        props: Json,
    },
    /// Children laid out together.
    Stack {
        /// Down or across.
        direction: StackDirection,
        /// Space between children, px.
        gap: u32,
        /// A grid of this many columns.
        columns: Option<u32>,
        /// The children.
        children: Vec<GenUiNode>,
    },
    /// Nothing has arrived yet.
    Empty,
    /// The spec cannot be read: why.
    Invalid(String),
}

/// `input` read into a tree. `streaming` reads half-written text as far as it goes; otherwise text must be whole.
#[must_use]
pub fn resolve_gen_ui(input: &GenUiInput, streaming: bool) -> GenUiNode {
    // The one gate every input passes: text by its bytes before it is parsed, a value by the size of its JSON text
    // and its depth before it is read, and what A2UI expands into after it is converted.
    let value = match input {
        GenUiInput::Text(t) if t.len() > MAX_LEN => return GenUiNode::Invalid(too_large()),
        GenUiInput::Text(t) => match parse_json(t, streaming) {
            Ok(Some(v)) => v,
            Ok(None) => return GenUiNode::Empty,
            Err(e) => return GenUiNode::Invalid(e),
        },
        GenUiInput::Json(v) => match within_limits(v) {
            Ok(()) => v.clone(),
            Err(e) => return GenUiNode::Invalid(e),
        },
    };
    let value = if is_a2ui(&value) {
        let spec = from_a2ui(&value).unwrap_or(Json::Null);
        if let Err(e) = within_limits(&spec) {
            return GenUiNode::Invalid(e);
        }
        spec
    } else {
        value
    };
    node(&value, 0)
}

fn too_large() -> String {
    format!("The spec is larger than {} KB", MAX_LEN / 1024)
}

/// Whether `v` nests at most [`MAX_DEPTH`] deep and its JSON text is at most [`MAX_LEN`] bytes. The depth is
/// walked without recursion first, so a hostile value is refused before anything recurses into it.
fn within_limits(v: &Json) -> Result<(), String> {
    let mut stack: Vec<(&Json, usize)> = vec![(v, 0)];
    while let Some((x, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            return Err(format!("The spec nests deeper than {MAX_DEPTH} levels"));
        }
        let deeper = depth.saturating_add(1);
        match x {
            Json::Array(items) => stack.extend(items.iter().map(|i| (i, deeper))),
            Json::Object(o) => stack.extend(o.values().map(|i| (i, deeper))),
            _ => {}
        }
    }
    // The size of the text it is, counted as it is written and stopped as soon as it passes the limit.
    let mut sink = Counted(0);
    match serde_json::to_writer(&mut sink, v) {
        Ok(()) if sink.0 <= MAX_LEN => Ok(()),
        _ => Err(too_large()),
    }
}

/// Counts the bytes written to it and refuses any past [`MAX_LEN`].
struct Counted(usize);

impl std::io::Write for Counted {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(buf.len());
        if self.0 > MAX_LEN {
            return Err(std::io::Error::other("too large"));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn node(v: &Json, depth: usize) -> GenUiNode {
    if depth > MAX_DEPTH {
        return GenUiNode::Invalid(format!("The spec nests deeper than {MAX_DEPTH} levels"));
    }
    let Some(obj) = v.as_object() else {
        return match v {
            Json::Null => GenUiNode::Empty,
            Json::Array(items) => stack(StackDirection::Vertical, 12, None, items, depth),
            _ => GenUiNode::Invalid("A spec is an object with a type".to_owned()),
        };
    };
    let Some(kind) = obj.get("type").and_then(Json::as_str) else {
        return if obj.is_empty() {
            GenUiNode::Empty
        } else {
            GenUiNode::Invalid("type: Required".to_owned())
        };
    };
    let props = obj.get("props").cloned().unwrap_or_else(|| {
        let mut rest = obj.clone();
        rest.remove("type");
        rest.remove("id");
        Json::Object(rest)
    });
    // A wrong shape is said, not read as nothing.
    if !props.is_object() {
        return GenUiNode::Invalid(format!("{kind}: props: Expected an object"));
    }
    if kind == "stack" {
        let read = |k: &str| props.get(k).or_else(|| obj.get(k));
        let direction = match read("direction").and_then(Json::as_str) {
            Some("horizontal" | "row") => StackDirection::Horizontal,
            _ => StackDirection::Vertical,
        };
        let gap = read("gap")
            .and_then(Json::as_u64)
            .and_then(|g| u32::try_from(g.min(64)).ok())
            .unwrap_or(12);
        let columns = read("columns")
            .and_then(Json::as_u64)
            .and_then(|c| u32::try_from(c.clamp(1, 6)).ok());
        let children = match read("children") {
            None | Some(Json::Null) => &[][..],
            Some(Json::Array(items)) => items.as_slice(),
            Some(_) => return GenUiNode::Invalid("stack: children: Expected an array".to_owned()),
        };
        return stack(direction, gap, columns, children, depth);
    }
    GenUiNode::Widget {
        kind: kind.to_owned(),
        id: obj.get("id").and_then(|i| {
            i.as_str()
                .map(str::to_owned)
                .or_else(|| i.as_u64().map(|n| n.to_string()))
        }),
        props,
    }
}

fn stack(direction: StackDirection, gap: u32, columns: Option<u32>, items: &[Json], depth: usize) -> GenUiNode {
    GenUiNode::Stack {
        direction,
        gap,
        columns,
        children: items
            .iter()
            .map(|c| node(c, depth.saturating_add(1)))
            .filter(|n| *n != GenUiNode::Empty)
            .collect(),
    }
}

// ---------------------------------------------------------------- tolerant JSON

/// `text` as JSON. Whole text must parse; streaming text is read as far as it goes (`None` before anything).
pub(crate) fn parse_json(text: &str, streaming: bool) -> Result<Option<Json>, String> {
    let mut p = Partial {
        s: text.as_bytes(),
        at: 0,
    };
    p.ws();
    if p.at >= p.s.len() {
        return if streaming {
            Ok(None)
        } else {
            Err("The spec is empty".to_owned())
        };
    }
    let (v, done) = p.value(0)?;
    p.ws();
    if done && p.at < p.s.len() {
        return Err(format!("Unexpected text after the spec at byte {}", p.at));
    }
    if !done && !streaming {
        return Err("The spec ended before it was complete".to_owned());
    }
    Ok(v)
}

struct Partial<'a> {
    s: &'a [u8],
    at: usize,
}

/// A value read as far as the text goes, and whether it is complete.
type Read = Result<(Option<Json>, bool), String>;

impl Partial<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.at).copied()
    }

    fn bump(&mut self) {
        self.at = self.at.saturating_add(1);
    }

    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.bump();
        }
    }

    fn value(&mut self, depth: usize) -> Read {
        if depth > MAX_DEPTH {
            return Err(format!("The spec nests deeper than {MAX_DEPTH} levels"));
        }
        self.ws();
        match self.peek() {
            None => Ok((None, false)),
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => self.string().map(|(s, done)| (Some(Json::String(s)), done)),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'n') => self.literal("null", Json::Null),
            Some(c) => Err(format!("Unexpected '{}' at byte {}", char::from(c), self.at)),
        }
    }

    fn object(&mut self, depth: usize) -> Read {
        self.bump();
        let mut map = serde_json::Map::new();
        loop {
            self.ws();
            match self.peek() {
                None => return Ok((Some(Json::Object(map)), false)),
                Some(b'}') => {
                    self.bump();
                    return Ok((Some(Json::Object(map)), true));
                }
                Some(b'"') => {}
                Some(c) => return Err(format!("Expected a key, found '{}' at byte {}", char::from(c), self.at)),
            }
            let (key, done) = self.string()?;
            if !done {
                return Ok((Some(Json::Object(map)), false));
            }
            self.ws();
            match self.peek() {
                None => return Ok((Some(Json::Object(map)), false)),
                Some(b':') => self.bump(),
                Some(c) => return Err(format!("Expected ':', found '{}' at byte {}", char::from(c), self.at)),
            }
            let (v, done) = self.value(depth.saturating_add(1))?;
            if let Some(v) = v {
                map.insert(key, v);
            }
            if !done {
                return Ok((Some(Json::Object(map)), false));
            }
            self.ws();
            match self.peek() {
                None => return Ok((Some(Json::Object(map)), false)),
                Some(b',') => self.bump(),
                Some(b'}') => {
                    self.bump();
                    return Ok((Some(Json::Object(map)), true));
                }
                Some(c) => {
                    return Err(format!(
                        "Expected ',' or '}}', found '{}' at byte {}",
                        char::from(c),
                        self.at
                    ));
                }
            }
        }
    }

    fn array(&mut self, depth: usize) -> Read {
        self.bump();
        let mut items = Vec::new();
        loop {
            self.ws();
            match self.peek() {
                None => return Ok((Some(Json::Array(items)), false)),
                Some(b']') => {
                    self.bump();
                    return Ok((Some(Json::Array(items)), true));
                }
                _ => {}
            }
            let (v, done) = self.value(depth.saturating_add(1))?;
            if !done {
                // The item being written waits until the next one starts or the array closes.
                return Ok((Some(Json::Array(items)), false));
            }
            self.ws();
            match self.peek() {
                // Complete, but the text stops here: whether more of it follows is not known yet.
                None => return Ok((Some(Json::Array(items)), false)),
                Some(b',') => {
                    self.bump();
                    items.extend(v);
                }
                Some(b']') => {
                    self.bump();
                    items.extend(v);
                    return Ok((Some(Json::Array(items)), true));
                }
                Some(c) => {
                    return Err(format!(
                        "Expected ',' or ']', found '{}' at byte {}",
                        char::from(c),
                        self.at
                    ));
                }
            }
        }
    }

    /// A string from its opening quote; whether it closed.
    fn string(&mut self) -> Result<(String, bool), String> {
        self.bump();
        let mut out: Vec<u8> = Vec::new();
        loop {
            match self.peek() {
                None => return Ok((String::from_utf8_lossy(&out).into_owned(), false)),
                Some(b'"') => {
                    self.bump();
                    return Ok((String::from_utf8_lossy(&out).into_owned(), true));
                }
                Some(b'\\') => {
                    self.bump();
                    let Some(e) = self.peek() else {
                        return Ok((String::from_utf8_lossy(&out).into_owned(), false));
                    };
                    self.bump();
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => match self.unicode_escape() {
                            Some(ch) => ch,
                            // The escape is cut off: the string stops before it, and the next text finishes it.
                            None => return Ok((String::from_utf8_lossy(&out).into_owned(), false)),
                        },
                        other => char::from(other),
                    };
                    let mut buf = [0_u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                Some(c) => {
                    out.push(c);
                    self.bump();
                }
            }
        }
    }

    /// Four hex digits at `at` as a UTF-16 unit; `None` when the text stops first, `Some(None)` when they are not hex.
    fn hex4(&self, at: usize) -> Option<Option<u16>> {
        let hex = self.s.get(at..at.saturating_add(4))?;
        Some(
            std::str::from_utf8(hex)
                .ok()
                .and_then(|h| u16::from_str_radix(h, 16).ok()),
        )
    }

    /// The character of a `\u` escape whose `u` was just read. A high surrogate joins the `\uDC00`–`\uDFFF` escape
    /// right after it; a surrogate without its other half is U+FFFD (RFC 8259 §7). `None` when the text stops
    /// before the escape (or the pair) is complete.
    fn unicode_escape(&mut self) -> Option<char> {
        let unit = self.hex4(self.at)?;
        self.at = self.at.saturating_add(4);
        let Some(unit) = unit else {
            return Some('\u{fffd}');
        };
        match unit {
            0xD800..=0xDBFF => {
                let next = self.at;
                let rest = self.s.get(next..).unwrap_or(&[]);
                // Not yet known whether a low half follows: wait for more text.
                if rest.len() < 6 && (b"\\u".starts_with(rest) || rest.starts_with(b"\\u")) {
                    return None;
                }
                if !rest.starts_with(b"\\u") {
                    return Some('\u{fffd}');
                }
                match self.hex4(next.saturating_add(2)) {
                    Some(Some(low @ 0xDC00..=0xDFFF)) => {
                        self.at = next.saturating_add(6);
                        let code = 0x1_0000_u32
                            .saturating_add(u32::from(unit).saturating_sub(0xD800).saturating_mul(0x400))
                            .saturating_add(u32::from(low).saturating_sub(0xDC00));
                        Some(char::from_u32(code).unwrap_or('\u{fffd}'))
                    }
                    // The next escape is not a low half: this one stands alone, and that one is read on its own.
                    _ => Some('\u{fffd}'),
                }
            }
            0xDC00..=0xDFFF => Some('\u{fffd}'),
            other => Some(char::from_u32(u32::from(other)).unwrap_or('\u{fffd}')),
        }
    }

    fn number(&mut self) -> Read {
        let start = self.at;
        while matches!(self.peek(), Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
            self.bump();
        }
        if self.peek().is_none() {
            // Still being written: `2` may become `268`.
            return Ok((None, false));
        }
        let text = self
            .s
            .get(start..self.at)
            .and_then(|b| std::str::from_utf8(b).ok())
            .unwrap_or("");
        let n = text
            .parse::<f64>()
            .ok()
            .filter(|f| f.is_finite())
            .ok_or_else(|| format!("'{text}' at byte {start} is not a number"))?;
        let v = text
            .parse::<i64>()
            .ok()
            .map(Json::from)
            .or_else(|| serde_json::Number::from_f64(n).map(Json::Number))
            .unwrap_or(Json::Null);
        Ok((Some(v), true))
    }

    fn literal(&mut self, word: &str, v: Json) -> Read {
        let rest = self.s.get(self.at..).unwrap_or(&[]);
        if rest.starts_with(word.as_bytes()) {
            self.at = self.at.saturating_add(word.len());
            Ok((Some(v), true))
        } else if word.as_bytes().starts_with(rest) {
            self.at = self.s.len();
            Ok((None, false))
        } else {
            Err(format!("Unexpected text at byte {}", self.at))
        }
    }
}

// ---------------------------------------------------------------- A2UI

fn is_a2ui(v: &Json) -> bool {
    match v {
        Json::Array(items) => items.iter().any(|m| {
            ["surfaceUpdate", "dataModelUpdate", "beginRendering"]
                .iter()
                .any(|k| m.get(k).is_some())
        }),
        Json::Object(o) => o.contains_key("components") && !o.contains_key("type"),
        _ => false,
    }
}

/// A2UI (`surfaceUpdate`, `dataModelUpdate` and `beginRendering` messages, or `{ components, root }`) as a chatcn
/// spec: layouts become stacks, `Text` text (`usageHint` headings), `Button` a `button` that sends its action and
/// context, `{ path }` bindings read the data model, and names like `Chart` or `Weather` our widgets. `None` when
/// it has no root.
#[must_use]
pub fn from_a2ui(v: &Json) -> Option<Json> {
    let mut components: Vec<&Json> = Vec::new();
    let mut model = serde_json::Map::new();
    let mut root: Option<String> = None;
    match v {
        Json::Array(messages) => {
            for m in messages {
                if let Some(list) = m.pointer("/surfaceUpdate/components").and_then(Json::as_array) {
                    components.extend(list);
                }
                if let Some(contents) = m.pointer("/dataModelUpdate/contents").and_then(Json::as_array) {
                    for entry in contents {
                        if let Some(key) = entry.get("key").and_then(Json::as_str) {
                            model.insert(key.to_owned(), a2ui_value(entry));
                        }
                    }
                }
                if let Some(r) = m.pointer("/beginRendering/root").and_then(Json::as_str) {
                    root = Some(r.to_owned());
                }
            }
        }
        Json::Object(o) => {
            if let Some(list) = o.get("components").and_then(Json::as_array) {
                components.extend(list);
            }
            if let Some(d) = o.get("dataModel").or_else(|| o.get("data")).and_then(Json::as_object) {
                model.extend(d.clone());
            }
            root = o.get("root").and_then(Json::as_str).map(str::to_owned);
        }
        _ => return None,
    }
    let root = root.or_else(|| {
        components
            .first()
            .and_then(|c| c.get("id"))
            .and_then(Json::as_str)
            .map(str::to_owned)
    })?;
    let a = A2ui {
        components,
        model: Json::Object(model),
    };
    Some(a.build(&root, &mut BTreeSet::new(), 0))
}

/// A data model entry's value: `valueString`, `valueNumber`, `valueBoolean` or `valueMap`.
fn a2ui_value(entry: &Json) -> Json {
    if let Some(v) = entry
        .get("valueString")
        .or_else(|| entry.get("valueNumber"))
        .or_else(|| entry.get("valueBoolean"))
    {
        return v.clone();
    }
    if let Some(list) = entry.get("valueMap").and_then(Json::as_array) {
        let mut m = serde_json::Map::new();
        for e in list {
            if let Some(k) = e.get("key").and_then(Json::as_str) {
                m.insert(k.to_owned(), a2ui_value(e));
            }
        }
        return Json::Object(m);
    }
    entry.get("value").cloned().unwrap_or(Json::Null)
}

struct A2ui<'a> {
    components: Vec<&'a Json>,
    model: Json,
}

impl A2ui<'_> {
    fn find(&self, id: &str) -> Option<(String, &Json)> {
        // Updates apply in order, so the latest definition of an id is the one that holds.
        let c = self
            .components
            .iter()
            .rev()
            .find(|c| c.get("id").and_then(Json::as_str) == Some(id))?;
        let (name, props) = c.get("component")?.as_object()?.iter().next()?;
        Some((name.clone(), props))
    }

    /// A bound value: `{ literalString }`, `{ literalNumber }`, `{ literalBoolean }`, `{ path }`, or as written.
    fn bound(&self, v: &Json) -> Json {
        if let Some(o) = v.as_object() {
            for k in ["literalString", "literalNumber", "literalBoolean", "literal"] {
                if let Some(x) = o.get(k) {
                    return x.clone();
                }
            }
            if let Some(path) = o.get("path").and_then(Json::as_str) {
                let pointer = if path.starts_with('/') {
                    path.to_owned()
                } else {
                    format!("/{path}")
                };
                return self.model.pointer(&pointer).cloned().unwrap_or(Json::Null);
            }
            if o.len() == 1 && o.contains_key("explicitList") {
                return v.clone();
            }
            return Json::Object(o.iter().map(|(k, x)| (k.clone(), self.bound(x))).collect());
        }
        match v {
            Json::Array(items) => Json::Array(items.iter().map(|x| self.bound(x)).collect()),
            other => other.clone(),
        }
    }

    fn child_ids(props: &Json) -> Vec<String> {
        let list = props
            .pointer("/children/explicitList")
            .or_else(|| props.get("children"));
        let mut ids: Vec<String> = list
            .and_then(Json::as_array)
            .map(|l| l.iter().filter_map(|i| i.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        if let Some(c) = props.get("child").and_then(Json::as_str) {
            ids.push(c.to_owned());
        }
        ids
    }

    fn text_of(&self, id: &str, seen: &mut BTreeSet<String>, depth: usize) -> Option<String> {
        let built = self.build(id, seen, depth);
        built.pointer("/props/text").and_then(Json::as_str).map(str::to_owned)
    }

    fn build(&self, id: &str, seen: &mut BTreeSet<String>, depth: usize) -> Json {
        // A cycle or a runaway tree ends here rather than looping.
        if depth > MAX_DEPTH || !seen.insert(id.to_owned()) {
            return Json::Null;
        }
        let Some((name, props)) = self.find(id) else {
            return Json::Null;
        };
        let deeper = depth.saturating_add(1);
        let out = match name.as_str() {
            "Column" | "Row" | "List" | "Card" => {
                let children: Vec<Json> = Self::child_ids(props)
                    .iter()
                    .map(|c| self.build(c, seen, deeper))
                    .filter(|c| !c.is_null())
                    .collect();
                let direction = if name == "Row" { "horizontal" } else { "vertical" };
                serde_json::json!({ "type": "stack", "id": id, "direction": direction, "children": children })
            }
            "Text" | "Heading" => {
                let text = props.get("text").map(|t| self.bound(t)).unwrap_or(Json::Null);
                let hint = props.get("usageHint").and_then(Json::as_str).unwrap_or("body");
                let variant = match hint {
                    "h1" | "h2" | "h3" => "heading",
                    "h4" | "h5" => "title",
                    "caption" => "caption",
                    _ => "body",
                };
                serde_json::json!({ "type": "text", "id": id, "props": { "text": text, "variant": variant } })
            }
            "Button" => {
                let label = Self::child_ids(props)
                    .first()
                    .and_then(|c| self.text_of(c, seen, deeper))
                    .or_else(|| {
                        props
                            .get("label")
                            .map(|l| self.bound(l))
                            .and_then(|l| l.as_str().map(str::to_owned))
                    })
                    .unwrap_or_else(|| "Continue".to_owned());
                let action = props.pointer("/action/name").cloned().unwrap_or(Json::Null);
                let mut payload = serde_json::Map::new();
                if let Some(ctx) = props.pointer("/action/context").and_then(Json::as_array) {
                    for e in ctx {
                        if let (Some(k), Some(v)) = (e.get("key").and_then(Json::as_str), e.get("value")) {
                            payload.insert(k.to_owned(), self.bound(v));
                        }
                    }
                }
                serde_json::json!({
                    "type": "button", "id": id,
                    "props": { "label": label, "action": action, "payload": payload }
                })
            }
            other => {
                let kind = a2ui_kind(other);
                serde_json::json!({ "type": kind, "id": id, "props": self.bound(props) })
            }
        };
        seen.remove(id);
        out
    }
}

/// An A2UI component name as one of our widget types (`WeatherCard` and `Weather` are `weather`).
fn a2ui_kind(name: &str) -> String {
    let loose: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect();
    let kind = match loose.as_str() {
        "chart" | "barchart" | "linechart" | "areachart" | "piechart" => "chart",
        "stat" | "statcard" | "metric" | "kpi" => "stat",
        "stats" | "statgroup" | "metrics" => "stats",
        "comparison" | "comparisontable" | "compare" => "comparison",
        "form" | "formwidget" => "form",
        "calculator" | "calculatorwidget" => "calculator",
        "carousel" | "cardcarousel" => "carousel",
        "map" | "mapplaceholder" => "map",
        "weather" | "weathercard" => "weather",
        "timeline" | "timelinewidget" => "timeline",
        "confirmation" | "confirmationcard" | "confirm" => "confirmation",
        _ => return loose,
    };
    kind.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn streamed(t: &str) -> Json {
        parse_json(t, true).ok().flatten().unwrap_or(Json::Null)
    }

    #[test]
    fn a_number_being_written_is_left_out_and_the_newest_item_waits() {
        assert_eq!(streamed(r#"{"a": 26"#), serde_json::json!({}));
        assert_eq!(streamed(r#"{"a": 268,"#), serde_json::json!({ "a": 268 }));
        assert_eq!(
            streamed(r#"{"d": [{"v": 1}, {"v": 2"#),
            serde_json::json!({ "d": [{ "v": 1 }] })
        );
        assert_eq!(streamed(r#"{"d": [1, 2"#), serde_json::json!({ "d": [1] }));
        assert_eq!(streamed(r#"{"d": [1, 2]"#), serde_json::json!({ "d": [1, 2] }));
        assert_eq!(streamed(r#"{"t": "CI bui"#), serde_json::json!({ "t": "CI bui" }));
        assert_eq!(streamed(r#"{"ok": tr"#), serde_json::json!({}));
    }

    #[test]
    fn hostile_text_is_refused_not_panicked_on() {
        let deep = "[".repeat(10_000);
        assert!(parse_json(&deep, true).is_err());
        assert!(parse_json(&deep, false).is_err());
        assert!(parse_json(r#"{"a" 1}"#, false).is_err());
        assert!(parse_json(r#"{"a": 1"#, false).is_err());
        assert!(parse_json("\"\\u12", true).is_ok());
        assert!(matches!(
            resolve_gen_ui(&GenUiInput::Text("x".repeat(MAX_LEN + 1)), false),
            GenUiNode::Invalid(_)
        ));
    }

    #[test]
    fn a2ui_cycles_end_and_bindings_read_the_model() {
        let v = serde_json::json!({
            "root": "a",
            "dataModel": { "city": "Lisbon" },
            "components": [
                { "id": "a", "component": { "Column": { "children": { "explicitList": ["b", "a"] } } } },
                { "id": "b", "component": { "Text": { "text": { "path": "/city" }, "usageHint": "h2" } } }
            ]
        });
        let spec = from_a2ui(&v).unwrap_or(Json::Null);
        assert_eq!(
            spec.pointer("/children/0/props/text"),
            Some(&serde_json::json!("Lisbon"))
        );
        assert_eq!(
            spec.pointer("/children/0/props/variant"),
            Some(&serde_json::json!("heading"))
        );
        assert_eq!(
            spec.pointer("/children").and_then(Json::as_array).map(Vec::len),
            Some(1)
        );
    }
}
