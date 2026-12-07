//! Meeting notes after the assistant reads the transcript: your lines stay in ink, what it added sits a gray step
//! back, editing an added line makes it yours, and every added line jumps to the moment it came from.
//!
//! Provenance is carried twice, by the gray step and by the bullet (filled for yours, a ring for added lines), and
//! each line is a textbox named `Your note` or `Added from the transcript`, so it survives grayscale and is spoken.
//! Lines are edited in place: Enter or leaving the line saves it when its text changed, Escape reverts it. An added
//! line whose text changed turns ink at once. A line with a moment has a source button that says the time it plays
//! and is pressed while its line is active. Show only mine filters the additions out without losing them. Read only
//! (`disabled`) locks the lines; sources still play. Your notes stay visible under an error.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, NamedKey, Role, TextField, Toggled, div, text, text_bound, text_input};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use super::parts::{Latest, col, glyph, row};
use crate::computer_use::clock_text;
use crate::conversation::{CaretStatus, StreamingCaretProps, streaming_caret};
use crate::evals::scores_parts::OnePress;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Who wrote a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoteAuthor {
    /// You.
    #[default]
    You,
    /// The assistant, from the transcript.
    Ai,
}

/// One line of the notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct NoteLine {
    /// Unique id.
    pub id: String,
    /// Its words.
    pub text: String,
    /// Who wrote it.
    pub author: NoteAuthor,
    /// The moment it came from, in ms: shows the source button.
    pub at: Option<u64>,
    /// How far it is indented.
    pub depth: u8,
    /// An added line you changed: it reads as yours.
    pub edited: bool,
}

impl NoteLine {
    /// Your line `id`.
    #[must_use]
    pub fn yours(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            ..Self::default()
        }
    }

    /// A line `id` added from the transcript.
    #[must_use]
    pub fn added(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            author: NoteAuthor::Ai,
            ..Self::default()
        }
    }

    setters!(at: Option<u64>, depth: u8, edited: bool);

    /// Whether it reads as yours: written by you, or an added line you edited.
    #[must_use]
    pub fn is_mine(&self) -> bool {
        self.author == NoteAuthor::You || self.edited
    }
}

/// A section of the notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct NoteSection {
    /// Unique id.
    pub id: String,
    /// Its heading.
    pub title: String,
    /// Its lines.
    pub lines: Vec<NoteLine>,
}

impl NoteSection {
    /// Section `id` titled `title`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, lines: Vec<NoteLine>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            lines,
        }
    }
}

/// Where the notes are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotesStatus {
    /// During the meeting: nothing added yet.
    #[default]
    Idle,
    /// Reading the transcript.
    Loading,
    /// Adding lines: the caret sits on the newest.
    Enhancing,
    /// Done.
    Done,
    /// It failed; your notes stay.
    Error,
}

/// What enhanced notes show.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct EnhancedNotesProps {
    /// The heading.
    pub title: String,
    /// The line under it.
    pub meta: Option<String>,
    /// The notes.
    pub sections: Vec<NoteSection>,
    /// Where they are.
    pub status: NotesStatus,
    /// What went wrong.
    pub error: Option<String>,
    /// The line whose moment is playing.
    pub active_line_id: Option<String>,
    /// Read only; sources still play.
    pub disabled: bool,
    /// Replaces the empty hint.
    pub empty: Option<String>,
    /// A line saved with new text: `f(id, text)`.
    pub on_line_change: Option<Callback<(String, String)>>,
    /// A source button: `f(line)`. Without it lines show no source.
    pub on_source: Option<Callback<NoteLine>>,
    /// Retry after an error.
    pub on_retry: Option<Callback<()>>,
}

impl EnhancedNotesProps {
    /// Notes titled `title`.
    #[must_use]
    pub fn new(title: impl Into<String>, sections: Vec<NoteSection>) -> Self {
        Self {
            title: title.into(),
            sections,
            ..Self::default()
        }
    }

    setters!(
        title: String,
        meta: Option<String>,
        sections: Vec<NoteSection>,
        status: NotesStatus,
        error: Option<String>,
        active_line_id: Option<String>,
        disabled: bool,
        empty: Option<String>,
    );

    /// A line saved: `f(id, text)`.
    #[must_use]
    pub fn on_line_change(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.on_line_change = Some(Callback::new(move |(id, t)| f(id, t)));
        self
    }

    /// A source button: `f(line)`.
    #[must_use]
    pub fn on_source(mut self, f: impl Fn(NoteLine) + 'static) -> Self {
        self.on_source = Some(Callback::new(f));
        self
    }

    /// Retry: `f()`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    fn line(&self, id: &str) -> Option<NoteLine> {
        self.sections
            .iter()
            .flat_map(|s| s.lines.iter())
            .find(|l| l.id == id)
            .cloned()
    }

    /// The newest added line: where the caret sits while enhancing.
    fn newest_added(&self) -> Option<String> {
        self.sections
            .iter()
            .flat_map(|s| s.lines.iter())
            .rfind(|l| l.author == NoteAuthor::Ai)
            .map(|l| l.id.clone())
    }

    fn counts(&self) -> (usize, usize) {
        let all = || self.sections.iter().flat_map(|s| s.lines.iter());
        (
            all().filter(|l| l.is_mine()).count(),
            all().filter(|l| !l.is_mine()).count(),
        )
    }
}

/// Enhanced notes being built; see [`enhanced_notes`].
#[must_use]
pub struct EnhancedNotes {
    props: Value<EnhancedNotesProps>,
    show_added: Bind<bool>,
}

/// Meeting notes with the assistant's additions (`props` a value or a closure).
pub fn enhanced_notes<M>(props: impl IntoValue<EnhancedNotesProps, M>) -> EnhancedNotes {
    EnhancedNotes {
        props: props.into_value(),
        show_added: Bind::default_value(true),
    }
}

impl EnhancedNotes {
    bind_setters!(show_added: bool, show_added_model, show_added, default_show_added, on_show_added_change);
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<EnhancedNotesProps>,
    latest: Latest<EnhancedNotesProps>,
}

/// One line: its bullet, its field and its source button.
fn line_row(cx: Cx, r: gui::component::Row<NoteLine, String>) -> gui::Div {
    let Cx { c, data, latest } = cx;
    let id = r.key();
    // The field starts from the line as it is now; later text flows in through the watch below.
    let field = TextField::new(r.item_untracked().text);
    let i = Interaction::new();
    // Text from the data flows in unless you are editing a change of your own.
    let _incoming = gui::watch(
        move || r.with_item(|l| l.text.clone()),
        move |new, old| {
            let mine_now = field.with_value(|v| v != old.as_str());
            if !(i.focused() && mine_now) && field.with_value(|v| v != new.as_str()) {
                field.set_text(new.clone());
            }
        },
    );
    let changed = move || field.with_value(|v| r.with_item(|l| l.text != v));
    let ink = move || r.with_item(NoteLine::is_mine) || changed();
    let save_id = id.clone();
    let save = move || {
        let t = field.text();
        if r.item_untracked().text == t || data.with_untracked(|p| p.disabled) {
            return;
        }
        if let Some(f) = latest.now(|p| p.on_line_change.clone()) {
            f.call((save_id.clone(), t));
        }
    };
    let save_on_blur = save.clone();
    let _blur = gui::watch(
        move || i.focused(),
        move |f, was| {
            if !*f && *was {
                save_on_blur();
            }
        },
    );
    let newest = {
        let id = id.clone();
        move || data.with(|p| p.status == NotesStatus::Enhancing && p.newest_added().as_deref() == Some(id.as_str()))
    };
    let active = {
        let id = id.clone();
        Computed::new(move || data.with(|p| p.active_line_id.as_deref() == Some(id.as_str())))
    };
    let active = move || active.get();
    let src_id = id;
    row(10.0)
        .named("enhanced-notes-line")
        .align_items(Align::Start)
        .padding_left(move || f32::from(r.with_item(|l| l.depth)) * 20.0)
        .child(
            div()
                .named("enhanced-notes-bullet")
                .aria_hidden(true)
                .margin_top(9.0)
                .flex_shrink(0.0)
                .size(5.0)
                .radius(2.5)
                .border(move || if ink() { 0.0 } else { 1.0 })
                .border_color(move || c.get().fg_subtle)
                .background(move || ink().then(|| c.get().fg)),
        )
        .child(
            row(0.0)
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_width(0.0)
                .align_items(Align::End)
                .child(
                    text_input(&field)
                        .named("enhanced-notes-field")
                        .interaction(i)
                        .multiline()
                        .aria_label(move || {
                            Some(if r.with_item(|l| l.author == NoteAuthor::Ai) {
                                "Added from the transcript".to_owned()
                            } else {
                                "Your note".to_owned()
                            })
                        })
                        .read_only(move || data.with(|p| p.disabled))
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .text_size(14.0)
                        .line_height(LineHeight::Px(23.0))
                        .text_color(move || if ink() { c.get().fg } else { c.get().fg_subtle })
                        .selection_color(move || Some(c.get().accent.opacity(0.3)))
                        .on_key_down(move |e| {
                            if e.is(NamedKey::Enter) && !e.modifiers.shift {
                                save();
                                return true;
                            }
                            if e.is(NamedKey::Escape) {
                                let was = r.item_untracked().text;
                                field.set_text(was);
                                return true;
                            }
                            false
                        }),
                )
                .child(show(newest, || {
                    streaming_caret(
                        StreamingCaretProps::default()
                            .text_size(14.0)
                            .status(CaretStatus::Streaming),
                    )
                })),
        )
        .child(show(
            move || r.with_item(|l| l.at.is_some()) && data.with(|p| p.on_source.is_some()),
            move || {
                let b = Interaction::new();
                let at = move || r.with_item(|l| l.at.unwrap_or(0));
                let src_id = src_id.clone();
                row(4.0)
                    .named("enhanced-notes-source")
                    .role(Role::Button)
                    .interaction(b)
                    .focusable()
                    .aria_label(move || Some(format!("Play from {}", clock_text(at()))))
                    .aria_pressed(move || Some(if active() { Toggled::True } else { Toggled::False }))
                    .flex_shrink(0.0)
                    .height(22.0)
                    .padding_x(6.0)
                    .radius(move || c.get().radius.sm)
                    .hit_slop(8.0)
                    .cursor(Cursor::Pointer)
                    .opacity(move || {
                        if active() || b.hovered() || b.focused() || i.focused() {
                            1.0
                        } else {
                            0.55
                        }
                    })
                    .transition(Properties::OPACITY)
                    .duration_ms(150.0)
                    .background(move || active().then(|| c.get().fill))
                    .text_color(move || if active() { c.get().fg } else { c.get().fg_subtle })
                    .ring(move || b.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        let Some(line) = data.with_untracked(|p| p.line(&src_id)) else {
                            return;
                        };
                        if let Some(f) = latest.now(|p| p.on_source.clone()) {
                            f.call(line);
                        }
                    })
                    .child(glyph(crate::composer::glyphs::play(), 9.0))
                    .child(
                        text_bound(move || clock_text(at()))
                            .aria_hidden(true)
                            .font_family(move || c.mono())
                            .text_size(11.0)
                            .tabular_nums(true),
                    )
            },
        ))
}

impl IntoElement for EnhancedNotes {
    fn into_element(self) -> Element {
        let Self { props, show_added } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let show_added = once::use_model(show_added);
            let showing = move || show_added.get().unwrap_or(true);
            let cx = Cx { c, data, latest };
            // Retry is answered by the app: held only while its callback runs.
            let retry = OnePress::new(|| ());
            let empty = move || data.with(|p| p.sections.iter().all(|s| s.lines.is_empty()));
            let header = col(6.0)
                .child(
                    text_bound(move || data.with(|p| p.title.clone()))
                        .role(Role::Heading)
                        .text_size(18.0)
                        .font_weight(600),
                )
                .child(show(
                    move || data.with(|p| p.meta.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.meta.clone().unwrap_or_default()))
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ));
            let legend = move || {
                row(14.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .child(
                        row(6.0)
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .size(5.0)
                                    .radius(2.5)
                                    .background(move || c.get().fg),
                            )
                            .child(
                                text_bound(move || format!("Yours {}", data.with(|p| p.counts().0)))
                                    .named("enhanced-notes-yours"),
                            ),
                    )
                    .child(
                        row(6.0)
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .size(5.0)
                                    .radius(2.5)
                                    .border(1.0)
                                    .border_color(move || c.get().fg_subtle),
                            )
                            .child(
                                text_bound(move || format!("Added {}", data.with(|p| p.counts().1)))
                                    .named("enhanced-notes-added"),
                            ),
                    )
                    .child(div().flex_grow(1.0))
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(glyph(gui::Icon::EyeOff, 14.0))
                            .child(text("Show only mine"))
                            .into_div()
                            .named("enhanced-notes-only-mine")
                            .aria_pressed(move || Some(if showing() { Toggled::False } else { Toggled::True }))
                            .on_click(move |_| show_added.set(!showing())),
                    )
            };
            let body = col(18.0).named("enhanced-notes-sections").child(each(
                move || data.with(|p| p.sections.clone()),
                |s: &NoteSection| s.id.clone(),
                move |sec| {
                    col(6.0)
                        .named("enhanced-notes-section")
                        .child(
                            text_bound(move || sec.with_item(|s| s.title.clone()))
                                .role(Role::Heading)
                                .text_size(14.0)
                                .font_weight(600),
                        )
                        .child(col(4.0).child(each(
                            move || {
                                let all = showing();
                                sec.with_item(|s| {
                                    s.lines
                                        .iter()
                                        .filter(|l| all || l.is_mine())
                                        .cloned()
                                        .collect::<Vec<_>>()
                                })
                            },
                            |l: &NoteLine| l.id.clone(),
                            move |r| line_row(cx, r),
                        )))
                },
            ));
            col(18.0)
                .named("enhanced-notes")
                .role(Role::Article)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .text_color(move || c.get().fg)
                .child(header)
                .child(show(move || !empty(), legend))
                .child(show(
                    move || data.with(|p| p.status == NotesStatus::Error),
                    move || {
                        row(10.0)
                            .named("enhanced-notes-error")
                            .role(Role::Alert)
                            .align_items(Align::Start)
                            .padding(12.0)
                            .radius(move || c.get().radius.lg)
                            .border(1.0)
                            .border_color(move || c.get().status.red.border)
                            .background(move || c.get().status.red.bg)
                            .child(
                                glyph(gui::Icon::CircleAlert, 14.0)
                                    .margin_top(3.0)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(
                                text_bound(move || {
                                    data.with(|p| p.error.clone().unwrap_or_else(|| "Enhancing stopped.".into()))
                                })
                                .flex_grow(1.0)
                                .flex_shrink(1.0)
                                .min_width(0.0)
                                .text_size(13.0),
                            )
                            .child(show(
                                move || data.with(|p| p.on_retry.is_some()),
                                move || {
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .child(text("Retry"))
                                        .into_div()
                                        .named("enhanced-notes-retry")
                                        .on_click(move |_| {
                                            retry.run(|| {
                                                if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                                    f.call(());
                                                }
                                            });
                                        })
                                },
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.status == NotesStatus::Loading),
                    move || {
                        text("Reading the transcript")
                            .named("enhanced-notes-loading")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .shimmer(crate::motion::shimmer())
                    },
                ))
                .child(show(
                    move || empty() && data.with(|p| p.status != NotesStatus::Loading),
                    move || {
                        text_bound(move || {
                            data.with(|p| {
                                p.empty.clone().unwrap_or_else(|| {
                                    "Jot rough notes during the meeting; they fill in from the transcript after.".into()
                                })
                            })
                        })
                        .named("enhanced-notes-empty")
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(body)
        })
        .into_element()
    }
}
