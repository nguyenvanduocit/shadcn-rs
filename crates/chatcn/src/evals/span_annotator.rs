//! Span annotator: select words in a model's output and tag them. Click a word to start a selection and shift-click
//! another to stretch it, or pick a whole sentence from the keyboard with the sentence picker; then choose a tag.
//! Selections are whole words, so they never start or end on a space. Each tag draws its own underline shape (wavy,
//! solid, dotted, dashed, in turn) on a soft tint, so tags differ without hue, and every tagged span carries its tag
//! in hidden text. The tagged spans are listed under the text, each with its quote and a remove button.
//!
//! Offsets are in characters (Unicode scalar values) of `text`, end exclusive.

use std::rc::Rc;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, native_select, native_select_option};

use super::review_parts::tone_of;
use super::scores_parts::{by_key, keys, sr_text};
use crate::data::DataTone;
use crate::data::parts::{canvas, now, stroke};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A tag a span can carry.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct SpanTag {
    /// Stable id; annotations name it.
    pub id: String,
    /// Its words.
    pub label: String,
    /// Its tint.
    pub tone: DataTone,
}

impl SpanTag {
    /// Tag `id` read as `label` in `tone`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, tone: DataTone) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tone,
        }
    }
}

/// A tagged span.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct SpanAnnotation {
    /// Stable id.
    pub id: String,
    /// The first character.
    pub start: usize,
    /// One past the last character.
    pub end: usize,
    /// The tag's id.
    pub tag: String,
}

impl SpanAnnotation {
    /// Annotation `id` tagging characters `start..end` with `tag`.
    #[must_use]
    pub fn new(id: impl Into<String>, start: usize, end: usize, tag: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            start,
            end,
            tag: tag.into(),
        }
    }
}

/// A span annotator's props.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SpanAnnotatorProps {
    /// The output to annotate.
    pub text: String,
    /// The tag set.
    pub tags: Vec<SpanTag>,
    /// The annotations, controlled; `None` lets the element keep them.
    pub annotations: Option<Vec<SpanAnnotation>>,
    /// The first annotations when the element keeps them.
    pub default_annotations: Vec<SpanAnnotation>,
    /// Told every change, with every annotation.
    pub on_annotations_change: Option<Callback<Vec<SpanAnnotation>>>,
}

impl SpanAnnotatorProps {
    /// Annotate `text` with `tags`.
    #[must_use]
    pub fn new(text: impl Into<String>, tags: Vec<SpanTag>) -> Self {
        Self {
            text: text.into(),
            tags,
            ..Self::default()
        }
    }
    setters!(annotations: Option<Vec<SpanAnnotation>>, default_annotations: Vec<SpanAnnotation>);

    /// Tell `f` every change.
    #[must_use]
    pub fn on_annotations_change(mut self, f: impl Fn(Vec<SpanAnnotation>) + 'static) -> Self {
        self.on_annotations_change = Some(Callback::new(f));
        self
    }
}

/// A word of the text: its characters `start..end` and its paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Word {
    start: usize,
    end: usize,
    paragraph: usize,
}

/// The words of `text` (runs without whitespace), in order.
fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut paragraph = 0_usize;
    let mut start: Option<usize> = None;
    let mut n = 0_usize;
    for (i, ch) in text.chars().enumerate() {
        n = i.saturating_add(1);
        if ch.is_whitespace() {
            if let Some(s) = start.take() {
                out.push(Word {
                    start: s,
                    end: i,
                    paragraph,
                });
            }
            if ch == '\n' {
                paragraph = paragraph.saturating_add(1);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        out.push(Word {
            start: s,
            end: n,
            paragraph,
        });
    }
    out
}

/// Characters `start..end` of `text`.
fn slice(text: &str, start: usize, end: usize) -> String {
    text.chars().skip(start).take(end.saturating_sub(start)).collect()
}

/// The sentences of `text` as word ranges: a sentence ends at a word ending in `.`, `!` or `?`, or at a paragraph.
fn sentences(text: &str, ws: &[Word]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut first = 0_usize;
    let chars: Vec<char> = text.chars().collect();
    for (i, w) in ws.iter().enumerate() {
        let last = w.end.checked_sub(1).and_then(|k| chars.get(k)).copied();
        let next_par = ws.get(i.saturating_add(1)).is_none_or(|n| n.paragraph != w.paragraph);
        if matches!(last, Some('.' | '!' | '?')) || next_par {
            out.push((first, i));
            first = i.saturating_add(1);
        }
    }
    out
}

/// The underline a tag at `index` in the tag set draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Wavy,
    Solid,
    Dotted,
    Dashed,
}

const fn line_of(index: usize) -> Line {
    match index % 4 {
        0 => Line::Wavy,
        1 => Line::Solid,
        2 => Line::Dotted,
        _ => Line::Dashed,
    }
}

/// An underline `w` wide in `c`.
fn underline(line: Line, c: gui::Color, w: f32) -> Vec<gui::Figure> {
    let y = 2.5;
    let flat = || gui::Path::builder().move_to(0.0, y).line_to(w, y);
    match line {
        Line::Solid => vec![stroke(flat(), c, 1.5, None)],
        Line::Dotted => vec![stroke(flat(), c, 1.5, Some(&[0.01, 3.5]))],
        Line::Dashed => vec![stroke(flat(), c, 1.5, Some(&[5.0, 3.0]))],
        Line::Wavy => {
            let mut p = gui::Path::builder().move_to(0.0, y);
            let mut x = 0.0_f32;
            while x < w {
                x += 1.0;
                p = p.line_to(x, y + 1.6 * (x * std::f32::consts::TAU / 6.0).sin());
            }
            vec![stroke(p, c, 1.25, None)]
        }
    }
}

/// An id no annotation has.
fn fresh_id(taken: &[SpanAnnotation]) -> String {
    let mut n = taken.len().saturating_add(1);
    loop {
        let id = format!("span-{n}");
        if taken.iter().all(|a| a.id != id) {
            return id;
        }
        n = n.saturating_add(1);
    }
}

type Commit = Rc<dyn Fn(Vec<SpanAnnotation>)>;

/// A span annotator.
#[must_use]
pub fn span_annotator<M>(props: impl IntoValue<SpanAnnotatorProps, M>) -> Element {
    let source: Value<SpanAnnotatorProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        // Kept annotations belong to the text they were made on: offsets into one text mean nothing in another, so a
        // new text starts with none.
        let local: Signal<(String, Vec<SpanAnnotation>)> = Signal::new(gui::untracked(|| {
            data.with(|p| (p.text.clone(), p.default_annotations.clone()))
        }));
        // The annotations that fit the text as it is now.
        let marks = Computed::new(move || {
            data.with(|p| {
                let n = p.text.chars().count();
                p.annotations
                    .clone()
                    .unwrap_or_else(|| local.with(|(t, v)| if *t == p.text { v.clone() } else { Vec::new() }))
                    .into_iter()
                    .filter(|a| a.start < a.end && a.end <= n)
                    .collect::<Vec<_>>()
            })
        });
        let ws = Computed::new(move || data.with(|p| words(&p.text)));
        // The selection as word indices `(anchor, focus)`.
        let picked: Signal<Option<(usize, usize)>> = Signal::new(None);
        // A selection is of words in one text: a new text drops it.
        let _ = gui::watch(
            move || data.with(|p| p.text.clone()),
            move |_, _| {
                if picked.get_untracked().is_some() {
                    picked.set(None);
                }
            },
        );
        let commit: Commit = Rc::new(move |next: Vec<SpanAnnotation>| {
            let p = now(&source);
            if p.annotations.is_none() {
                local.set((p.text.clone(), next.clone()));
            }
            if let Some(f) = p.on_annotations_change {
                let _ = f.call(next);
            }
        });
        div()
            .named("span-annotator")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(body(c, data, ws, marks, picked))
            .child(toolbar(c, data, ws, marks, picked, commit.clone()))
            .child(list(c, data, marks, commit))
            .into_element()
    })
    .into_element()
}

/// The words as nodes, by paragraph; rebuilt only when the text changes.
fn body(
    c: ChatcnHandle,
    data: Computed<SpanAnnotatorProps>,
    ws: Computed<Vec<Word>>,
    marks: Computed<Vec<SpanAnnotation>>,
    picked: Signal<Option<(usize, usize)>>,
) -> Div {
    div()
        .named("span-annotator-text")
        .padding(14.0)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .child(dynamic_view(
            move || data.with(|p| p.text.clone()),
            move |txt: &String| {
                let all = words(txt);
                let paragraphs = all.last().map_or(0, |w| w.paragraph.saturating_add(1));
                let txt = Rc::new(txt.clone());
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .children((0..paragraphs).map(move |par| {
                        let txt = txt.clone();
                        let in_par: Vec<(usize, Word)> = all
                            .iter()
                            .copied()
                            .enumerate()
                            .filter(|(_, w)| w.paragraph == par)
                            .collect();
                        let last = in_par.last().map(|(i, _)| *i);
                        div().display(Display::Flex).flex_wrap(true).children(
                            in_par
                                .into_iter()
                                .map(move |(i, w)| word(c, data, ws, marks, picked, &txt, i, w, Some(i) != last)),
                        )
                    }))
            },
        ))
}

/// What covers word `w`: the annotation and its tag's place in the tag set.
fn cover(p: &SpanAnnotatorProps, marks: &[SpanAnnotation], w: Word) -> Option<(SpanAnnotation, usize, SpanTag)> {
    marks.iter().find(|a| a.start < w.end && w.start < a.end).and_then(|a| {
        p.tags
            .iter()
            .position(|t| t.id == a.tag)
            .and_then(|k| p.tags.get(k).map(|t| (a.clone(), k, t.clone())))
    })
}

#[expect(clippy::too_many_arguments, reason = "one word reads the element's whole state")]
fn word(
    c: ChatcnHandle,
    data: Computed<SpanAnnotatorProps>,
    ws: Computed<Vec<Word>>,
    marks: Computed<Vec<SpanAnnotation>>,
    picked: Signal<Option<(usize, usize)>>,
    txt: &str,
    i: usize,
    w: Word,
    space: bool,
) -> Div {
    let covered = Computed::new(move || data.with(|p| marks.with(|m| cover(p, m, w))));
    let selected = move || picked.get().is_some_and(|(a, b)| a.min(b) <= i && i <= a.max(b));
    // The last word of a span says its tag in hidden text.
    let ends_span = move || {
        covered.with(|cv| {
            cv.as_ref()
                .is_some_and(|(a, _, _)| ws.with(|all| all.get(i.saturating_add(1)).is_none_or(|n| n.start >= a.end)))
        })
    };
    let shown = slice(txt, w.start, w.end);
    div()
        .named("span-annotator-word")
        .position(Position::Relative)
        .padding_bottom(3.0)
        .margin_right(if space { 4.0 } else { 0.0 })
        .radius(2.0)
        .background(move || {
            let t = c.get();
            if selected() {
                t.accent.opacity(0.28)
            } else {
                covered
                    .with(|cv| cv.as_ref().map(|(_, _, tag)| tone_of(c, tag.tone).opacity(0.13)))
                    .unwrap_or(gui::Color::TRANSPARENT)
            }
        })
        .cursor(Cursor::Text)
        .on_click(move |ev| {
            let anchor = picked.get_untracked().map(|(a, _)| a);
            match anchor {
                Some(a) if ev.modifiers.shift => picked.set(Some((a, i))),
                _ => picked.set(Some((i, i))),
            }
        })
        .child(
            text(shown)
                .text_size(14.0)
                .line_height(1.6)
                .text_color(move || c.get().fg),
        )
        .child(show(
            move || covered.with(Option::is_some),
            move || {
                div()
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(if space { -4.0 } else { 0.0 })
                    .bottom(0.0)
                    .height(5.0)
                    .overflow(Overflow::Hidden)
                    .child(
                        canvas(move || {
                            covered
                                .with(|cv| {
                                    cv.as_ref()
                                        .map(|(_, k, tag)| underline(line_of(*k), tone_of(c, tag.tone), 400.0))
                                })
                                .unwrap_or_default()
                        })
                        .width(400.0)
                        .height(5.0),
                    )
            },
        ))
        .child(show(ends_span, move || {
            sr_text(move || {
                covered.with(|cv| {
                    cv.as_ref()
                        .map(|(_, _, t)| format!(" (tagged {})", t.label))
                        .unwrap_or_default()
                })
            })
        }))
}

/// The selection's quote and the tags to give it, and the sentence picker.
fn toolbar(
    c: ChatcnHandle,
    data: Computed<SpanAnnotatorProps>,
    ws: Computed<Vec<Word>>,
    marks: Computed<Vec<SpanAnnotation>>,
    picked: Signal<Option<(usize, usize)>>,
    commit: Commit,
) -> Div {
    let range = Computed::new(move || {
        picked.get().and_then(|(a, b)| {
            ws.with(|all| {
                let (lo, hi) = (a.min(b), a.max(b));
                Some((all.get(lo)?.start, all.get(hi)?.end))
            })
        })
    });
    let sentence_list = Computed::new(move || {
        data.with(|p| {
            ws.with(|all| {
                sentences(&p.text, all)
                    .into_iter()
                    .filter_map(|(a, b)| Some((a, b, slice(&p.text, all.get(a)?.start, all.get(b)?.end))))
                    .collect::<Vec<_>>()
            })
        })
    });
    let apply = move |tag: String| {
        let Some((start, end)) = range.get_untracked() else {
            return;
        };
        let mut next = marks.get_untracked();
        next.retain(|a| a.end <= start || end <= a.start);
        let id = fresh_id(&marks.get_untracked());
        next.push(SpanAnnotation::new(id, start, end, tag));
        next.sort_by_key(|a| a.start);
        commit(next);
        picked.set(None);
    };
    div()
        .named("span-annotator-toolbar")
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(8.0)
        .child(
            native_select(move || {
                let mut entries = vec![native_select_option("", "Pick a sentence")];
                entries.extend(sentence_list.with(|l| {
                    l.iter()
                        .enumerate()
                        .map(|(k, (_, _, s))| native_select_option(&k.to_string(), &clip(s, 60)))
                        .collect::<Vec<_>>()
                }));
                entries
            })
            .value(move || {
                let at = picked.get().and_then(|(a, b)| {
                    sentence_list.with(|l| l.iter().position(|(x, y, _)| *x == a.min(b) && *y == a.max(b)))
                });
                at.map_or_else(String::new, |k| k.to_string())
            })
            .on_change(move |v: String| {
                let at = v.parse::<usize>().ok();
                let span = at.and_then(|k| sentence_list.with_untracked(|l| l.get(k).map(|(a, b, _)| (*a, *b))));
                picked.set(span);
            })
            .class(|d, chevron| {
                (
                    d.named("span-annotator-sentence")
                        .aria_label("Select a sentence")
                        .width(220.0),
                    chevron,
                )
            }),
        )
        .child(
            show(
                move || range.with(Option::is_some),
                move || {
                    let apply = apply.clone();
                    div()
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .child(
                            text_bound(move || {
                                range
                                    .get()
                                    .map(|(a, b)| {
                                        format!("Tag “{}” as", clip(&data.with(|p| slice(&p.text, a, b)), 40))
                                    })
                                    .unwrap_or_default()
                            })
                            .named("span-annotator-selection")
                            .text_size(12.5)
                            .text_color(move || c.get().fg_muted),
                        )
                        .child(each(
                            move || data.with(|p| p.tags.iter().map(|t| t.id.clone()).collect::<Vec<_>>()),
                            Clone::clone,
                            move |row| {
                                let apply = apply.clone();
                                let id = row.key();
                                let tag = Computed::new(move || {
                                    data.with(|p| p.tags.iter().find(|t| t.id == id).cloned().unwrap_or_default())
                                });
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("span-annotator-tag")
                                    .child(
                                        div()
                                            .aria_hidden(true)
                                            .size(8.0)
                                            .radius(999.0)
                                            .background(move || tone_of(c, tag.with(|t| t.tone))),
                                    )
                                    .child(text_bound(move || tag.with(|t| t.label.clone())))
                                    .on_click(move |_| apply(tag.with_untracked(|t| t.id.clone())))
                            },
                        ))
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("span-annotator-cancel")
                                .child("Cancel")
                                .on_click(move |_| picked.set(None)),
                        )
                },
            )
            .or_else(move || {
                text("Select words, or pick a sentence, then choose a tag.")
                    .text_size(12.5)
                    .text_color(move || c.get().fg_subtle)
            }),
        )
}

/// `s` cut to `n` characters with an ellipsis.
fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(n.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// The tagged spans, in text order, each removable.
fn list(
    c: ChatcnHandle,
    data: Computed<SpanAnnotatorProps>,
    marks: Computed<Vec<SpanAnnotation>>,
    commit: Commit,
) -> Div {
    div()
        .named("span-annotator-list")
        .role(Role::List)
        .aria_label("Tagged spans")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(show(
            move || marks.with(Vec::is_empty),
            move || {
                text("Nothing tagged yet.")
                    .named("span-annotator-empty")
                    .text_size(12.5)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(each(
            move || marks.with(|m| keys(m.iter().map(|a| a.id.as_str()))),
            Clone::clone,
            move |row| {
                let commit = commit.clone();
                let k = row.key();
                let mark = Computed::new(move || {
                    marks.with(|m| by_key(m, &k, |a| a.id.as_str()).cloned().unwrap_or_default())
                });
                let tag = Computed::new(move || {
                    data.with(|p| {
                        mark.with(|a| {
                            p.tags
                                .iter()
                                .position(|t| t.id == a.tag)
                                .map(|i| (i, p.tags.get(i).cloned().unwrap_or_default()))
                        })
                    })
                });
                let quote = move || mark.with(|a| data.with(|p| slice(&p.text, a.start, a.end)));
                let label = move || tag.with(|t| t.as_ref().map(|(_, t)| t.label.clone()).unwrap_or_default());
                div()
                    .named("span-annotator-item")
                    .role(Role::ListItem)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(
                        div()
                            .aria_hidden(true)
                            .width(28.0)
                            .height(5.0)
                            .overflow(Overflow::Hidden)
                            .child(
                                canvas(move || {
                                    tag.with(|t| {
                                        t.as_ref()
                                            .map(|(i, t)| underline(line_of(*i), tone_of(c, t.tone), 28.0))
                                    })
                                    .unwrap_or_default()
                                })
                                .width(28.0)
                                .height(5.0),
                            ),
                    )
                    .child(
                        text_bound(label)
                            .text_size(12.5)
                            .font_weight(500)
                            .flex_shrink(0.0)
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        text_bound(move || format!("“{}”", clip(&quote(), 80)))
                            .min_width(0.0)
                            .flex_grow(1.0)
                            .line_clamp(1)
                            .text_size(12.5)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::IconSm)
                            .named("span-annotator-remove")
                            .aria_label(move || Some(format!("Remove {} on “{}”", label(), clip(&quote(), 40))))
                            .child(icon(Icon::X).aria_hidden(true))
                            .on_click(move |_| {
                                let id = mark.with_untracked(|a| a.id.clone());
                                let mut next = marks.get_untracked();
                                next.retain(|a| a.id != id);
                                commit(next);
                            }),
                    )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_sentences_follow_whitespace_and_stops() {
        let t = "Hi there. Yes!\nNew line here";
        let ws = words(t);
        assert_eq!(ws.len(), 6);
        assert_eq!(ws.first().map(|w| (w.start, w.end)), Some((0, 2)));
        assert_eq!(sentences(t, &ws), vec![(0, 1), (2, 2), (3, 5)]);
        assert_eq!(slice(t, 3, 8), "there");
    }
}
