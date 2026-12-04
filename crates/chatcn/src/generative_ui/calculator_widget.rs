//! Calculator widget: a small tool inside an answer. Sliders and exact number fields on one side drive live results
//! on the other, from formulas the model writes ([`evaluate_formula`]: a small parser, no eval, no globals) or a
//! compute function the app passes, with a breakdown of parts of a whole under the results.
//!
//! The sliders are shadcn's (the arrows step, Page Up and Down take large steps, Home and End go to the ends); the
//! field beside each takes an exact value that Enter commits, snapped to the step and range, and Escape discards.
//! Results update in place in tabular figures; the headline result is announced once adjusting stops (600 ms), not
//! on every step.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Div, Element, Model, Role, Signal, TextField, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, Orientation, button, input, slider};

use crate::agents::parts::{Latest, announcer};
use crate::generative_ui::chart::{ProportionItem, ProportionProps, proportion_bar};
use crate::generative_ui::parts::{F, NumberFormat, card_of, format_number, grouped, title_text};
use crate::theme::{ChatcnHandle, use_chatcn};

/// The longest formula read.
const MAX_FORMULA: usize = 2_000;
/// How deep a formula may nest.
const MAX_DEPTH: usize = 64;

/// Evaluate `formula` with `vars`: numbers, names, `+ - * / % ^` (`^` binds tightest and to the right), parentheses
/// and `min`, `max`, `round`, `floor`, `ceil`, `abs`, `sqrt`, `pow`, `log`, `exp`. An unknown name, a syntax error or
/// a result that is not a finite number is an error saying which.
///
/// ```
/// let vars = [("rate".to_owned(), 6.0)].into();
/// assert_eq!(chatcn::generative_ui::evaluate_formula("rate / 1200 * 100", &vars), Ok(0.5));
/// ```
pub fn evaluate_formula(formula: &str, vars: &BTreeMap<String, f64>) -> Result<f64, String> {
    if formula.len() > MAX_FORMULA {
        return Err("The formula is too long".to_owned());
    }
    let tokens = lex(formula)?;
    let mut p = Parser {
        t: &tokens,
        at: 0,
        vars,
    };
    let v = p.expr(0)?;
    if p.at != tokens.len() {
        return Err(format!("Unexpected {}", p.peek_words()));
    }
    if v.is_finite() {
        Ok(v)
    } else {
        Err("The result is not a number".to_owned())
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Name(String),
    Op(char),
}

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c.is_whitespace() {
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let mut end = i.saturating_add(c.len_utf8());
            while let Some(&(j, d)) = it.peek() {
                if d.is_ascii_digit() || d == '.' || d == '_' {
                    end = j.saturating_add(d.len_utf8());
                    it.next();
                } else {
                    break;
                }
            }
            let text: String = s.get(i..end).unwrap_or_default().replace('_', "");
            out.push(Tok::Num(text.parse().map_err(|_| format!("Bad number {text}"))?));
        } else if c.is_alphabetic() || c == '_' {
            let mut end = i.saturating_add(c.len_utf8());
            while let Some(&(j, d)) = it.peek() {
                if d.is_alphanumeric() || d == '_' {
                    end = j.saturating_add(d.len_utf8());
                    it.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Name(s.get(i..end).unwrap_or_default().to_owned()));
        } else if "+-*/%^(),".contains(c) {
            out.push(Tok::Op(c));
        } else {
            return Err(format!("Unexpected {c}"));
        }
    }
    Ok(out)
}

struct Parser<'a> {
    t: &'a [Tok],
    at: usize,
    vars: &'a BTreeMap<String, f64>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.at)
    }

    fn peek_words(&self) -> String {
        match self.peek() {
            Some(Tok::Num(n)) => n.to_string(),
            Some(Tok::Name(n)) => n.clone(),
            Some(Tok::Op(o)) => o.to_string(),
            None => "end".to_owned(),
        }
    }

    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Tok::Op(op)) {
            self.at = self.at.saturating_add(1);
            true
        } else {
            false
        }
    }

    fn expr(&mut self, depth: usize) -> Result<f64, String> {
        if depth > MAX_DEPTH {
            return Err("The formula nests too deeply".to_owned());
        }
        let mut v = self.term(depth)?;
        loop {
            if self.eat('+') {
                v += self.term(depth)?;
            } else if self.eat('-') {
                v -= self.term(depth)?;
            } else {
                return Ok(v);
            }
        }
    }

    fn term(&mut self, depth: usize) -> Result<f64, String> {
        let mut v = self.unary(depth)?;
        loop {
            if self.eat('*') {
                v *= self.unary(depth)?;
            } else if self.eat('/') {
                v /= self.unary(depth)?;
            } else if self.eat('%') {
                v %= self.unary(depth)?;
            } else {
                return Ok(v);
            }
        }
    }

    fn unary(&mut self, depth: usize) -> Result<f64, String> {
        if depth > MAX_DEPTH {
            return Err("The formula nests too deeply".to_owned());
        }
        if self.eat('-') {
            return Ok(-self.unary(depth.saturating_add(1))?);
        }
        if self.eat('+') {
            return self.unary(depth.saturating_add(1));
        }
        self.power(depth)
    }

    fn power(&mut self, depth: usize) -> Result<f64, String> {
        let base = self.atom(depth)?;
        if self.eat('^') {
            let exp = self.unary(depth.saturating_add(1))?;
            return Ok(base.powf(exp));
        }
        Ok(base)
    }

    fn atom(&mut self, depth: usize) -> Result<f64, String> {
        match self.t.get(self.at).cloned() {
            Some(Tok::Num(n)) => {
                self.at = self.at.saturating_add(1);
                Ok(n)
            }
            Some(Tok::Op('(')) => {
                self.at = self.at.saturating_add(1);
                let v = self.expr(depth.saturating_add(1))?;
                if !self.eat(')') {
                    return Err("Missing )".to_owned());
                }
                Ok(v)
            }
            Some(Tok::Name(name)) => {
                self.at = self.at.saturating_add(1);
                if self.eat('(') {
                    let mut args = Vec::new();
                    if !self.eat(')') {
                        loop {
                            args.push(self.expr(depth.saturating_add(1))?);
                            if self.eat(')') {
                                break;
                            }
                            if !self.eat(',') {
                                return Err("Missing )".to_owned());
                            }
                        }
                    }
                    return call(&name, &args);
                }
                self.vars
                    .get(&name)
                    .copied()
                    .ok_or_else(|| format!("Unknown name {name}"))
            }
            _ => Err(format!("Unexpected {}", self.peek_words())),
        }
    }
}

fn call(name: &str, a: &[f64]) -> Result<f64, String> {
    let one = || match a {
        [x] => Ok(*x),
        _ => Err(format!("{name} takes one value")),
    };
    match name {
        "min" if !a.is_empty() => Ok(a.iter().copied().fold(f64::INFINITY, f64::min)),
        "max" if !a.is_empty() => Ok(a.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        "round" => match a {
            [x] => Ok(x.round()),
            [x, d] => {
                let f = 10_f64.powf(d.round());
                Ok((x * f).round() / f)
            }
            _ => Err("round takes one or two values".to_owned()),
        },
        "floor" => Ok(one()?.floor()),
        "ceil" => Ok(one()?.ceil()),
        "abs" => Ok(one()?.abs()),
        "sqrt" => Ok(one()?.sqrt()),
        "log" => match a {
            [x] => Ok(x.ln()),
            [x, b] => Ok(x.log(*b)),
            _ => Err("log takes one or two values".to_owned()),
        },
        "exp" => Ok(one()?.exp()),
        "pow" => match a {
            [x, y] => Ok(x.powf(*y)),
            _ => Err("pow takes two values".to_owned()),
        },
        _ => Err(format!("Unknown function {name}")),
    }
}

/// One input: a slider and an exact field.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CalculatorInput {
    /// Its name in formulas.
    pub name: String,
    /// Its label.
    pub label: String,
    /// The smallest value.
    pub min: f64,
    /// The largest value.
    pub max: f64,
    /// The step (1 by default).
    pub step: Option<f64>,
    /// The value it starts at (the minimum by default).
    pub default_value: Option<f64>,
    /// How its value is written. Percent inputs hold whole percents (5 is 5%).
    pub format: NumberFormat,
    /// A unit after the value.
    pub unit: Option<String>,
}

// Bounds and steps are finite numbers from a spec or code (JSON has no NaN), so equality is total.
impl Eq for CalculatorInput {}

impl CalculatorInput {
    /// The input `name` labelled `label`, from `min` to `max`.
    #[must_use]
    pub fn new(name: impl Into<String>, label: impl Into<String>, min: f64, max: f64) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            min,
            max,
            step: None,
            default_value: None,
            format: NumberFormat::Number,
            unit: None,
        }
    }

    setters!(step: Option<f64>, default_value: Option<f64>, format: NumberFormat, unit: Option<String>);

    /// `v` snapped to the step from the minimum and kept in range.
    #[must_use]
    pub fn snap(&self, v: f64) -> f64 {
        let (lo, hi) = if self.max >= self.min {
            (self.min, self.max)
        } else {
            (self.max, self.min)
        };
        let step = self.step.filter(|s| *s > 0.0).unwrap_or(1.0);
        let k = ((v - lo) / step).round();
        let snapped = lo + k * step;
        // Ten decimals keep a decimal step (0.5, 0.1) free of float dust.
        let tidy = (snapped * 1e10).round() / 1e10;
        if tidy.is_finite() { tidy.clamp(lo, hi) } else { lo }
    }
}

/// One result.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CalculatorOutput {
    /// Its name, which later formulas may use.
    pub name: String,
    /// Its label.
    pub label: String,
    /// Its formula.
    pub formula: String,
    /// How it is written.
    pub format: NumberFormat,
    /// The headline result.
    pub primary: bool,
    /// A quiet line under it.
    pub hint: Option<String>,
    /// Computed (for later formulas) but not listed.
    pub hidden: bool,
}

impl CalculatorOutput {
    /// The result `name` labelled `label`, from `formula`.
    #[must_use]
    pub fn new(name: impl Into<String>, label: impl Into<String>, formula: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            formula: formula.into(),
            format: NumberFormat::Number,
            primary: false,
            hint: None,
            hidden: false,
        }
    }

    setters!(format: NumberFormat, primary: bool, hint: Option<String>, hidden: bool);
}

/// Code that computes results from the inputs; it wins over formulas for the keys it returns.
#[derive(Clone)]
pub struct CalculatorCompute(Rc<dyn Fn(&Values) -> Values>);

/// Numbers by name: inputs or results.
type Values = BTreeMap<String, f64>;

impl CalculatorCompute {
    /// Compute with `f`.
    pub fn new(f: impl Fn(&BTreeMap<String, f64>) -> BTreeMap<String, f64> + 'static) -> Self {
        Self(Rc::new(f))
    }
}

// The same function is equal to itself; a new one is a change.
impl PartialEq for CalculatorCompute {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for CalculatorCompute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CalculatorCompute")
    }
}

/// What a calculator widget shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CalculatorWidgetProps {
    /// The heading.
    pub title: Option<String>,
    /// The inputs.
    pub inputs: Vec<CalculatorInput>,
    /// The results.
    pub outputs: Vec<CalculatorOutput>,
    /// Parts of a whole under the results: labels and formulas.
    pub breakdown: Vec<(String, String)>,
    /// Code computing results.
    pub compute: Option<CalculatorCompute>,
    /// The currency for money.
    pub currency: String,
    /// The send verb ("Send to agent" by default).
    pub submit_label: Option<String>,
    /// Sends the numbers back: the inputs and the results. Shows the send button.
    pub on_submit: Option<Callback<(Values, Values)>>,
}

impl CalculatorWidgetProps {
    /// A calculator over `inputs` giving `outputs`.
    #[must_use]
    pub fn new(inputs: Vec<CalculatorInput>, outputs: Vec<CalculatorOutput>) -> Self {
        Self {
            inputs,
            outputs,
            ..Self::default()
        }
    }

    setters!(
        title: Option<String>,
        inputs: Vec<CalculatorInput>,
        outputs: Vec<CalculatorOutput>,
        breakdown: Vec<(String, String)>,
        compute: Option<CalculatorCompute>,
        currency: String,
        submit_label: Option<String>,
    );

    /// Set [`on_submit`](Self::on_submit): `f(values, results)`.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(BTreeMap<String, f64>, BTreeMap<String, f64>) + 'static) -> Self {
        self.on_submit = Some(Callback::new(move |(v, r)| f(v, r)));
        self
    }

    /// The inputs as they start: each default, snapped.
    #[must_use]
    pub fn defaults(&self) -> BTreeMap<String, f64> {
        self.inputs
            .iter()
            .map(|i| (i.name.clone(), i.snap(i.default_value.unwrap_or(i.min))))
            .collect()
    }

    /// The results for `values`: formulas in order (each may use the inputs and earlier results), then `compute`
    /// over them. A formula that fails gives no value.
    #[must_use]
    pub fn results(&self, values: &BTreeMap<String, f64>) -> BTreeMap<String, Option<f64>> {
        let mut vars: BTreeMap<String, f64> = self.defaults();
        vars.extend(values.iter().map(|(k, v)| (k.clone(), *v)));
        let coded = self.compute.as_ref().map(|c| (c.0)(&vars)).unwrap_or_default();
        let mut out = BTreeMap::new();
        for o in &self.outputs {
            let v = coded
                .get(&o.name)
                .copied()
                .filter(|v| v.is_finite())
                .or_else(|| evaluate_formula(&o.formula, &vars).ok());
            if let Some(v) = v {
                vars.insert(o.name.clone(), v);
            }
            out.insert(o.name.clone(), v);
        }
        out
    }

    fn words(&self, v: Option<f64>, format: NumberFormat, unit: Option<&str>) -> String {
        let Some(v) = v else {
            return "\u{2014}".to_owned();
        };
        let n = match format {
            // A percent input holds whole percents.
            NumberFormat::Percent => format!("{}%", grouped(v, 2, true)),
            f => format_number(v, f, &self.currency),
        };
        match unit {
            Some(u) => format!("{n} {u}"),
            None => n,
        }
    }
}

/// A calculator being built: the values are the caller's (`values`) or its own (`default_values`).
#[must_use]
pub struct CalculatorWidget {
    props: gui::value::Value<CalculatorWidgetProps>,
    values: Bind<BTreeMap<String, f64>>,
}

/// A calculator widget showing `props` (a value or a closure).
pub fn calculator_widget<M>(props: impl IntoValue<CalculatorWidgetProps, M>) -> CalculatorWidget {
    CalculatorWidget {
        props: props.into_value(),
        values: Bind::default(),
    }
}

impl CalculatorWidget {
    /// The values are the caller's, both ways.
    pub fn values(mut self, values: impl Into<Model<BTreeMap<String, f64>>>) -> Self {
        self.values = self.values.with_model(values);
        self
    }

    /// The values to start at, kept by the calculator (the inputs' defaults fill the rest).
    pub fn default_values(mut self, values: BTreeMap<String, f64>) -> Self {
        self.values = self.values.with_default(values);
        self
    }

    /// Hears each change of the values.
    pub fn on_values_change(mut self, f: impl Into<Callback<BTreeMap<String, f64>>>) -> Self {
        self.values = self.values.on_change(f);
        self
    }
}

impl IntoElement for CalculatorWidget {
    fn into_element(self) -> Element {
        let Self { props, values } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let model = once::use_model(values);
            // The values shown: the model's, the inputs' defaults where it has none, each snapped.
            let current = Computed::new(move || {
                let given = model.get().unwrap_or_default();
                data.with(|p| {
                    p.inputs
                        .iter()
                        .map(|i| {
                            let v = given
                                .get(&i.name)
                                .copied()
                                .unwrap_or_else(|| i.default_value.unwrap_or(i.min));
                            (i.name.clone(), i.snap(v))
                        })
                        .collect::<BTreeMap<String, f64>>()
                })
            });
            let results = Computed::new(move || {
                let v = current.get();
                data.with(|p| {
                    p.results(&v)
                        .into_iter()
                        .map(|(k, v)| (k, v.map(F)))
                        .collect::<BTreeMap<_, _>>()
                })
            });
            let set = move |name: String, v: f64| {
                let mut next = current.get_untracked();
                next.insert(name, v);
                model.set(next);
            };
            // The headline is announced once adjusting stops.
            let heard = Signal::new(String::new());
            let timer: Signal<Option<gui::clock::TimerId>> = Signal::new(None);
            let headline = move || {
                data.with(|p| {
                    let r = results.get();
                    p.outputs.iter().find(|o| o.primary).map(|o| {
                        format!(
                            "{} {}",
                            o.label,
                            p.words(r.get(&o.name).copied().flatten().map(|f| f.0), o.format, None)
                        )
                    })
                })
            };
            let _announce = gui::watch(
                move || headline().unwrap_or_default(),
                move |words: &String, _| {
                    if let Some(t) = timer.get_untracked() {
                        gui::clock::cancel(t);
                    }
                    let words = words.clone();
                    let t = gui::clock::after(Duration::from_millis(600), move || {
                        if heard.is_alive() {
                            heard.set(words.clone());
                        }
                    });
                    timer.set(Some(t));
                },
            );
            let inputs = each(
                move || data.with(|p| p.inputs.clone()),
                |i: &CalculatorInput| i.name.clone(),
                move |row| input_row(c, data, row, current, set),
            );
            let outputs = each(
                move || data.with(|p| p.outputs.iter().filter(|o| !o.hidden).cloned().collect::<Vec<_>>()),
                |o: &CalculatorOutput| o.name.clone(),
                move |row| {
                    let primary = move || row.with_item(|o| o.primary);
                    div()
                        .named("calculator-widget-result")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .child(
                            text_bound(move || row.with_item(|o| o.label.clone()))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        )
                        .child(
                            text_bound(move || {
                                let r = results.get();
                                data.with(|p| {
                                    row.with_item(|o| {
                                        p.words(r.get(&o.name).copied().flatten().map(|f| f.0), o.format, None)
                                    })
                                })
                            })
                            .named("calculator-widget-value")
                            .tabular_nums(true)
                            .font_weight(600)
                            .text_size(move || if primary() { 28.0 } else { 16.0 }),
                        )
                        .child(
                            text_bound(move || row.with_item(|o| o.hint.clone().unwrap_or_default()))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle),
                        )
                },
            );
            let breakdown = show(
                move || data.with(|p| !p.breakdown.is_empty()),
                move || {
                    proportion_bar(move || {
                        let mut vars = current.get();
                        vars.extend(results.get().into_iter().filter_map(|(k, v)| v.map(|f| (k, f.0))));
                        data.with(|p| {
                            ProportionProps::new(
                                p.breakdown
                                    .iter()
                                    .map(|(l, f)| {
                                        ProportionItem::new(l.clone(), evaluate_formula(f, &vars).unwrap_or(0.0))
                                    })
                                    .collect(),
                            )
                            .format(NumberFormat::Currency)
                            .currency(p.currency.clone())
                        })
                    })
                },
            );
            card_of(c, "calculator-widget", || false, 16.0)
                .gap(16.0)
                .child(show(
                    move || data.with(|p| p.title.is_some()),
                    move || {
                        title_text(c, "calculator-widget-title", move || {
                            data.with(|p| p.title.clone().unwrap_or_default())
                        })
                    },
                ))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .gap(24.0)
                        .child(
                            div()
                                .named("calculator-widget-inputs")
                                .flex_grow(1.0)
                                .flex_basis(240.0)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(18.0)
                                .child(inputs),
                        )
                        .child(
                            div()
                                .named("calculator-widget-results")
                                .flex_grow(1.0)
                                .flex_basis(200.0)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(14.0)
                                .padding(14.0)
                                .radius(move || c.get().radius.lg)
                                .background(move || c.get().inset)
                                .child(outputs)
                                .child(breakdown),
                        ),
                )
                .child(show(
                    move || data.with(|p| p.on_submit.is_some()),
                    move || {
                        div().display(Display::Flex).justify_content(Justify::End).child(
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .named("calculator-widget-submit")
                                .into_div()
                                .child(text_bound(move || {
                                    data.with(|p| p.submit_label.clone().unwrap_or_else(|| "Send to agent".to_owned()))
                                }))
                                .on_click(move |_| {
                                    let v = current.get_untracked();
                                    let r: BTreeMap<String, f64> = results
                                        .get_untracked()
                                        .into_iter()
                                        .filter_map(|(k, v)| v.map(|f| (k, f.0)))
                                        .collect();
                                    if let Some(cb) = latest.now(|p| p.on_submit.clone()) {
                                        let _ = cb.call((v, r));
                                    }
                                }),
                        )
                    },
                ))
                .child(announcer("calculator-widget-announcer", move || {
                    let h = heard.get();
                    (!h.is_empty()).then_some(h)
                }))
        })
        .into_element()
    }
}

/// One input: its label and value, a slider, and the exact field (Enter commits snapped, Escape discards).
fn input_row(
    c: ChatcnHandle,
    data: Computed<CalculatorWidgetProps>,
    row: gui::component::Row<CalculatorInput, String>,
    current: Computed<BTreeMap<String, f64>>,
    set: impl Fn(String, f64) + Copy + 'static,
) -> Div {
    let value = move || row.with_item(|i| current.with(|m| m.get(&i.name).copied().unwrap_or(i.min)));
    let words = move || data.with(|p| row.with_item(|i| p.words(Some(value()), i.format, i.unit.as_deref())));
    let field = TextField::new(gui::untrack(|| grouped(value(), 4, true).replace(',', "")));
    // The field follows the value unless it holds a typed value not yet committed.
    let editing = Signal::new(false);
    let _follow = gui::watch(value, move |v: &f64, _| {
        if !editing.get_untracked() {
            field.set_text(grouped(*v, 4, true).replace(',', ""));
        }
    });
    // The slider's thumb follows the value, and a drag or a key on it sets the value.
    let thumb = Signal::new(vec![gui::untrack(value)]);
    let _thumb_follows = gui::watch(value, move |v: &f64, _| {
        if thumb.with_untracked(|t| t.first() != Some(v)) {
            thumb.set(vec![*v]);
        }
    });
    let _thumb_sets = gui::watch(
        move || thumb.get(),
        move |t: &Vec<f64>, _| {
            if let Some(x) = t.first() {
                let (name, x) = gui::untrack(|| row.with_item(|i| (i.name.clone(), i.snap(*x))));
                if gui::untrack(value) != x {
                    set(name, x);
                }
            }
        },
    );
    let commit = move || {
        let typed = field.text();
        editing.set(false);
        match typed.trim().replace(',', "").parse::<f64>() {
            Ok(n) => {
                let (name, v) = row.with_item(|i| (i.name.clone(), i.snap(n)));
                set(name, v);
                field.set_text(grouped(v, 4, true).replace(',', ""));
            }
            Err(_) => field.set_text(grouped(gui::untrack(value), 4, true).replace(',', "")),
        }
    };
    div()
        .named("calculator-widget-input")
        .role(Role::Group)
        .aria_label(move || Some(format!("{}, {}", row.with_item(|i| i.label.clone()), words())))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .gap(8.0)
                .text_size(13.0)
                .child(text_bound(move || row.with_item(|i| i.label.clone())).text_color(move || c.get().fg_muted))
                .child(
                    text_bound(words)
                        .named("calculator-widget-input-value")
                        .tabular_nums(true)
                        .font_weight(500),
                ),
        )
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .child(
                    div().flex_grow(1.0).min_width(0.0).child(
                        slider(Orientation::Horizontal)
                            .named("calculator-widget-slider")
                            .min(move || row.with_item(|i| i.min))
                            .max(move || row.with_item(|i| i.max))
                            .step(move || row.with_item(|i| i.step.filter(|s| *s > 0.0).unwrap_or(1.0)))
                            .model(thumb),
                    ),
                )
                .child(input().named("calculator-widget-field").field(field).map(move |t| {
                    t.aria_label(row.with_item(|i| format!("{}, exact", i.label)))
                        .width(88.0)
                        .tabular_nums(true)
                        .on_key_down(move |ev| {
                            if ev.is(gui::NamedKey::Enter) {
                                commit();
                                true
                            } else if ev.is(gui::NamedKey::Escape) {
                                editing.set(false);
                                field.set_text(grouped(gui::untrack(value), 4, true).replace(',', ""));
                                true
                            } else {
                                if !ev.is(gui::NamedKey::Tab) {
                                    editing.set(true);
                                }
                                false
                            }
                        })
                })),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
    }

    #[test]
    fn formulas_follow_precedence_and_name_their_errors() {
        let v = vars(&[("monthly", 400.0), ("rate", 6.0)]);
        assert_eq!(evaluate_formula("2 + 3 * 4", &v), Ok(14.0));
        assert_eq!(evaluate_formula("2 ^ 3 ^ 2", &v), Ok(512.0));
        assert_eq!(evaluate_formula("-2 ^ 2", &v), Ok(-4.0));
        assert_eq!(evaluate_formula("max(1, monthly, 3) % 7", &v), Ok(1.0));
        assert_eq!(evaluate_formula("round(10 / 3, 2)", &v), Ok(3.33));
        let total = evaluate_formula("monthly * ((1 + rate / 1200) ^ 120 - 1) / (rate / 1200)", &v);
        // 400 a month at 6% for ten years: 400 × ((1.005^120 − 1) / 0.005) = 400 × 163.879.
        assert!(total.clone().is_ok_and(|t| (t - 65_551.6).abs() < 1.0), "{total:?}");
        assert_eq!(evaluate_formula("foo + 1", &v), Err("Unknown name foo".to_owned()));
        assert!(evaluate_formula("1 / 0", &v).is_err());
        assert!(evaluate_formula("(1", &v).is_err());
        assert!(
            evaluate_formula(&"(".repeat(500), &v).is_err(),
            "deep nesting is refused, not overflowed"
        );
        assert!(evaluate_formula("eval(1)", &v).is_err());
    }

    #[test]
    fn values_snap_to_the_step_and_range() {
        let i = CalculatorInput::new("rate", "Rate", 0.0, 10.0).step(Some(0.5));
        assert_eq!(i.snap(5.3), 5.5);
        assert_eq!(i.snap(12.0), 10.0);
        assert_eq!(i.snap(-3.0), 0.0);
        let p = CalculatorWidgetProps::new(
            vec![CalculatorInput::new("a", "A", 0.0, 10.0).default_value(Some(2.0))],
            vec![
                CalculatorOutput::new("b", "B", "a * 2"),
                CalculatorOutput::new("c", "C", "b + 1"),
            ],
        );
        let r = p.results(&p.defaults());
        assert_eq!(
            r.get("c").copied().flatten(),
            Some(5.0),
            "later formulas use earlier results"
        );
    }
}
