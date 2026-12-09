//! Long message collapse (Pro): a long message folds at a paragraph break with one faded line of the next, says
//! how many lines are hidden, and opens with Show all. A drop-in for a message's content: the same 15/24 prose,
//! so collapsed and ordinary messages sit in one thread.
//!
//! It measures where each paragraph starts (blank lines split them) and ends the collapsed view on the last break
//! that fits `max_height` (no earlier than `min_share` of it), plus the first line of the next paragraph under a
//! fade one line tall. With no break in range it cuts on a line, never through one. A reply that streams in is
//! never collapsed under the reader; once it finishes it stays open with Show less. Focus that lands under the
//! fade opens the message.
//!
//! The toggle is a button with `aria-expanded` and `aria-controls` pointing at the text; the reader hears the whole
//! message (the fade and the clip are visual only). Opening and folding are instant: no motion.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::style::{LinearGradient, MaskImage, Stop, StopColor};
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Bounds, Calc, Callback, Color, Computed, Element, Icon, Model, Role, Signal, div, icon, text, text_bound,
};

use crate::theme::use_chatcn;

/// One line of the 15/24 prose.
const LINE: f32 = 24.0;

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LongMessageLabels {
    /// Opens the message.
    pub show_all: String,
    /// Folds it again.
    pub show_less: String,
    /// After the count of one hidden line.
    pub more_line: String,
    /// After the count of hidden lines.
    pub more_lines: String,
}

impl Default for LongMessageLabels {
    fn default() -> Self {
        Self {
            show_all: "Show all".to_owned(),
            show_less: "Show less".to_owned(),
            more_line: "more line".to_owned(),
            more_lines: "more lines".to_owned(),
        }
    }
}

impl LongMessageLabels {
    setters!(show_all: String, show_less: String, more_line: String, more_lines: String);

    /// "15 more lines".
    #[must_use]
    pub fn count(&self, n: usize) -> String {
        format!("{n} {}", if n == 1 { &self.more_line } else { &self.more_lines })
    }
}

/// What a long message shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct LongMessageProps {
    /// The text; a blank line starts a paragraph (a value or a closure).
    pub text: Value<String>,
    /// The collapsed height before the faded line, in px. 288 by default.
    pub max_height: f32,
    /// The shortest share of `max_height` to end on a break. 0.4 by default.
    pub min_share: f32,
    /// Collapsing is on (a value or a closure). On by default.
    pub collapsible: Value<bool>,
    /// The text is still arriving (a value or a closure); text present at mount has arrived at mount.
    pub streaming: Value<bool>,
    /// Every string.
    pub labels: LongMessageLabels,
}

impl Default for LongMessageProps {
    fn default() -> Self {
        Self {
            text: Value::Fixed(String::new()),
            max_height: 288.0,
            min_share: 0.4,
            collapsible: Value::Fixed(true),
            streaming: Value::Fixed(false),
            labels: LongMessageLabels::default(),
        }
    }
}

impl LongMessageProps {
    setters!(max_height: f32, min_share: f32, labels: LongMessageLabels);

    /// Show `text` (a value or a closure).
    #[must_use]
    pub fn new<M>(text: impl IntoValue<String, M>) -> Self {
        Self {
            text: text.into_value(),
            ..Self::default()
        }
    }

    /// Set [`collapsible`](Self::collapsible): a value or a closure.
    #[must_use]
    pub fn collapsible<M>(mut self, collapsible: impl IntoValue<bool, M>) -> Self {
        self.collapsible = collapsible.into_value();
        self
    }

    /// Set [`streaming`](Self::streaming): a value or a closure.
    #[must_use]
    pub fn streaming<M>(mut self, streaming: impl IntoValue<bool, M>) -> Self {
        self.streaming = streaming.into_value();
        self
    }
}

/// A long message being built: open is the caller's (`expanded`) or its own (`default_expanded`).
#[must_use]
pub struct LongMessage {
    props: LongMessageProps,
    expanded: Bind<bool>,
}

/// A long message's content.
pub fn long_message_content(props: LongMessageProps) -> LongMessage {
    LongMessage {
        props,
        expanded: Bind::default_value(false),
    }
}

impl LongMessage {
    /// Whether it is open is the caller's, both ways.
    pub fn expanded(mut self, expanded: impl Into<Model<bool>>) -> Self {
        self.expanded = self.expanded.with_model(expanded);
        self
    }

    /// It starts open (or not), kept by the element.
    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.expanded = self.expanded.with_default(expanded);
        self
    }

    /// Hears every change of the open state.
    pub fn on_expanded_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.expanded = self.expanded.on_change(f);
        self
    }
}

/// The paragraphs of `text`: split on blank lines, each trimmed of its line ends.
#[must_use]
fn paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            if !cur.is_empty() {
                cur.push('\n');
            }
            cur.push_str(line);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Where the collapsed view ends, given each paragraph's top and bottom from the text's top and the whole height:
/// on the last break at or below `min_share` of `max` and no lower than `max`, plus one line; else on a line.
/// `None` when nothing would be hidden.
#[must_use]
pub fn collapse_at(paragraphs: &[(f32, f32)], total: f32, max: f32, min_share: f32) -> Option<f32> {
    let floor = max * min_share.clamp(0.0, 1.0);
    let at_break = paragraphs
        .iter()
        .skip(1)
        .map(|(top, _)| *top)
        .rfind(|top| *top <= max + 0.5 && *top >= floor - 0.5);
    let cut = match at_break {
        Some(top) => top + LINE,
        None => (max / LINE).floor().max(1.0) * LINE + LINE,
    };
    (cut + 0.5 < total).then_some(cut)
}

/// How many lines of text (gaps not counted) lie at or below the faded line of a view cut at `cut`.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::as_conversions,
    reason = "a line count"
)]
pub fn hidden_lines(paragraphs: &[(f32, f32)], cut: f32) -> usize {
    let shown = cut - LINE;
    let px: f32 = paragraphs
        .iter()
        .map(|(top, bottom)| (bottom - top.max(shown)).max(0.0))
        .sum();
    (px / LINE).round().max(0.0) as usize
}

impl IntoElement for LongMessage {
    fn into_element(self) -> Element {
        let Self { props, expanded } = self;
        once::component(move || {
            let c = use_chatcn();
            let LongMessageProps {
                text: body_text,
                max_height,
                min_share,
                collapsible,
                streaming,
                labels,
            } = props;
            let expanded = once::use_model(expanded);
            let paras = Computed::new(move || paragraphs(&crate::read(&body_text)));
            let streaming = Computed::new(move || crate::read(&streaming));
            let collapsible = Computed::new(move || crate::read(&collapsible));
            // Each paragraph's box and the column's, in window pixels, as last laid out.
            let boxes: Signal<Vec<Option<Bounds>>> = Signal::new(Vec::new());
            let column: Signal<Option<Bounds>> = Signal::new(None);
            // It streamed while mounted: open until the reader folds it.
            let streamed = Signal::new(false);
            let _streamed = gui::watch(
                move || streaming.get(),
                move |s, _| {
                    if *s {
                        streamed.set(true);
                    }
                },
            );
            let measured = Computed::new(move || {
                let col = column.get()?;
                let rows =
                    boxes.with(|b| paras.with(|p| b.iter().take(p.len()).copied().collect::<Option<Vec<Bounds>>>()))?;
                (rows.len() == paras.with(Vec::len)).then(|| {
                    let rel = rows
                        .iter()
                        .map(|b| (b.y - col.y, b.y - col.y + b.height))
                        .collect::<Vec<_>>();
                    (rel, col.height)
                })
            });
            let cut = Computed::new(move || {
                if !collapsible.get() || streaming.get() {
                    return None;
                }
                measured.with(|m| {
                    m.as_ref()
                        .and_then(|(rows, total)| collapse_at(rows, *total, max_height, min_share))
                })
            });
            let hidden = Computed::new(move || {
                let at = cut.get()?;
                measured.with(|m| m.as_ref().map(|(rows, _)| hidden_lines(rows, at)))
            });
            let open = move || expanded.get().unwrap_or(false) || streamed.get();
            let folded = move || cut.get().is_some() && !open();
            // A toggle once there is something to fold; after a stream, Show less.
            let has_toggle = move || cut.get().is_some() || (streamed.get() && !streaming.get() && collapsible.get());
            let toggle = move || {
                if open() {
                    streamed.set(false);
                    expanded.set(false);
                } else {
                    expanded.set(true);
                }
            };
            let body_ref = gui::NodeRef::new();
            let under = Interaction::new();
            // Focus that lands under the fade, in any modality, opens the message first.
            let _focus = gui::watch(
                move || under.focus_within(),
                move |inside, _| {
                    if *inside && gui::untrack(folded) {
                        expanded.set(true);
                    }
                },
            );
            let (show_all, show_less) = (labels.show_all.clone(), labels.show_less.clone());
            let (spoken_all, spoken_less) = (show_all.clone(), show_less.clone());
            let count_labels = labels.clone();
            let spoken_labels = labels;
            div()
                .named("long-message")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .min_width(0.0)
                .child(
                    div()
                        .named("long-message-text")
                        .node_ref(body_ref)
                        .interaction(under)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .min_width(0.0)
                        .max_height(move || cut.get().filter(|_| folded()).map_or(Length::Auto, Length::Px))
                        .overflow(move || if folded() { Overflow::Hidden } else { Overflow::Visible })
                        .mask(move || {
                            let at = cut.get().filter(|_| folded())?;
                            Some(MaskImage::Linear(LinearGradient::new(
                                180.0,
                                [
                                    Stop {
                                        color: StopColor::Color(Color::BLACK),
                                        at: Calc::px(at - LINE),
                                    },
                                    Stop {
                                        color: StopColor::Color(Color::BLACK.opacity(0.15)),
                                        at: Calc::px(at),
                                    },
                                ]
                                .into(),
                            )))
                        })
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(LINE)
                                .flex_shrink(0.0)
                                .text_size(15.0)
                                .line_height(LineHeight::Px(LINE))
                                .on_measured(move |gui::Placed { bounds: b, .. }| {
                                    if column.get_untracked() != Some(*b) {
                                        column.set(Some(*b));
                                    }
                                })
                                .child(each(
                                    move || (0..paras.with(Vec::len)).collect::<Vec<_>>(),
                                    |i: &usize| *i,
                                    move |row| {
                                        let i = row.key();
                                        text_bound(move || paras.with(|p| p.get(i).cloned().unwrap_or_default()))
                                            .named("long-message-paragraph")
                                            .on_measured(move |gui::Placed { bounds: b, .. }| {
                                                let same =
                                                    boxes.with_untracked(|v| v.get(i).copied().flatten()) == Some(*b);
                                                if !same {
                                                    boxes.update(|v| {
                                                        if v.len() <= i {
                                                            v.resize(i.saturating_add(1), None);
                                                        }
                                                        if let Some(slot) = v.get_mut(i) {
                                                            *slot = Some(*b);
                                                        }
                                                    });
                                                }
                                            })
                                    },
                                )),
                        ),
                )
                .child(show(has_toggle, move || {
                    let i = Interaction::new();
                    let (show_all, show_less) = (show_all.clone(), show_less.clone());
                    let (spoken_all, spoken_less) = (spoken_all.clone(), spoken_less.clone());
                    let (count_labels, spoken_labels) = (count_labels.clone(), spoken_labels.clone());
                    div()
                        .named("long-message-toggle")
                        .interaction(i)
                        .role(Role::Button)
                        .focusable()
                        .controls(body_ref)
                        .aria_expanded(move || Some(!folded()))
                        .aria_label(move || {
                            Some(if folded() {
                                hidden.get().map_or_else(
                                    || spoken_all.clone(),
                                    |n| format!("{spoken_all}, {}", spoken_labels.count(n)),
                                )
                            } else {
                                spoken_less.clone()
                            })
                        })
                        .align_self(Align::Start)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .min_height(24.0)
                        .hit_slop(10.0)
                        .radius(move || c.get().radius.xs)
                        .cursor(Cursor::Pointer)
                        .text_size(12.0)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| toggle())
                        .child(
                            text_bound(move || if folded() { show_all.clone() } else { show_less.clone() })
                                .font_weight(500)
                                .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted }),
                        )
                        .child(show(
                            move || folded() && hidden.get().is_some(),
                            move || {
                                let labels = count_labels.clone();
                                div()
                                    .display(Display::Flex)
                                    .gap(4.0)
                                    .text_color(move || c.get().fg_subtle)
                                    .child(text("·"))
                                    .child(
                                        text_bound(move || labels.count(hidden.get().unwrap_or(0)))
                                            .named("long-message-count")
                                            .tabular_nums(true),
                                    )
                            },
                        ))
                        .child(
                            icon(Icon::ChevronDown)
                                .size(12.0)
                                .text_color(move || c.get().fg_subtle)
                                .rotate(move || if folded() { 0.0 } else { 180.0 }),
                        )
                }))
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_split_on_blank_lines() {
        assert_eq!(paragraphs("a\nb\n\n\nc\n"), vec!["a\nb".to_owned(), "c".to_owned()]);
    }

    #[test]
    fn collapse_ends_on_the_last_break_in_range_else_on_a_line() {
        // Paragraphs of 2, 4, 3 and 3 lines with a line between them.
        let rows = [(0.0, 48.0), (72.0, 168.0), (192.0, 264.0), (288.0, 360.0)];
        assert_eq!(collapse_at(&rows, 360.0, 288.0, 0.4), Some(312.0));
        assert_eq!(collapse_at(&rows, 360.0, 200.0, 0.4), Some(216.0));
        // A break above the floor does not count: it cuts on a line.
        assert_eq!(collapse_at(&rows, 360.0, 60.0, 0.4), Some(72.0));
        // Nothing hidden: no fold.
        assert_eq!(collapse_at(&rows[..1], 48.0, 288.0, 0.4), None);
        assert_eq!(hidden_lines(&rows, 216.0), 3 + 3);
        assert_eq!(hidden_lines(&rows, 312.0), 3);
    }
}
