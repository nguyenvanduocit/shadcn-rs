//! Math: a TeX formula, inline or display. `gui` has no TeX layout engine (KaTeX's job on the web), so the formula
//! is read into a small typed tree ([`MathNode`], [`parse_tex`]) and drawn with what `gui` lays out: runs of
//! symbols, fractions as a column over a rule, roots under a bar, scripts at a smaller size. A caller with a
//! better layout passes its own tree ([`MathProps::expr`]).
//!
//! While the formula streams its source holds the space; TeX it cannot read shows its source with a message, never
//! a half-drawn formula. The formula is a `math` node named by its source, so a reader hears it.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Div, Element, Role, div, text, text_bound};

use crate::content::code_block::copy_button;
use crate::hooks::copy::use_copy;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A formula read from TeX.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MathNode {
    /// Letters (set italic) or other symbols.
    Symbols(String),
    /// Upright words: `\text{…}`, `\operatorname{…}`, `\sin`.
    Roman(String),
    /// Bold: `\mathbf{…}`.
    Bold(Box<MathNode>),
    /// A run of nodes.
    Row(Vec<MathNode>),
    /// `\frac{a}{b}`.
    Frac(Box<MathNode>, Box<MathNode>),
    /// `\sqrt[n]{x}`.
    Sqrt(Box<MathNode>, Option<Box<MathNode>>),
    /// A base with a subscript and a superscript, either optional.
    Scripts {
        /// What the scripts sit on.
        base: Box<MathNode>,
        /// Below right.
        sub: Option<Box<MathNode>>,
        /// Above right.
        sup: Option<Box<MathNode>>,
    },
    /// A large operator (∑, ∏, ∫).
    Op(String),
    /// A space.
    Space,
}

/// Why TeX could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TexError(pub String);

impl std::fmt::Display for TexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Read `tex` (no delimiters) into a formula.
///
/// # Errors
/// An unknown command, an unbalanced brace or a script with nothing to sit on.
pub fn parse_tex(tex: &str) -> Result<MathNode, TexError> {
    let chars: Vec<char> = tex.chars().collect();
    let mut p = Parser { chars, at: 0, depth: 0 };
    let row = p.row(None)?;
    if p.at < p.chars.len() {
        return Err(TexError("An unmatched closing brace.".to_owned()));
    }
    Ok(row)
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        self.at = self.at.saturating_add(1);
        c
    }

    /// Nodes up to `end` (a closing brace or bracket) or the end.
    fn row(&mut self, end: Option<char>) -> Result<MathNode, TexError> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > 64 {
            return Err(TexError("The formula nests too deeply.".to_owned()));
        }
        let mut nodes: Vec<MathNode> = Vec::new();
        loop {
            match self.peek() {
                None => {
                    if end.is_some() {
                        return Err(TexError("A brace is never closed.".to_owned()));
                    }
                    break;
                }
                Some(c) if Some(c) == end => {
                    self.at = self.at.saturating_add(1);
                    break;
                }
                Some('}') => return Err(TexError("An unmatched closing brace.".to_owned())),
                // Math mode ignores the spaces between symbols; the operators carry their own.
                Some(c) if c.is_whitespace() => self.at = self.at.saturating_add(1),
                Some(c @ ('^' | '_')) => {
                    self.at = self.at.saturating_add(1);
                    let script = self.atom()?;
                    let base = nodes
                        .pop()
                        .ok_or_else(|| TexError(format!("`{c}` has nothing to sit on.")))?;
                    let (base, mut sub, mut sup) = match base {
                        MathNode::Scripts { base, sub, sup } => (base, sub, sup),
                        other => (Box::new(other), None, None),
                    };
                    if c == '^' {
                        sup = Some(Box::new(script));
                    } else {
                        sub = Some(Box::new(script));
                    }
                    nodes.push(MathNode::Scripts { base, sub, sup });
                }
                Some(_) => {
                    let n = self.atom()?;
                    nodes.push(n);
                }
            }
        }
        self.depth = self.depth.saturating_sub(1);
        Ok(match nodes.len() {
            1 => nodes.pop().unwrap_or(MathNode::Row(Vec::new())),
            _ => MathNode::Row(nodes),
        })
    }

    /// One argument, counted against the nesting limit: `\mathbf\mathbf…` or `\sqrt\sqrt…` nest without a group.
    fn atom(&mut self) -> Result<MathNode, TexError> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > 64 {
            return Err(TexError("The formula nests too deeply.".to_owned()));
        }
        let out = self.atom_inner();
        self.depth = self.depth.saturating_sub(1);
        out
    }

    /// One argument: a group, a command or a character.
    fn atom_inner(&mut self) -> Result<MathNode, TexError> {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at = self.at.saturating_add(1);
        }
        match self.bump() {
            None => Err(TexError("The formula ends where an argument should be.".to_owned())),
            Some('{') => self.row(Some('}')),
            Some('\\') => self.command(),
            Some(c) if c.is_whitespace() => Ok(MathNode::Space),
            Some(c) => Ok(MathNode::Symbols(c.to_string())),
        }
    }

    fn word(&mut self) -> String {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() {
                name.push(c);
                self.at = self.at.saturating_add(1);
            } else {
                break;
            }
        }
        if name.is_empty()
            && let Some(c) = self.bump()
        {
            name.push(c);
        }
        name
    }

    /// The raw text of a braced argument.
    fn raw(&mut self) -> Result<String, TexError> {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at = self.at.saturating_add(1);
        }
        if self.bump() != Some('{') {
            return Err(TexError("A text argument needs braces.".to_owned()));
        }
        let mut depth = 1_usize;
        let mut out = String::new();
        while let Some(c) = self.bump() {
            match c {
                '{' => depth = depth.saturating_add(1),
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Ok(out);
                    }
                }
                _ => {}
            }
            out.push(c);
        }
        Err(TexError("A brace is never closed.".to_owned()))
    }

    fn command(&mut self) -> Result<MathNode, TexError> {
        let name = self.word();
        if let Some(s) = symbol(&name) {
            return Ok(MathNode::Symbols(s.to_owned()));
        }
        if let Some(op) = large(&name) {
            return Ok(MathNode::Op(op.to_owned()));
        }
        if ROMAN.contains(&name.as_str()) {
            return Ok(MathNode::Roman(name));
        }
        match name.as_str() {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let num = self.atom()?;
                let den = self.atom()?;
                Ok(MathNode::Frac(Box::new(num), Box::new(den)))
            }
            "sqrt" => {
                let index = if self.peek() == Some('[') {
                    self.at = self.at.saturating_add(1);
                    Some(Box::new(self.row(Some(']'))?))
                } else {
                    None
                };
                Ok(MathNode::Sqrt(Box::new(self.atom()?), index))
            }
            "text" | "mathrm" | "operatorname" | "textrm" | "mathit" => Ok(MathNode::Roman(self.raw()?)),
            "mathbf" | "boldsymbol" | "bm" => Ok(MathNode::Bold(Box::new(self.atom()?))),
            "mathbb" => {
                let raw = self.raw()?;
                Ok(MathNode::Symbols(raw.chars().map(double_struck).collect()))
            }
            "hat" | "bar" | "vec" | "tilde" | "dot" | "overline" => {
                let mark = match name.as_str() {
                    "hat" => '\u{302}',
                    "bar" | "overline" => '\u{304}',
                    "vec" => '\u{20d7}',
                    "tilde" => '\u{303}',
                    _ => '\u{307}',
                };
                let inner = self.atom()?;
                Ok(MathNode::Symbols(format!("{}{mark}", to_text(&inner))))
            }
            "left" | "right" | "big" | "Big" | "bigg" | "Bigg" | "displaystyle" | "limits" => {
                if matches!(name.as_str(), "left" | "right") {
                    let delim = self.word();
                    let shown = match delim.as_str() {
                        "." => String::new(),
                        "langle" => "⟨".to_owned(),
                        "rangle" => "⟩".to_owned(),
                        "lbrace" => "{".to_owned(),
                        "rbrace" => "}".to_owned(),
                        "|" => "‖".to_owned(),
                        other => other.to_owned(),
                    };
                    return Ok(MathNode::Symbols(shown));
                }
                Ok(MathNode::Row(Vec::new()))
            }
            "," | ":" | ";" | " " | "quad" | "qquad" | "!" => Ok(MathNode::Space),
            "{" | "}" | "%" | "$" | "&" | "#" | "_" => Ok(MathNode::Symbols(name)),
            "\\" => Ok(MathNode::Space),
            other => Err(TexError(format!("\\{other} is not a command this renderer knows."))),
        }
    }
}

/// Upright function names.
const ROMAN: &[&str] = &[
    "sin", "cos", "tan", "log", "ln", "exp", "max", "min", "lim", "sup", "inf", "det", "arg", "deg", "dim", "gcd",
    "softmax", "argmax", "argmin", "Pr",
];

fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "phi" | "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "cdot" => "·",
        "times" => "×",
        "div" => "÷",
        "pm" => "±",
        "mp" => "∓",
        "leq" | "le" => "≤",
        "geq" | "ge" => "≥",
        "neq" | "ne" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "propto" => "∝",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "to" | "rightarrow" => "→",
        "leftarrow" => "←",
        "Rightarrow" | "implies" => "⇒",
        "Leftrightarrow" | "iff" => "⇔",
        "mapsto" => "↦",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "cup" => "∪",
        "cap" => "∩",
        "forall" => "∀",
        "exists" => "∃",
        "top" => "⊤",
        "perp" => "⊥",
        "ldots" | "dots" => "…",
        "cdots" => "⋯",
        "langle" => "⟨",
        "rangle" => "⟩",
        "|" | "Vert" => "‖",
        "circ" => "∘",
        "star" => "⋆",
        "ell" => "ℓ",
        "prime" => "′",
        "lvert" | "rvert" | "vert" | "mid" => "|",
        _ => return None,
    })
}

fn large(name: &str) -> Option<&'static str> {
    Some(match name {
        "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "oint" => "∮",
        "bigcup" => "⋃",
        "bigcap" => "⋂",
        _ => return None,
    })
}

fn double_struck(c: char) -> char {
    match c {
        'R' => 'ℝ',
        'N' => 'ℕ',
        'Z' => 'ℤ',
        'Q' => 'ℚ',
        'C' => 'ℂ',
        'E' => '𝔼',
        'P' => 'ℙ',
        other => other,
    }
}

/// A formula as one line of text (`a/b`, `x²`): for prose, copy and the reader.
#[must_use]
pub fn to_text(node: &MathNode) -> String {
    match node {
        MathNode::Symbols(s) | MathNode::Roman(s) | MathNode::Op(s) => s.clone(),
        MathNode::Bold(n) => to_text(n),
        MathNode::Row(ns) => ns.iter().map(to_text).collect(),
        MathNode::Frac(a, b) => format!("{}/{}", wrapped(a), wrapped(b)),
        MathNode::Sqrt(x, None) => format!("√{}", wrapped(x)),
        MathNode::Sqrt(x, Some(n)) => format!("{}√{}", script(n, SUPERSCRIPT, '^'), wrapped(x)),
        MathNode::Scripts { base, sub, sup } => {
            let mut s = to_text(base);
            if let Some(sub) = sub {
                s.push_str(&script(sub, SUBSCRIPT, '_'));
            }
            if let Some(sup) = sup {
                s.push_str(&script(sup, SUPERSCRIPT, '^'));
            }
            s
        }
        MathNode::Space => " ".to_owned(),
    }
}

fn wrapped(n: &MathNode) -> String {
    let t = to_text(n);
    if t.chars().count() > 1 { format!("({t})") } else { t }
}

const SUPERSCRIPT: &[(char, char)] = &[
    ('0', '⁰'),
    ('1', '¹'),
    ('2', '²'),
    ('3', '³'),
    ('4', '⁴'),
    ('5', '⁵'),
    ('6', '⁶'),
    ('7', '⁷'),
    ('8', '⁸'),
    ('9', '⁹'),
    ('+', '⁺'),
    ('-', '⁻'),
    ('n', 'ⁿ'),
    ('i', 'ⁱ'),
    ('T', 'ᵀ'),
    ('⊤', 'ᵀ'),
];
const SUBSCRIPT: &[(char, char)] = &[
    ('0', '₀'),
    ('1', '₁'),
    ('2', '₂'),
    ('3', '₃'),
    ('4', '₄'),
    ('5', '₅'),
    ('6', '₆'),
    ('7', '₇'),
    ('8', '₈'),
    ('9', '₉'),
    ('+', '₊'),
    ('-', '₋'),
    ('i', 'ᵢ'),
    ('j', 'ⱼ'),
    ('k', 'ₖ'),
    ('n', 'ₙ'),
    ('t', 'ₜ'),
];

fn script(n: &MathNode, table: &[(char, char)], mark: char) -> String {
    let t = to_text(n);
    let mapped: Option<String> = t
        .chars()
        .map(|c| table.iter().find(|(a, _)| *a == c).map(|(_, b)| *b))
        .collect();
    mapped.unwrap_or_else(|| format!("{mark}{}", wrapped(n)))
}

/// What a math formula shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct MathProps {
    /// TeX without delimiters.
    pub tex: Value<String>,
    /// A centred block, with Copy LaTeX; inline otherwise.
    pub display: Value<bool>,
    /// The source holds the space until the formula is complete.
    pub streaming: Value<bool>,
    /// Copy LaTeX on display math; on by default.
    pub copyable: Value<bool>,
    /// A formula laid out by the caller; read from `tex` when `None`.
    pub expr: Value<Option<MathNode>>,
}

impl Default for MathProps {
    fn default() -> Self {
        Self {
            tex: Value::Fixed(String::new()),
            display: Value::Fixed(false),
            streaming: Value::Fixed(false),
            copyable: Value::Fixed(true),
            expr: Value::Fixed(None),
        }
    }
}

impl MathProps {
    value_setters!(
        /// Set [`tex`](Self::tex): a value or a closure.
        tex: String,
        /// Set [`display`](Self::display): a value or a closure.
        display: bool,
        /// Set [`streaming`](Self::streaming): a value or a closure.
        streaming: bool,
        /// Set [`copyable`](Self::copyable): a value or a closure.
        copyable: bool,
        /// Set [`expr`](Self::expr): a value or a closure.
        expr: Option<MathNode>,
    );
}

/// What the formula area shows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Shown {
    Source,
    Formula(MathNode),
    Error(String),
}

/// A formula: `math(MathProps::default().display(true).tex(r"\frac{a}{b}".to_owned()))`.
#[must_use]
pub fn math(props: MathProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let MathProps {
            tex,
            display,
            streaming,
            copyable,
            expr,
        } = props;
        let source = tex.clone();
        let shown = gui::Computed::new(move || {
            if crate::read(&streaming) {
                return Shown::Source;
            }
            match crate::read(&expr) {
                Some(n) => Shown::Formula(n),
                None => match parse_tex(&crate::read(&tex)) {
                    Ok(n) => Shown::Formula(n),
                    Err(e) => Shown::Error(e.0),
                },
            }
        });
        let is_display = display.clone();
        let copier = use_copy();
        let copy_source = source.clone();
        let label_source = source.clone();
        let area = div()
            .named("math")
            .role(Role::Math)
            .aria_label(move || Some(crate::read(&label_source)))
            .display(Display::Flex)
            .align_items(Align::Center)
            .child(dynamic_view(
                move || shown.get(),
                move |s| match s {
                    Shown::Source => source_view(c, "math-source", source.clone()),
                    // A wrapper, so the formula's own outer part (`math-frac`) keeps its name.
                    Shown::Formula(n) => div()
                        .named("math-formula")
                        .display(Display::Flex)
                        .child(node_view(c, n, 1.0)),
                    Shown::Error(why) => {
                        let why = why.clone();
                        div()
                            .named("math-error")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .child(source_view(c, "math-source", source.clone()))
                            .child(text(why).text_size(12.0).text_color(move || c.get().fg_muted))
                    }
                },
            ));
        let copy_display = display;
        dynamic_view(
            move || crate::read(&is_display),
            move |block| {
                if *block {
                    let copy_source = copy_source.clone();
                    let copyable = copyable.clone();
                    let copy_display = copy_display.clone();
                    div()
                        .named("math-display")
                        .position(Position::Relative)
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .min_height(44.0)
                        .padding_y(8.0)
                        .padding_x(36.0)
                        .text_size(18.0)
                        .child(area.clone())
                        .child(show(
                            move || crate::read(&copyable) && crate::read(&copy_display),
                            move || {
                                let copy_source = copy_source.clone();
                                div().position(Position::Absolute).top(4.0).right(0.0).child(
                                    copy_button(c, copier, move || crate::read(&copy_source)).aria_label(move || {
                                        Some(if copier.copied() { "Copied" } else { "Copy LaTeX" }.to_owned())
                                    }),
                                )
                            },
                        ))
                } else {
                    div().named("math-inline").inline(true).child(area.clone())
                }
            },
        )
    })
    .into_element()
}

/// The source in mono, muted: what holds the space while it streams or when it cannot be read.
fn source_view(c: ChatcnHandle, name: &'static str, tex: Value<String>) -> Div {
    div()
        .named(name)
        .font_family(move || c.mono())
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
        .child(text_bound(move || crate::read(&tex)))
}

/// A node drawn at `scale` of the surrounding size.
fn node_view(c: ChatcnHandle, n: &MathNode, scale: f32) -> Div {
    let row = || div().display(Display::Flex).align_items(Align::Center).flex_shrink(0.0);
    match n {
        MathNode::Symbols(s) => {
            let italic = s.chars().all(char::is_alphabetic) && s.chars().all(|ch| ch.is_ascii() || ch.is_lowercase());
            let operator = s.chars().count() == 1 && s.chars().all(|ch| "+-=<>±∓×÷·≤≥≠≈≡∼∝→←⇒⇔↦∈∉⊂⊆∪∩".contains(ch));
            row()
                .when(operator, |d| d.padding_x(4.0))
                .child(text(s.clone()).italic(italic))
        }
        MathNode::Roman(s) => row().child(text(s.clone())).padding_x(2.0),
        MathNode::Bold(inner) => node_view(c, inner, scale).font_weight(700),
        MathNode::Op(s) => row().child(text(s.clone()).text_size(22.0 * scale)).padding_x(2.0),
        MathNode::Space => row().width(5.0),
        MathNode::Row(ns) => row().children(ns.iter().map(|n| node_view(c, n, scale))),
        MathNode::Frac(a, b) => div()
            .named("math-frac")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Center)
            .padding_x(2.0)
            .text_size(14.0 * scale)
            .child(node_view(c, a, scale * 0.85))
            .child(
                div()
                    .align_self(Align::Stretch)
                    .height(1.0)
                    .margin_y(1.0)
                    .background(move || c.get().fg),
            )
            .child(node_view(c, b, scale * 0.85)),
        MathNode::Sqrt(x, index) => row()
            .named("math-sqrt")
            .child(index.as_ref().map(|i| node_view(c, i, scale * 0.6).margin_bottom(8.0)))
            .child(text("√"))
            .child(
                node_view(c, x, scale)
                    .border_top(1.0)
                    .border_color(move || c.get().fg)
                    .padding_x(1.0),
            ),
        MathNode::Scripts { base, sub, sup } => row().child(node_view(c, base, scale)).child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .justify_content(Justify::Center)
                .text_size(11.0 * scale.max(0.8))
                .child(
                    sup.as_ref()
                        .map_or_else(|| row().height(8.0), |s| node_view(c, s, scale * 0.7).named("math-sup")),
                )
                .child(
                    sub.as_ref()
                        .map_or_else(|| row().height(8.0), |s| node_view(c, s, scale * 0.7).named("math-sub")),
                ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tex_reads_fractions_roots_and_scripts() {
        let n = parse_tex(r"\frac{QK^{\top}}{\sqrt{d_k}}").expect("valid");
        assert_eq!(to_text(&n), "(QKᵀ)/(√(dₖ))");
        assert_eq!(to_text(&parse_tex("x^2 + y^2").expect("valid")), "x²+y²");
        assert_eq!(to_text(&parse_tex(r"\alpha \leq \beta").expect("valid")), "α≤β");
    }

    #[test]
    fn deep_tex_is_refused_not_overflowed() {
        for deep in [
            "{".repeat(10_000),
            "\\mathbf".repeat(10_000),
            "\\sqrt".repeat(10_000),
            "x^{".repeat(10_000),
            "\\frac{".repeat(10_000),
        ] {
            assert!(parse_tex(&deep).is_err(), "too deep is an error, not a crash");
        }
    }

    #[test]
    fn invalid_tex_says_why() {
        assert!(parse_tex(r"\frac{a}{b").is_err());
        assert!(parse_tex(r"\nosuchcommand x").is_err());
        assert!(parse_tex("^2").is_err());
        assert!(parse_tex("a}").is_err());
    }
}
