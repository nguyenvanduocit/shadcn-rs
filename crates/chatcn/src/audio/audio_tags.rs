//! Write expressive cues into a speech script.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{col, field, row, use_chatcn};
use gui::component::{each, show};
use gui::{Bind, KeyEvent, Live, NamedKey, Role, Signal, TextField, div, text_bound};

/// An expressive cue supplied by the speech model.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioTagInfo {
    /// Bare tag name.
    pub tag: String,
    /// Description for the picker.
    pub description: String,
    /// Group for the picker.
    pub group: String,
}
impl AudioTagInfo {
    /// Make a named cue.
    pub fn new(tag: &str, description: &str, group: &str) -> Self {
        Self {
            tag: tag.into(),
            description: description.into(),
            group: group.into(),
        }
    }
}

/// Editor text size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioTagsSize {
    /// 14 px.
    Sm,
    /// 15 px.
    #[default]
    Md,
    /// 16 px.
    Lg,
}

/// A run of plain text or a bracketed cue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioScriptPart {
    /// Literal text.
    Text(String),
    /// A cue without its brackets.
    Tag(String),
}

/// Split whole bracketed cues from the literal text without dropping incomplete input.
pub fn parse_script(text: &str) -> Vec<AudioScriptPart> {
    let mut parts = Vec::new();
    let mut literal = 0;
    let mut open = None;
    for (at, ch) in text.char_indices() {
        match ch {
            '[' => open = Some(at),
            '\n' => open = None,
            ']' => {
                if let Some(start) = open.take()
                    && let Some(tag) = text
                        .get(start.saturating_add(1)..at)
                        .filter(|tag| !tag.trim().is_empty())
                {
                    if let Some(prefix) = text.get(literal..start).filter(|s| !s.is_empty()) {
                        parts.push(AudioScriptPart::Text(prefix.into()));
                    }
                    parts.push(AudioScriptPart::Tag(tag.into()));
                    literal = at.saturating_add(1);
                }
            }
            _ => {}
        }
    }
    if let Some(tail) = text.get(literal..).filter(|s| !s.is_empty()) {
        parts.push(AudioScriptPart::Text(tail.into()));
    }
    parts
}

/// Return the spoken text with complete cues removed.
pub fn strip_tags(text: &str) -> String {
    parse_script(text)
        .into_iter()
        .filter_map(|part| match part {
            AudioScriptPart::Text(text) => Some(text),
            AudioScriptPart::Tag(_) => None,
        })
        .collect()
}

/// Find an unclosed tag ending at the caret, using byte offsets.
pub fn tag_query_at(text: &str, caret: usize) -> Option<(usize, &str)> {
    let before = text.get(..caret)?;
    let start = before.rfind('[')?;
    let query = before.get(start.saturating_add(1)..)?;
    (!query.contains([']', '\n', '\r'])).then_some((start, query))
}

/// Render a read-only script with cues separated visually.
pub fn audio_tag_text(text: impl Fn() -> String + 'static, tags: impl Fn() -> Vec<AudioTagInfo> + 'static) -> Element {
    let text = std::rc::Rc::new(text);
    let tags = std::rc::Rc::new(tags);
    once::component(move || {
        let c = use_chatcn();
        let text = text.clone();
        let tags = tags.clone();
        row(3.0).flex_wrap(true).child(each(
            move || parse_script(&text()).into_iter().enumerate().collect::<Vec<_>>(),
            |(index, _)| *index,
            move |part| {
                let tags = tags.clone();
                text_bound(move || {
                    part.with_item(|(_, part)| match part {
                        AudioScriptPart::Text(text) => text.clone(),
                        AudioScriptPart::Tag(tag) => format!("[{tag}]"),
                    })
                })
                .text_color(move || {
                    part.with_item(|(_, part)| match part {
                        AudioScriptPart::Text(_) => c.get().fg,
                        AudioScriptPart::Tag(tag) if tags().iter().any(|info| info.tag == *tag) => c.get().accent,
                        AudioScriptPart::Tag(_) => c.get().status.amber.fg,
                    })
                })
            },
        ))
    })
    .into_element()
}

/// Inputs to [audio_tags].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AudioTagsProps {
    /// value.
    pub value: Bind<String>,
    /// tags.
    pub tags: Vec<AudioTagInfo>,
    /// size.
    pub size: AudioTagsSize,
    /// min rows.
    pub min_rows: u16,
    /// surface.
    pub surface: bool,
    /// placeholder.
    pub placeholder: String,
    /// disabled.
    pub disabled: bool,
    /// read only.
    pub read_only: bool,
}

impl Default for AudioTagsProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            tags: vec![
                AudioTagInfo::new("whispers", "Quiet delivery", "Delivery"),
                AudioTagInfo::new("laughs", "Audible laughter", "Reaction"),
                AudioTagInfo::new("pause", "Brief silence", "Pacing"),
            ],
            size: Default::default(),
            min_rows: 3,
            surface: true,
            placeholder: Default::default(),
            disabled: Default::default(),
            read_only: Default::default(),
        }
    }
}

impl AudioTagsProps {
    /// Sets value.
    #[must_use]
    pub fn value(mut self, value: Bind<String>) -> Self {
        self.value = value;
        self
    }

    /// Sets tags.
    #[must_use]
    pub fn tags(mut self, value: Vec<AudioTagInfo>) -> Self {
        self.tags = value;
        self
    }

    /// Sets size.
    #[must_use]
    pub fn size(mut self, value: AudioTagsSize) -> Self {
        self.size = value;
        self
    }

    /// Sets min rows.
    #[must_use]
    pub fn min_rows(mut self, value: u16) -> Self {
        self.min_rows = value;
        self
    }

    /// Sets surface.
    #[must_use]
    pub fn surface(mut self, value: bool) -> Self {
        self.surface = value;
        self
    }

    /// Sets placeholder.
    #[must_use]
    pub fn placeholder(mut self, value: String) -> Self {
        self.placeholder = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }

    /// Sets read only.
    #[must_use]
    pub fn read_only(mut self, value: bool) -> Self {
        self.read_only = value;
        self
    }
}

/// Write expressive cues into a speech script.
pub fn audio_tags<M>(props: impl IntoValue<AudioTagsProps, M>) -> Element {
    let props: Value<AudioTagsProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let value = once::use_model(data.with_untracked(|p| p.value.clone()));
        let edit = TextField::new("");
        let dismiss = Signal::new(None::<(usize, String)>);
        let cursor = Signal::new(0_usize);
        let announcement = Signal::new(String::new());
        let options_ref = gui::access::NodeRef::new();
        let query = Computed::new(move || {
            edit.edit.with(|e| {
                if e.preedit().is_some() {
                    return None;
                }
                tag_query_at(e.text(), e.caret).map(|(at, q)| (at, q.to_owned()))
            })
        });
        let filtered = Computed::new(move || {
            let Some(q) = query.get() else { return Vec::new() };
            if dismiss.get().as_ref() == Some(&q) || data.with(|p| p.disabled || p.read_only) {
                return Vec::new();
            }
            data.with(|p| {
                p.tags
                    .iter()
                    .filter(|tag| tag.tag.to_lowercase().starts_with(&q.1.to_lowercase()))
                    .cloned()
                    .collect()
            })
        });
        let insert = move |tag: AudioTagInfo| {
            let Some((at, q)) = query.get_untracked() else { return };
            let mut script = gui::untrack(|| edit.text());
            let end = at.saturating_add(1).saturating_add(q.len());
            if script.get(at..end).is_none() {
                return;
            }
            let token = format!("[{}] ", tag.tag);
            script.replace_range(at..end, &token);
            edit.set_text(script.clone());
            edit.edit.update(|e| e.place(at.saturating_add(token.len()), false));
            value.set(script);
            announcement.set(format!("Inserted {}", tag.tag));
        };
        let key = move |ev: &KeyEvent| {
            let options = filtered.get_untracked();
            if options.is_empty() {
                return false;
            }
            let at = cursor.get_untracked().min(options.len().saturating_sub(1));
            if ev.is(NamedKey::Escape) {
                dismiss.set(query.get_untracked());
            } else if ev.is(NamedKey::ArrowDown) {
                cursor.set(at.saturating_add(1) % options.len());
            } else if ev.is(NamedKey::ArrowUp) {
                cursor.set(at.checked_sub(1).unwrap_or(options.len().saturating_sub(1)));
            } else if ev.is(NamedKey::Enter) || ev.is(NamedKey::Tab) {
                if let Some(tag) = options.get(at) {
                    insert(tag.clone());
                }
            } else {
                return false;
            }
            true
        };
        gui::watch(
            move || value.get().unwrap_or_default(),
            move |next, _| {
                if gui::untrack(|| edit.text()) != *next {
                    edit.set_text(next.clone());
                }
            },
        );
        col(4.0)
            .named("audio-tags")
            .child(field(
                shadcn::textarea()
                    .named("audio-tags-input")
                    .field(edit)
                    .placeholder(move || data.with(|p| p.placeholder.clone()))
                    .min_height(move || f32::from(data.with(|p| p.min_rows.max(1))) * 22.0)
                    .text_size(move || {
                        data.with(|p| match p.size {
                            AudioTagsSize::Sm => 14.0,
                            AudioTagsSize::Md => 15.0,
                            AudioTagsSize::Lg => 16.0,
                        })
                    })
                    .disabled(move || data.with(|p| p.disabled))
                    .read_only(move || data.with(|p| p.read_only))
                    .background(move || data.with(|p| p.surface.then(|| c.get().card)))
                    .map(move |el| {
                        el.role(Role::ComboBox)
                            .aria_label(Some("Speech script".into()))
                            .aria_expanded(move || Some(filtered.with(|tags| !tags.is_empty())))
                            .on_key_down(key)
                    }),
                move || value.get().unwrap_or_default(),
                move |next| {
                    dismiss.set(None);
                    cursor.set(0);
                    value.set(next);
                },
            ))
            .child(show(
                move || filtered.with(|tags| !tags.is_empty()),
                move || {
                    col(3.0)
                        .role(Role::ListBox)
                        .node_ref(Some(options_ref))
                        .aria_label(Some("Audio tags".into()))
                        .child(each(
                            move || filtered.get(),
                            |tag| tag.tag.clone(),
                            move |item| {
                                div()
                                    .named("audio-tags-option")
                                    .role(Role::ListBoxOption)
                                    .aria_selected(move || Some(cursor.get() == item.index()))
                                    .background(move || {
                                        if cursor.get() == item.index() {
                                            c.get().fill_active
                                        } else {
                                            c.get().card
                                        }
                                    })
                                    .child(text_bound(move || {
                                        item.with_item(|tag| format!("[{}]  {}", tag.tag, tag.description))
                                    }))
                                    .on_click(move |_| insert(item.item_untracked()))
                            },
                        ))
                },
            ))
            .child(
                div()
                    .aria_live(Live::Polite)
                    .child(text_bound(move || announcement.get())),
            )
            .child(row(4.0).child(each(
                move || {
                    parse_script(&value.get().unwrap_or_default())
                        .into_iter()
                        .enumerate()
                        .collect::<Vec<_>>()
                },
                |(index, _)| *index,
                move |item| {
                    text_bound(move || {
                        item.with_item(|(_, part)| match part {
                            AudioScriptPart::Text(text) => text.clone(),
                            AudioScriptPart::Tag(tag) => format!("[{tag}]"),
                        })
                    })
                    .text_color(move || {
                        item.with_item(|(_, part)| match part {
                            AudioScriptPart::Text(_) => c.get().fg,
                            AudioScriptPart::Tag(tag) if data.with(|p| p.tags.iter().any(|v| v.tag == *tag)) => {
                                c.get().accent
                            }
                            AudioScriptPart::Tag(_) => c.get().status.amber.fg,
                        })
                    })
                },
            )))
    })
    .into_element()
}
