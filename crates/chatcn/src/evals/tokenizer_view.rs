//! Tokenizer view: text split into tokens with every boundary drawn, ids on demand, and the count of each tokenizer
//! side by side. Tokenizers are a radio group with a count bar each; the token panel is a list box with one tab stop
//! whose arrow keys walk the tokens (mirrored in right to left text) and name the active one. Spaces show as faint
//! dots and line breaks as a return glyph, so boundaries read without colour.
//!
//! A [`Tokenizer`] wraps any encoder; [`fixture_tokenizer`] is a deterministic stand-in for demos and tests.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, NamedKey, Role, Signal, TextField, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::data::parts::{chart_color, group_number, now, px32};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One token of an encoded text.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct TokenSpan {
    /// Its vocabulary id.
    pub id: u32,
    /// Its text as shown (a byte fallback shows as `<0xNN>`).
    pub text: String,
    /// Its first byte in the source text.
    pub start: usize,
    /// One past its last byte.
    pub end: usize,
}

impl TokenSpan {
    /// Token `id` showing `text` over bytes `start..end`.
    #[must_use]
    pub fn new(id: u32, text: impl Into<String>, start: usize, end: usize) -> Self {
        Self {
            id,
            text: text.into(),
            start,
            end,
        }
    }
}

/// An encoder.
pub type Encode = Rc<dyn Fn(&str) -> Vec<TokenSpan>>;

/// A tokenizer: a name and an encoder.
#[derive(Clone)]
#[non_exhaustive]
pub struct Tokenizer {
    /// Stable id.
    pub id: String,
    /// Shown name.
    pub label: String,
    /// A line under the name, such as the vocabulary size.
    pub detail: Option<String>,
    /// The encoder.
    pub encode: Encode,
}

impl std::fmt::Debug for Tokenizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokenizer")
            .field("id", &self.id)
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Tokenizer {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.label == other.label
            && self.detail == other.detail
            && Rc::ptr_eq(&self.encode, &other.encode)
    }
}

impl Tokenizer {
    /// `label` encoding with `encode`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        encode: impl Fn(&str) -> Vec<TokenSpan> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
            encode: Rc::new(encode),
        }
    }
    setters!(detail: Option<String>);
}

/// How a [`fixture_tokenizer`] splits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct FixtureRules {
    /// Words up to this many characters (with their leading space) stay whole.
    pub whole: usize,
    /// Longer words split into pieces this long.
    pub piece: usize,
    /// Characters outside ASCII spell byte by byte.
    pub byte_fallback: bool,
    /// The vocabulary size ids fall under.
    pub vocab: u32,
}

impl FixtureRules {
    /// The rules.
    #[must_use]
    pub const fn new(whole: usize, piece: usize, byte_fallback: bool, vocab: u32) -> Self {
        Self {
            whole,
            piece,
            byte_fallback,
            vocab,
        }
    }
}

fn fnv(s: &str) -> u32 {
    s.bytes()
        .fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// A deterministic tokenizer for demos and tests. It pre-splits like byte pair tokenizers (a word keeps its leading
/// space, digits go in threes, each punctuation mark alone), keeps short words whole, splits long ones, and with byte
/// fallback spells characters outside ASCII as one token per byte.
#[must_use]
pub fn fixture_tokenizer(id: impl Into<String>, label: impl Into<String>, rules: FixtureRules) -> Tokenizer {
    Tokenizer::new(id, label, move |s| fixture_encode(s, rules))
        .detail(Some(format!("{} vocabulary", group_number(f64::from(rules.vocab), 0))))
}

fn fixture_encode(s: &str, r: FixtureRules) -> Vec<TokenSpan> {
    let mut out = Vec::new();
    let id = |t: &str| fnv(t).checked_rem(r.vocab).unwrap_or(0);
    let span = |start: usize, end: usize| {
        s.get(start..end)
            .filter(|t| !t.is_empty())
            .map(|t| TokenSpan::new(id(t), t, start, end))
    };
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let end_of = |k: usize| chars.get(k).map_or(s.len(), |(b, _)| *b);
    let mut k = 0_usize;
    while let Some(&(b, ch)) = chars.get(k) {
        let next = k.saturating_add(1);
        if !ch.is_ascii() {
            if r.byte_fallback {
                let e = end_of(next);
                for byte in b..e {
                    let shown = format!("<0x{:02X}>", s.as_bytes().get(byte).copied().unwrap_or(0));
                    out.push(TokenSpan::new(id(&shown), shown, byte, byte.saturating_add(1)));
                }
            } else {
                out.extend(span(b, end_of(next)));
            }
            k = next;
            continue;
        }
        if ch == '\n' || ch.is_ascii_punctuation() {
            out.extend(span(b, end_of(next)));
            k = next;
            continue;
        }
        // A word: an optional leading space, then letters or digits of one kind.
        let j = if ch == ' ' { next } else { k };
        let digit = chars.get(j).is_some_and(|(_, c)| c.is_ascii_digit());
        let mut e = j;
        while chars.get(e).is_some_and(|(_, c)| {
            c.is_ascii()
                && if digit {
                    c.is_ascii_digit()
                } else {
                    c.is_ascii_alphabetic()
                }
        }) {
            e = e.saturating_add(1);
        }
        if e == j {
            // Spaces before something that is not a word: one token per run.
            let mut e2 = next;
            while chars.get(e2).is_some_and(|(_, c)| *c == ' ' || *c == '\t')
                && chars
                    .get(e2.saturating_add(1))
                    .is_some_and(|(_, c)| *c == ' ' || *c == '\t')
            {
                e2 = e2.saturating_add(1);
            }
            out.extend(span(b, end_of(e2)));
            k = e2;
            continue;
        }
        let len = e.saturating_sub(k);
        let step = if digit {
            3
        } else if len <= r.whole {
            len
        } else {
            r.piece.max(1)
        };
        let mut at = k;
        while at < e {
            // Digits group in threes counted from the first digit, the leading space riding on the first group.
            let take = if digit && at == k {
                j.saturating_sub(k).saturating_add(step)
            } else {
                step
            };
            let to = at.saturating_add(take).min(e);
            out.extend(span(end_of(at), end_of(to)));
            at = to;
        }
        k = e;
    }
    out
}

/// What the token chips show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TokenDisplay {
    /// The token text.
    #[default]
    Text,
    /// The token ids.
    Ids,
}

/// How tokens are told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TokenTone {
    /// Chart hues in turn.
    #[default]
    Color,
    /// Two grays.
    Mono,
}

/// A tokenizer view's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TokenizerViewProps {
    /// One or more; each runs on every change.
    pub tokenizers: Vec<Tokenizer>,
    /// The text, controlled.
    pub value: Option<String>,
    /// The first text when the element keeps it.
    pub default_value: String,
    /// Told each edit.
    pub on_value_change: Option<Callback<String>>,
    /// Which tokenizer is drawn, controlled.
    pub tokenizer: Option<String>,
    /// The first one drawn; default the first.
    pub default_tokenizer: Option<String>,
    /// Told each pick.
    pub on_tokenizer_change: Option<Callback<String>>,
    /// Controlled display.
    pub display: Option<TokenDisplay>,
    /// The first display.
    pub default_display: TokenDisplay,
    /// Chart hues or two grays.
    pub tone: TokenTone,
    /// Show the text field. Default true.
    pub editable: bool,
    /// Tokens drawn at most. Default 4000.
    pub max_tokens: usize,
}

impl Default for TokenizerViewProps {
    fn default() -> Self {
        Self {
            tokenizers: Vec::new(),
            value: None,
            default_value: String::new(),
            on_value_change: None,
            tokenizer: None,
            default_tokenizer: None,
            on_tokenizer_change: None,
            display: None,
            default_display: TokenDisplay::Text,
            tone: TokenTone::Color,
            editable: true,
            max_tokens: 4000,
        }
    }
}

impl TokenizerViewProps {
    /// A view over `tokenizers`.
    #[must_use]
    pub fn new(tokenizers: Vec<Tokenizer>) -> Self {
        Self {
            tokenizers,
            ..Self::default()
        }
    }
    setters!(
        value: Option<String>,
        default_value: String,
        tokenizer: Option<String>,
        default_tokenizer: Option<String>,
        display: Option<TokenDisplay>,
        default_display: TokenDisplay,
        tone: TokenTone,
        editable: bool,
        max_tokens: usize,
    );

    /// Tell `f` each edit.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// Tell `f` each tokenizer pick.
    #[must_use]
    pub fn on_tokenizer_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_tokenizer_change = Some(Callback::new(f));
        self
    }
}

/// A token as drawn: spaces as faint dots, line breaks as a return glyph.
fn shown(t: &str) -> String {
    t.replace(' ', "·").replace('\n', "↵").replace('\t', "→")
}

/// Right-to-left text mirrors the arrow keys.
fn is_rtl(s: &str) -> bool {
    s.chars()
        .find(|c| c.is_alphabetic())
        .is_some_and(|c| matches!(u32::from(c), 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
}

/// A tokenizer view.
#[must_use]
pub fn tokenizer_view<M>(props: impl IntoValue<TokenizerViewProps, M>) -> Element {
    let source: Value<TokenizerViewProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let field = TextField::new(gui::untracked(|| {
            data.with(|p| p.value.clone().unwrap_or_else(|| p.default_value.clone()))
        }));
        let _ = gui::watch(
            move || data.with(|p| p.value.clone()),
            move |v, _| {
                if let Some(v) = v
                    && field.with_value(|t| t != v)
                {
                    field.set_text(v.clone());
                }
            },
        );
        let value = Computed::new(move || field.text());
        let local_pick: Signal<Option<String>> = Signal::new(None);
        let picked = Computed::new(move || {
            data.with(|p| {
                let want = p
                    .tokenizer
                    .clone()
                    .or_else(|| local_pick.get())
                    .or_else(|| p.default_tokenizer.clone());
                want.filter(|w| p.tokenizers.iter().any(|t| t.id == *w))
                    .or_else(|| p.tokenizers.first().map(|t| t.id.clone()))
            })
        });
        let local_display = Signal::new(gui::untracked(|| data.with(|p| p.default_display)));
        let display = Computed::new(move || data.with(|p| p.display).unwrap_or_else(|| local_display.get()));
        // Every tokenizer runs on every change; counts read these.
        let encoded = Computed::new(move || {
            let text = value.get();
            data.with(|p| {
                p.tokenizers
                    .iter()
                    .map(|t| (t.id.clone(), (t.encode)(&text)))
                    .collect::<Vec<_>>()
            })
        });
        let tokens = Computed::new(move || {
            let id = picked.get();
            encoded.with(|e| {
                e.iter()
                    .find(|(k, _)| Some(k) == id.as_ref())
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default()
            })
        });
        let active: Signal<Option<usize>> = Signal::new(None);
        let _ = gui::watch(move || tokens.get(), move |_, _| active.set(None));
        let s1 = source.clone();
        let pick = move |id: String| {
            let p = now(&s1);
            if p.tokenizer.is_none() {
                local_pick.set(Some(id.clone()));
            }
            if let Some(f) = p.on_tokenizer_change {
                let _ = f.call(id);
            }
        };
        let s2 = source.clone();
        let told = move |v: String| {
            if let Some(f) = now(&s2).on_value_change {
                let _ = f.call(v);
            }
        };
        let s3 = source;
        let set_display = move |d| {
            if now(&s3).display.is_none() {
                local_display.set(d);
            }
        };
        div()
            .named("tokenizer-view")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .padding(14.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(show(
                move || data.with(|p| p.editable),
                move || {
                    let told = told.clone();
                    shadcn::textarea()
                        .field(field)
                        .named("tokenizer-view-input")
                        .placeholder("Type or paste text")
                        .on_change(move |v: String| told(v))
                        .map(move |t| {
                            t.aria_label("Text to tokenize")
                                .min_height(72.0)
                                .max_height(200.0)
                                .text_size(13.0)
                        })
                },
            ))
            .child(counts(c, data, encoded, picked, pick))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(
                        text_bound(move || {
                            let n = tokens.with(Vec::len);
                            let chars = value.with(|v| v.chars().count());
                            if n == 0 {
                                "No tokens".to_owned()
                            } else {
                                let per = crate::data::parts::fl(chars) / crate::data::parts::fl(n);
                                format!(
                                    "{} tokens · {per:.1} characters per token",
                                    group_number(crate::data::parts::fl(n), 0)
                                )
                            }
                        })
                        .named("tokenizer-view-total")
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                    )
                    .child(div().flex_grow(1.0))
                    .child({
                        let set = set_display;
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("tokenizer-view-ids")
                            .child(text("Show ids"))
                            .on_click(move |_| {
                                set(if display.get_untracked() == TokenDisplay::Ids {
                                    TokenDisplay::Text
                                } else {
                                    TokenDisplay::Ids
                                });
                            })
                            .into_div()
                            .aria_pressed(move || Some(display.get() == TokenDisplay::Ids))
                    }),
            )
            .child(panel(c, data, value, tokens, display, active))
            .into_element()
    })
    .into_element()
}

fn counts(
    c: ChatcnHandle,
    data: Computed<TokenizerViewProps>,
    encoded: Computed<Vec<(String, Vec<TokenSpan>)>>,
    picked: Computed<Option<String>>,
    pick: impl Fn(String) + Clone + 'static,
) -> Div {
    let most = Computed::new(move || encoded.with(|e| e.iter().map(|(_, v)| v.len()).max().unwrap_or(0)));
    div()
        .named("tokenizer-view-tokenizers")
        .role(Role::RadioGroup)
        .aria_label("Tokenizer")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(each(
            move || data.with(|p| p.tokenizers.iter().map(|t| t.id.clone()).collect::<Vec<_>>()),
            Clone::clone,
            move |row| {
                let id = row.key();
                let id2 = id.clone();
                let id3 = id.clone();
                let id4 = id.clone();
                let pick = pick.clone();
                let n = Computed::new(move || {
                    encoded.with(|e| e.iter().find(|(k, _)| *k == id2).map_or(0, |(_, v)| v.len()))
                });
                let label = Computed::new(move || {
                    data.with(|p| {
                        p.tokenizers
                            .iter()
                            .find(|t| t.id == id3)
                            .map(|t| (t.label.clone(), t.detail.clone()))
                    })
                    .unwrap_or_default()
                });
                let on = move || picked.get().as_deref() == Some(id4.as_str());
                let on2 = on.clone();
                let on3 = on.clone();
                div()
                    .named("tokenizer-view-tokenizer")
                    .role(Role::RadioButton)
                    .aria_checked(move || Some(on()))
                    .aria_label(move || Some(format!("{}, {} tokens", label.with(|l| l.0.clone()), n.get())))
                    .focusable()
                    .tab_stop(on2)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .padding_x(8.0)
                    .padding_y(6.0)
                    .radius(move || c.get().radius.md)
                    .border(1.0)
                    .border_color(move || {
                        if on3() {
                            c.get().border_strong
                        } else {
                            gui::Color::TRANSPARENT
                        }
                    })
                    .on_click({
                        let pick = pick.clone();
                        let id = id.clone();
                        move |_| pick(id.clone())
                    })
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) || ev.text.as_deref() == Some(" ") {
                            pick(id.clone());
                            true
                        } else {
                            false
                        }
                    })
                    .child(
                        div()
                            .width(150.0)
                            .flex_shrink(0.0)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(
                                text_bound(move || label.with(|l| l.0.clone()))
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg),
                            )
                            .child(
                                text_bound(move || label.with(|l| l.1.clone().unwrap_or_default()))
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_subtle),
                            ),
                    )
                    .child(
                        div()
                            .aria_hidden(true)
                            .flex_grow(1.0)
                            .height(8.0)
                            .radius(4.0)
                            .background(move || c.get().fill)
                            .child(
                                div()
                                    .height(8.0)
                                    .radius(4.0)
                                    .width(move || {
                                        let m = most.get();
                                        let share = if m == 0 {
                                            0.0
                                        } else {
                                            crate::data::parts::fl(n.get()) / crate::data::parts::fl(m)
                                        };
                                        pct(px32(share * 100.0))
                                    })
                                    .background(move || c.get().primary)
                                    .transition(Properties::WIDTH)
                                    .duration_ms(300.0),
                            ),
                    )
                    .child(
                        text_bound(move || group_number(crate::data::parts::fl(n.get()), 0))
                            .named("tokenizer-view-count")
                            .width(56.0)
                            .text_align(TextAlign::Right)
                            .text_size(12.5)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg),
                    )
            },
        ))
}

fn panel(
    c: ChatcnHandle,
    data: Computed<TokenizerViewProps>,
    value: Computed<String>,
    tokens: Computed<Vec<TokenSpan>>,
    display: Computed<TokenDisplay>,
    active: Signal<Option<usize>>,
) -> Div {
    let drawn = Computed::new(move || tokens.with(Vec::len).min(data.with(|p| p.max_tokens)));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            show(
                move || drawn.get() == 0,
                move || {
                    text("Type to see tokens.")
                        .named("tokenizer-view-empty")
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                },
            )
            .or_else(move || {
                div()
                    .named("tokenizer-view-tokens")
                    .role(Role::ListBox)
                    .aria_label("Tokens")
                    .focusable()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(2.0)
                    .max_height(260.0)
                    .overflow_y(Overflow::Scroll)
                    .on_key_down(move |ev| {
                        let n = drawn.get_untracked();
                        if n == 0 {
                            return false;
                        }
                        let rtl = value.with_untracked(|v| is_rtl(v));
                        let (fwd, back) = if rtl {
                            (NamedKey::ArrowLeft, NamedKey::ArrowRight)
                        } else {
                            (NamedKey::ArrowRight, NamedKey::ArrowLeft)
                        };
                        let at = active.get_untracked();
                        let to = if ev.is(fwd) {
                            at.map_or(0, |i| i.saturating_add(1).min(n.saturating_sub(1)))
                        } else if ev.is(back) {
                            at.map_or(0, |i| i.saturating_sub(1))
                        } else if ev.is(NamedKey::Home) {
                            0
                        } else if ev.is(NamedKey::End) {
                            n.saturating_sub(1)
                        } else {
                            return false;
                        };
                        active.set(Some(to));
                        true
                    })
                    .child(each(
                        move || (0..drawn.get()).collect::<Vec<_>>(),
                        |i| *i,
                        move |row| {
                            let i = row.key();
                            let tok = Computed::new(move || tokens.with(|t| t.get(i).cloned()).unwrap_or_default());
                            let on = move || active.get() == Some(i);
                            div()
                                .named("tokenizer-view-token")
                                .role(Role::ListBoxOption)
                                .aria_selected(move || Some(on()))
                                .aria_label(move || tok.with(|t| Some(format!("{}, id {}", shown(&t.text), t.id))))
                                .padding_x(3.0)
                                .height(22.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .radius(3.0)
                                .border(1.0)
                                .border_color(move || if on() { c.get().fg } else { gui::Color::TRANSPARENT })
                                .background(move || {
                                    let t = c.get();
                                    match data.with(|p| p.tone) {
                                        TokenTone::Color => chart_color(&t, i % 5).opacity(0.22),
                                        TokenTone::Mono => {
                                            if i % 2 == 0 {
                                                t.fill
                                            } else {
                                                t.fill_active
                                            }
                                        }
                                    }
                                })
                                .on_hover(move |is| {
                                    if is {
                                        active.set(Some(i));
                                    }
                                })
                                .child(
                                    text_bound(move || {
                                        tok.with(|t| {
                                            if display.get() == TokenDisplay::Ids {
                                                t.id.to_string()
                                            } else {
                                                shown(&t.text)
                                            }
                                        })
                                    })
                                    .text_size(13.0)
                                    .font_family(move || c.mono())
                                    .text_color(move || {
                                        if display.get() == TokenDisplay::Ids {
                                            c.get().fg_muted
                                        } else {
                                            c.get().fg
                                        }
                                    }),
                                )
                        },
                    ))
            })
            .into_element(),
        )
        .child(
            text_bound(move || {
                let total = tokens.with(Vec::len);
                let shown_n = drawn.get();
                let mut s = active
                    .get()
                    .and_then(|i| tokens.with(|t| t.get(i).cloned()).map(|t| (i, t)))
                    .map(|(i, t)| {
                        format!(
                            "Token {} of {total}: “{}”, id {}, bytes {}–{}",
                            i.saturating_add(1),
                            shown(&t.text),
                            t.id,
                            t.start,
                            t.end
                        )
                    })
                    .unwrap_or_default();
                if total > shown_n {
                    if !s.is_empty() {
                        s.push_str(". ");
                    }
                    s.push_str(&format!(
                        "Showing {} of {} tokens.",
                        group_number(crate::data::parts::fl(shown_n), 0),
                        group_number(crate::data::parts::fl(total), 0)
                    ));
                }
                s
            })
            .named("tokenizer-view-active")
            .role(Role::Status)
            .aria_live(gui::Live::Polite)
            .text_size(12.0)
            .text_color(move || c.get().fg_muted),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_keeps_short_words_splits_long_ones_and_spells_bytes() {
        let r = FixtureRules::new(8, 4, true, 32_000);
        let t: Vec<String> = fixture_encode("Hi there, extraordinary 12345 名", r)
            .into_iter()
            .map(|t| t.text)
            .collect();
        assert_eq!(
            t,
            vec![
                "Hi", " there", ",", " ext", "raor", "dina", "ry", " 123", "45", " ", "<0xE5>", "<0x90>", "<0x8D>"
            ]
        );
        let spans = fixture_encode("a b", r);
        assert_eq!(
            spans.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>(),
            vec![(0, 1), (1, 3)]
        );
        assert_eq!(fixture_encode("a b", r), spans, "deterministic");
        assert!(is_rtl("שלום") && !is_rtl("hello"));
    }
}
