//! Token breakdown chart: input, cached input, output and reasoning tokens per day or per request, or added into one
//! context window. The total and the share served from cache sit large, since cached input bills at a fraction of
//! fresh input. Stacks rest as tints with a gap between kinds: point at a day for its card, or at a legend pill to
//! light one kind across every day (a click keeps it lit). `Share` stacks each day to 100 percent; `Context` adds
//! the rows into one bar against the window with the free space hatched; the horizontal layout draws one row per
//! request for long ids.
//!
//! The plot is focusable: the arrows, Home and End move between days or rows (between kinds in the context bar) and
//! show the card. Legend pills are toggle buttons; the table view lists every number.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Computed, Element, Icon, Key, NamedKey, Role, Signal, Toggled, div, text_bound};

use crate::agents::{format_count, format_tokens_compact};
use crate::generative_ui::chart_color;
use crate::observability::parts::{Mark, Sketch, Tone, col, glyph, narrow, pill, quiet, round_count, row, sketch};
use crate::observability::stack::{Figures, StackModel, stack_plot};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Tokens of one day or one request.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TokenUsage {
    /// The day or the request.
    pub label: String,
    /// Fresh input.
    pub input: u64,
    /// Input served from cache.
    pub cached: u64,
    /// Output.
    pub output: u64,
    /// Reasoning.
    pub reasoning: u64,
}

impl TokenUsage {
    /// `label` with its four counts.
    #[must_use]
    pub fn new(label: impl Into<String>, input: u64, cached: u64, output: u64, reasoning: u64) -> Self {
        Self {
            label: label.into(),
            input,
            cached,
            output,
            reasoning,
        }
    }

    /// Kind `k`'s count.
    #[must_use]
    pub const fn of(&self, k: TokenKind) -> u64 {
        match k {
            TokenKind::Input => self.input,
            TokenKind::Cached => self.cached,
            TokenKind::Output => self.output,
            TokenKind::Reasoning => self.reasoning,
        }
    }

    /// Every kind together.
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.input
            .saturating_add(self.cached)
            .saturating_add(self.output)
            .saturating_add(self.reasoning)
    }
}

/// A kind of token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// Fresh input.
    Input,
    /// Cached input.
    Cached,
    /// Output.
    Output,
    /// Reasoning.
    Reasoning,
}

impl TokenKind {
    /// Every kind, bottom of the stack first.
    pub const ALL: [Self; 4] = [Self::Input, Self::Cached, Self::Output, Self::Reasoning];

    /// The kind in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Input => "Input",
            Self::Cached => "Cached input",
            Self::Output => "Output",
            Self::Reasoning => "Reasoning",
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Input => 0,
            Self::Cached => 2,
            Self::Output => 1,
            Self::Reasoning => 5,
        }
    }
}

/// What the chart draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TokenVariant {
    /// Stacked counts.
    #[default]
    Bars,
    /// Each stack to 100 percent.
    Share,
    /// The rows added into one context window.
    Context,
}

/// Columns or rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TokenLayout {
    /// A column per day.
    #[default]
    Vertical,
    /// A row per request.
    Horizontal,
}

/// What a token breakdown chart shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TokenBreakdownChartProps {
    /// The rows.
    pub data: Vec<TokenUsage>,
    /// What it draws.
    pub variant: TokenVariant,
    /// The window size for `Context`.
    pub context_window: Option<u64>,
    /// Whether the headline shows.
    pub headline: bool,
    /// Columns or rows.
    pub layout: TokenLayout,
    /// The caption.
    pub title: String,
    /// A line under it.
    pub description: Option<String>,
    /// The plot's height. Default 220.
    pub height: f32,
    /// A skeleton at the final size.
    pub loading: bool,
}

impl Default for TokenBreakdownChartProps {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            variant: TokenVariant::Bars,
            context_window: None,
            headline: true,
            layout: TokenLayout::Vertical,
            title: "Tokens by kind".to_owned(),
            description: None,
            height: 220.0,
            loading: false,
        }
    }
}

impl TokenBreakdownChartProps {
    setters!(
        data: Vec<TokenUsage>,
        variant: TokenVariant,
        context_window: Option<u64>,
        headline: bool,
        layout: TokenLayout,
        title: String,
        description: Option<String>,
        height: f32,
        loading: bool,
    );

    /// A chart of `data`.
    #[must_use]
    pub fn new(data: Vec<TokenUsage>) -> Self {
        Self {
            data,
            ..Self::default()
        }
    }

    /// Kind `k` over every row.
    #[must_use]
    pub fn sum(&self, k: TokenKind) -> u64 {
        self.data.iter().fold(0, |a, d| a.saturating_add(d.of(k)))
    }

    /// Every token.
    #[must_use]
    pub fn total(&self) -> u64 {
        TokenKind::ALL.iter().fold(0, |a, k| a.saturating_add(self.sum(*k)))
    }

    /// The share of input served from cache.
    #[must_use]
    pub fn cached_share(&self) -> f64 {
        let input = self.sum(TokenKind::Input).saturating_add(self.sum(TokenKind::Cached));
        if input == 0 {
            0.0
        } else {
            share(self.sum(TokenKind::Cached), input)
        }
    }

    fn model(&self, colors: &[Color]) -> StackModel {
        StackModel {
            slots: self
                .data
                .iter()
                .enumerate()
                .map(|(i, d)| format!("{i}:{}", d.label))
                .collect(),
            labels: self.data.iter().map(|d| d.label.clone()).collect(),
            series: TokenKind::ALL.iter().map(|k| k.label().to_owned()).collect(),
            colors: colors.to_vec(),
            values: self
                .data
                .iter()
                .map(|d| {
                    TokenKind::ALL
                        .iter()
                        .map(|k| crate::observability::parts::fd64(d.of(*k)))
                        .collect()
                })
                .collect(),
            share: self.variant == TokenVariant::Share,
            area: false,
            target: None,
            target_label: String::new(),
            height: self.height,
            figures: Figures::Tokens,
        }
    }
}

/// `part` of `whole`, 0 to 1.
fn share(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        crate::observability::parts::fd64(part) / crate::observability::parts::fd64(whole)
    }
}

/// A token breakdown chart showing `props` (a value, or a closure that reads the usage).
#[must_use]
pub fn token_breakdown_chart<M>(props: impl IntoValue<TokenBreakdownChartProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let colors = Computed::new(move || {
            TokenKind::ALL
                .iter()
                .map(|k| chart_color(c, k.index()))
                .collect::<Vec<_>>()
        });
        let model = Computed::new(move || colors.with(|col| data.with(|p| p.model(col))));
        let pinned: Signal<Option<usize>> = Signal::new(None);
        let hovered: Signal<Option<usize>> = Signal::new(None);
        let pointed: Signal<Option<usize>> = Signal::new(None);
        let active: Signal<Option<usize>> = Signal::new(None);
        let table = Signal::new(false);
        let lit = move || hovered.get().or_else(|| pinned.get());
        let variant = Computed::new(move || data.with(|p| p.variant));
        let _len = gui::watch(
            move || data.with(|p| p.data.len()),
            move |n, _| {
                if active.get_untracked().is_some_and(|a| a >= *n) {
                    active.set(None);
                }
            },
        );
        col(14.0)
            .named("token-breakdown-chart")
            .role(Role::Group)
            .aria_label(move || Some(data.with(|p| p.title.clone())))
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(
                row(8.0)
                    .child(
                        col(2.0)
                            .flex_grow(1.0)
                            .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(600))
                            .child(show(
                                move || data.with(|p| p.description.is_some()),
                                move || quiet(c, move || data.with(|p| p.description.clone().unwrap_or_default())),
                            )),
                    )
                    .child(
                        div()
                            .named("token-breakdown-table-toggle")
                            .with_interaction(|d, i| {
                                d.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                    .background(move || (i.hovered() || table.get()).then(|| c.get().fill))
                            })
                            .role(Role::Button)
                            .aria_label("Table view")
                            .aria_pressed(move || Some(if table.get() { Toggled::True } else { Toggled::False }))
                            .focusable()
                            .size(28.0)
                            .radius(move || c.get().radius.sm)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .cursor(Cursor::Pointer)
                            .text_color(move || c.get().fg_muted)
                            .on_click(move |_| table.update(|t| *t = !*t))
                            .child(glyph(Icon::Table, 14.0)),
                    ),
            )
            .child(show(
                move || data.with(|p| p.headline && !p.data.is_empty() && !p.loading),
                move || headline(c, data),
            ))
            .child(show(
                move || data.with(|p| !p.data.is_empty() && !p.loading),
                move || legend(c, data, colors, pinned, hovered, pointed),
            ))
            .child(
                show(
                    move || data.with(|p| p.loading),
                    move || {
                        shadcn::skeleton()
                            .named("token-breakdown-loading")
                            .height(move || data.with(|p| p.height))
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().fill)
                    },
                )
                .or_else(move || {
                    show(
                        move || data.with(|p| p.data.is_empty()),
                        move || {
                            div()
                                .named("token-breakdown-empty")
                                .height(move || data.with(|p| p.height.min(120.0)))
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Center)
                                .child(quiet(c, || "No tokens yet".to_owned()))
                        },
                    )
                    .or_else(move || {
                        show(move || table.get(), move || numbers(c, data)).or_else(move || {
                            show(
                                move || variant.get() == TokenVariant::Context,
                                move || context_bar(c, data, colors, active, lit),
                            )
                            .or_else(move || {
                                show(
                                    move || data.with(|p| p.layout == TokenLayout::Horizontal),
                                    move || rows(c, data, colors, active, lit),
                                )
                                .or_else(move || {
                                    stack_plot(
                                        c,
                                        "token-breakdown-plot",
                                        move || {
                                            data.with(|p| format!("{}, {} tokens", p.title, format_count(p.total())))
                                        },
                                        model,
                                        active,
                                        lit,
                                        pointed,
                                    )
                                })
                            })
                        })
                    })
                }),
            )
    })
    .into_element()
}

/// The large total, the cached share and the range or the window.
fn headline(c: ChatcnHandle, data: Computed<TokenBreakdownChartProps>) -> gui::Div {
    let context = move || data.with(|p| p.variant == TokenVariant::Context);
    row(10.0)
        .align_items(Align::Baseline)
        .child(
            text_bound(move || data.with(|p| format_tokens_compact(p.total())))
                .named("token-breakdown-total")
                .text_size(28.0)
                .font_weight(600)
                .tabular_nums(true),
        )
        .child(quiet(c, move || {
            if context() {
                data.with(|p| {
                    p.context_window.map_or_else(
                        || "tokens".to_owned(),
                        |w| format!("of {} tokens", format_tokens_compact(w)),
                    )
                })
            } else {
                "tokens".to_owned()
            }
        }))
        .child(show(
            move || context() && data.with(|p| p.context_window.is_some()),
            move || {
                pill(
                    c,
                    || Tone::Neutral,
                    move || {
                        data.with(|p| {
                            format!(
                                "{}% full",
                                round_count(share(p.total(), p.context_window.unwrap_or(1)) * 100.0)
                            )
                        })
                    },
                )
                .named("token-breakdown-full")
            },
        ))
        .child(
            show(context, move || {
                quiet(c, move || {
                    data.with(|p| {
                        format!(
                            "{}% from cache",
                            round_count(share(p.sum(TokenKind::Cached), p.total()) * 100.0)
                        )
                    })
                })
            })
            .or_else(move || {
                row(10.0)
                    .child(
                        pill(
                            c,
                            || Tone::Good,
                            move || data.with(|p| format!("{}% cached", round_count(p.cached_share() * 100.0))),
                        )
                        .named("token-breakdown-cached"),
                    )
                    .child(quiet(c, move || {
                        data.with(|p| match (p.data.first(), p.data.last()) {
                            (Some(a), Some(b)) if p.data.len() > 1 => format!("{} to {}", a.label, b.label),
                            _ => String::new(),
                        })
                    }))
            }),
        )
}

/// The legend: a toggle pill per kind with its total (its share of the window in the context bar).
fn legend(
    c: ChatcnHandle,
    data: Computed<TokenBreakdownChartProps>,
    colors: Computed<Vec<Color>>,
    pinned: Signal<Option<usize>>,
    hovered: Signal<Option<usize>>,
    pointed: Signal<Option<usize>>,
) -> gui::Div {
    let mut out = row(4.0)
        .named("token-breakdown-legend")
        .role(Role::Group)
        .aria_label("Kinds")
        .flex_wrap(true);
    for (k, kind) in TokenKind::ALL.iter().copied().enumerate() {
        let on = move || pinned.get() == Some(k);
        let lit = move || hovered.get() == Some(k) || pointed.get() == Some(k) || on();
        let figure = move || {
            data.with(|p| match (p.variant, p.context_window) {
                (TokenVariant::Context, Some(w)) => format!("{}%", round_count(share(p.sum(kind), w) * 100.0)),
                _ => format_tokens_compact(p.sum(kind)),
            })
        };
        out = out.child(
            row(6.0)
                .named("token-breakdown-pill")
                .with_interaction(|d, i| {
                    d.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .background(move || (i.hovered() || lit()).then(|| c.get().fill))
                })
                .role(Role::Button)
                .aria_label(move || Some(format!("{} {}", kind.label(), figure())))
                .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
                .focusable()
                .height(24.0)
                .padding_x(8.0)
                .radius(999.0)
                .cursor(Cursor::Pointer)
                .text_size(12.0)
                .on_hover(move |inside| hovered.set(inside.then_some(k)))
                .on_click(move |_| {
                    pinned.set(if pinned.get_untracked() == Some(k) {
                        None
                    } else {
                        Some(k)
                    })
                })
                .on_key_down(move |ev| {
                    if matches!(ev.key, Key::Named(NamedKey::Enter | NamedKey::Space)) {
                        pinned.set(if pinned.get_untracked() == Some(k) {
                            None
                        } else {
                            Some(k)
                        });
                        return true;
                    }
                    false
                })
                .child(
                    div()
                        .size(8.0)
                        .radius(999.0)
                        .background(move || colors.with(|v| v.get(k).copied()).unwrap_or(c.get().fg_muted)),
                )
                .child(gui::text(kind.label()).text_color(move || c.get().fg_muted))
                .child(text_bound(figure).font_weight(600).tabular_nums(true)),
        );
    }
    out
}

/// The context bar: the kinds added against the window, the free space hatched, a 0 to window scale under it.
fn context_bar(
    c: ChatcnHandle,
    data: Computed<TokenBreakdownChartProps>,
    colors: Computed<Vec<Color>>,
    active: Signal<Option<usize>>,
    lit: impl Fn() -> Option<usize> + Copy + 'static,
) -> gui::Div {
    let window = move || data.with(|p| p.context_window.unwrap_or_else(|| p.total()).max(p.total()).max(1));
    let width_of = move |k: TokenKind| data.with(|p| narrow(share(p.sum(k), window())) * 100.0);
    let used = move || data.with(|p| narrow(share(p.total(), window())));
    let mut bar = row(2.0)
        .named("token-breakdown-context")
        .role(Role::Image)
        .aria_label(move || {
            Some(data.with(|p| format!("{} of {} tokens", format_count(p.total()), format_count(window()))))
        })
        .aria_description(move || {
            active
                .get()
                .and_then(|k| TokenKind::ALL.get(k).copied())
                .map(|k| data.with(|p| format!("{}: {}", k.label(), format_count(p.sum(k)))))
                .unwrap_or_default()
        })
        .focusable()
        .position(Position::Relative)
        .height(28.0)
        .with_interaction(|d, i| d.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent))))
        .on_key_down(move |ev| {
            let at = active.get_untracked();
            let to = match ev.key {
                Key::Named(NamedKey::ArrowRight) => at.map_or(0, |a| a.saturating_add(1).min(3)),
                Key::Named(NamedKey::ArrowLeft) => at.map_or(3, |a| a.saturating_sub(1)),
                Key::Named(NamedKey::Home) => 0,
                Key::Named(NamedKey::End) => 3,
                Key::Named(NamedKey::Escape) if at.is_some() => {
                    active.set(None);
                    return true;
                }
                _ => return false,
            };
            active.set(Some(to));
            true
        })
        .on_hover(move |on| {
            if !on {
                active.set(None);
            }
        });
    for (k, kind) in TokenKind::ALL.iter().copied().enumerate() {
        bar = bar.child(
            div()
                .named("token-breakdown-kind")
                .height(pct(100.0))
                .width(move || pct(width_of(kind)))
                .radius(4.0)
                .on_hover(move |inside| {
                    if inside {
                        active.set(Some(k));
                    }
                })
                .background(move || {
                    let base = colors.with(|v| v.get(k).copied()).unwrap_or(c.get().fg_muted);
                    match lit().or(active.get()) {
                        Some(l) if l != k => base.opacity(0.3),
                        _ => base.opacity(0.9),
                    }
                }),
        );
    }
    bar = bar.child(
        div()
            .named("token-breakdown-free")
            .position(Position::Relative)
            .flex_grow(1.0)
            .height(pct(100.0))
            .radius(4.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .overflow(Overflow::Hidden)
            .child(sketch(move || {
                let t = c.get();
                let marks = (0..60_u16)
                    .map(|i| {
                        let x = f32::from(i) * 8.0;
                        Mark::Line {
                            pts: vec![(x, 28.0), (x + 20.0, 0.0)],
                            color: t.border_strong,
                            width: 1.0,
                            dash: None,
                        }
                    })
                    .collect();
                Sketch { marks, relative: false }
            })),
    );
    col(6.0)
        .child(bar)
        .child(show(
            move || active.get().is_some(),
            move || {
                quiet(c, move || {
                    let k = active
                        .get()
                        .and_then(|k| TokenKind::ALL.get(k).copied())
                        .unwrap_or(TokenKind::Input);
                    data.with(|p| {
                        format!(
                            "{}: {} tokens, {}% of the window",
                            k.label(),
                            format_count(p.sum(k)),
                            round_count(share(p.sum(k), window()) * 100.0)
                        )
                    })
                })
                .named("token-breakdown-context-card")
            },
        ))
        .child(
            row(0.0)
                .aria_hidden(true)
                .text_size(11.0)
                .text_color(move || c.get().fg_muted)
                .child(gui::text("0"))
                .child(div().flex_grow(1.0))
                .child(text_bound(move || format_tokens_compact(window())))
                .opacity(move || if used() > 0.0 { 1.0 } else { 0.6 }),
        )
}

/// Rows per request: the label, then its stacked bar against the largest row.
fn rows(
    c: ChatcnHandle,
    data: Computed<TokenBreakdownChartProps>,
    colors: Computed<Vec<Color>>,
    active: Signal<Option<usize>>,
    lit: impl Fn() -> Option<usize> + Copy + 'static,
) -> gui::Div {
    let max = move || {
        data.with(|p| {
            p.data
                .iter()
                .map(|d| if p.variant == TokenVariant::Share { 1 } else { d.total() })
                .max()
                .unwrap_or(1)
                .max(1)
        })
    };
    col(6.0)
        .named("token-breakdown-rows")
        .role(Role::Image)
        .aria_label(move || Some(data.with(|p| format!("{}, {} rows", p.title, p.data.len()))))
        .aria_description(move || {
            active
                .get()
                .and_then(|i| {
                    data.with(|p| {
                        p.data
                            .get(i)
                            .map(|d| format!("{}: {} tokens", d.label, format_count(d.total())))
                    })
                })
                .unwrap_or_default()
        })
        .focusable()
        .with_interaction(|d, i| d.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent))))
        .on_key_down(move |ev| {
            let n = gui::untrack(|| data.with(|p| p.data.len()));
            if n == 0 {
                return false;
            }
            let last = n.saturating_sub(1);
            let at = active.get_untracked();
            let to = match ev.key {
                Key::Named(NamedKey::ArrowDown) => at.map_or(0, |a| a.saturating_add(1).min(last)),
                Key::Named(NamedKey::ArrowUp) => at.map_or(last, |a| a.saturating_sub(1)),
                Key::Named(NamedKey::Home) => 0,
                Key::Named(NamedKey::End) => last,
                _ => return false,
            };
            active.set(Some(to));
            true
        })
        .child(each(
            move || {
                data.with(|p| {
                    p.data
                        .iter()
                        .enumerate()
                        .map(|(i, d)| (i, d.label.clone()))
                        .collect::<Vec<_>>()
                })
            },
            |(i, l): &(usize, String)| format!("{i}:{l}"),
            move |r| {
                let r2 = r;
                let i = move || r2.with_item(|(i, _)| *i);
                let d = Computed::new(move || data.with(|p| p.data.get(i()).cloned().unwrap_or_default()));
                let mut bar = row(2.0).flex_grow(1.0).height(16.0);
                for (k, kind) in TokenKind::ALL.iter().copied().enumerate() {
                    bar = bar.child(
                        div()
                            .height(pct(100.0))
                            .width(move || {
                                let whole = if data.with(|p| p.variant == TokenVariant::Share) {
                                    d.with(TokenUsage::total)
                                } else {
                                    max()
                                };
                                pct(narrow(share(d.with(|d| d.of(kind)), whole.max(1))) * 100.0)
                            })
                            .radius(3.0)
                            .background(move || {
                                let base = colors.with(|v| v.get(k).copied()).unwrap_or(c.get().fg_muted);
                                match lit() {
                                    Some(l) if l != k => base.opacity(0.3),
                                    _ => base.opacity(0.9),
                                }
                            }),
                    );
                }
                row(10.0)
                    .named("token-breakdown-row")
                    .background(move || (active.get() == Some(i())).then(|| c.get().fill))
                    .radius(4.0)
                    .padding_x(4.0)
                    .height(24.0)
                    .on_hover(move |inside| active.set(inside.then(|| gui::untrack(i))))
                    .child(
                        text_bound(move || d.with(|d| d.label.clone()))
                            .width(140.0)
                            .flex_shrink(0.0)
                            .truncate(true)
                            .font_family(move || c.mono())
                            .text_size(12.0),
                    )
                    .child(bar)
                    .child(
                        text_bound(move || d.with(|d| format_tokens_compact(d.total())))
                            .width(56.0)
                            .text_align(TextAlign::Right)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_muted),
                    )
            },
        ))
}

/// The table view: every number.
fn numbers(c: ChatcnHandle, data: Computed<TokenBreakdownChartProps>) -> gui::Div {
    let cell = |w: f32| {
        div()
            .width(w)
            .flex_shrink(0.0)
            .text_align(TextAlign::Right)
            .tabular_nums(true)
    };
    let mut head = row(8.0)
        .role(Role::Row)
        .height(28.0)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_muted);
    head = head.child(gui::text("Row").role(Role::ColumnHeader).flex_grow(1.0));
    for k in TokenKind::ALL {
        head = head.child(cell(96.0).role(Role::ColumnHeader).child(gui::text(k.label())));
    }
    col(0.0)
        .named("token-breakdown-table")
        .role(Role::Table)
        .aria_label(move || Some(data.with(|p| p.title.clone())))
        .child(head)
        .child(each(
            move || {
                data.with(|p| {
                    p.data
                        .iter()
                        .enumerate()
                        .map(|(i, d)| (i, d.label.clone()))
                        .collect::<Vec<_>>()
                })
            },
            |(i, l): &(usize, String)| format!("{i}:{l}"),
            move |r| {
                let r2 = r;
                let d = Computed::new(move || {
                    data.with(|p| p.data.get(r2.with_item(|(i, _)| *i)).cloned().unwrap_or_default())
                });
                let mut line = row(8.0)
                    .named("token-breakdown-table-row")
                    .role(Role::Row)
                    .height(28.0)
                    .border_top(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        text_bound(move || d.with(|d| d.label.clone()))
                            .role(Role::Cell)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .truncate(true),
                    );
                for k in TokenKind::ALL {
                    line = line.child(
                        cell(96.0)
                            .role(Role::Cell)
                            .child(text_bound(move || d.with(|d| format_count(d.of(k))))),
                    );
                }
                line
            },
        ))
}
