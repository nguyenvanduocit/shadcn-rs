//! Edit song sections and check the meter of each line.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, col, field, panel, row, use_chatcn, window};
use gui::component::each;
use gui::{Callback, NamedKey, Role, div, text_bound};

/// The place of a section in a song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LyricsSectionKind {
    /// Opening section.
    Intro,
    /// Narrative section.
    #[default]
    Verse,
    /// Lead into the chorus.
    PreChorus,
    /// Refrain.
    Chorus,
    /// Contrasting section.
    Bridge,
    /// Closing section.
    Outro,
}
impl LyricsSectionKind {
    fn title(self) -> &'static str {
        match self {
            Self::Intro => "Intro",
            Self::Verse => "Verse",
            Self::PreChorus => "Pre-chorus",
            Self::Chorus => "Chorus",
            Self::Bridge => "Bridge",
            Self::Outro => "Outro",
        }
    }
}

/// A labeled section and its plain-text lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LyricsSection {
    /// Stable section id.
    pub id: String,
    /// Section kind.
    pub kind: LyricsSectionKind,
    /// Lyrics in order.
    pub lines: Vec<String>,
}

/// Estimate syllables in an English lyric by vowel runs.
pub fn estimate_lyric_syllables(line: &str) -> usize {
    line.split(|c: char| !c.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let word = word.to_ascii_lowercase();
            let mut previous = false;
            let mut groups = 0_usize;
            for letter in word.chars() {
                let vowel = "aeiouy".contains(letter);
                if vowel && !previous {
                    groups = groups.saturating_add(1);
                }
                previous = vowel;
            }
            if word.ends_with('e') && !word.ends_with("le") {
                groups = groups.saturating_sub(1);
            }
            groups.max(1)
        })
        .sum()
}

/// Inputs to [lyrics_editor].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LyricsEditorProps {
    /// sections.
    pub sections: Vec<LyricsSection>,
    /// on sections change.
    pub on_sections_change: Option<Callback<Vec<LyricsSection>>>,
    /// on regenerate.
    pub on_regenerate: Option<Callback<LyricsSection>>,
    /// regenerating.
    pub regenerating: Option<String>,
    /// errors.
    pub errors: std::collections::BTreeMap<String, String>,
}

impl Default for LyricsEditorProps {
    fn default() -> Self {
        Self {
            sections: Default::default(),
            on_sections_change: Default::default(),
            on_regenerate: Default::default(),
            regenerating: Default::default(),
            errors: Default::default(),
        }
    }
}

impl LyricsEditorProps {
    /// Sets sections.
    #[must_use]
    pub fn sections(mut self, value: Vec<LyricsSection>) -> Self {
        self.sections = value;
        self
    }

    /// Installs the on sections change handler.
    #[must_use]
    pub fn on_sections_change(mut self, handler: impl Fn(Vec<LyricsSection>) + 'static) -> Self {
        self.on_sections_change = Some(Callback::new(handler));
        self
    }

    /// Installs the on regenerate handler.
    #[must_use]
    pub fn on_regenerate(mut self, handler: impl Fn(LyricsSection) + 'static) -> Self {
        self.on_regenerate = Some(Callback::new(handler));
        self
    }

    /// Sets regenerating.
    #[must_use]
    pub fn regenerating(mut self, value: Option<String>) -> Self {
        self.regenerating = value;
        self
    }

    /// Sets errors.
    #[must_use]
    pub fn errors(mut self, value: std::collections::BTreeMap<String, String>) -> Self {
        self.errors = value;
        self
    }
}

/// Edit song sections and check the meter of each line.
pub fn lyrics_editor<M>(props: impl IntoValue<LyricsEditorProps, M>) -> Element {
    let props: Value<LyricsEditorProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let sections = Computed::new(move || data.with(|p| p.sections.clone()));
        panel(c, "lyrics-editor")
            .padding(12.0)
            .gap(8.0)
            .child(text_bound(move || {
                if sections.with(Vec::is_empty) {
                    "No lyrics yet"
                } else {
                    "Lyrics"
                }
                .to_owned()
            }))
            .child(window(
                sections,
                |s| s.id.clone(),
                500.0,
                move |section| {
                    let label = move || {
                        section.with(|s| {
                            sections.with(|all| {
                                let number = all
                                    .iter()
                                    .take_while(|other| other.id != s.id)
                                    .filter(|other| other.kind == s.kind)
                                    .count()
                                    .saturating_add(1);
                                format!("{} {number}", s.kind.title())
                            })
                        })
                    };
                    let update = move |edit: &dyn Fn(&mut Vec<String>)| {
                        source.now(|p| {
                            let id = section.with_untracked(|s| s.id.clone());
                            let mut next = p.sections.clone();
                            if let (Some(target), Some(change)) =
                                (next.iter_mut().find(|s| s.id == id), &p.on_sections_change)
                            {
                                edit(&mut target.lines);
                                change.call(next);
                            }
                        })
                    };
                    col(5.0)
                        .role(Role::Group)
                        .aria_label(move || Some(label()))
                        .child(text_bound(label))
                        .child(each(
                            move || (0..section.with(|s| s.lines.len())).collect::<Vec<_>>(),
                            |i| *i,
                            move |line| {
                                let index = line.key();
                                let value = move || section.with(|s| s.lines.get(index).cloned().unwrap_or_default());
                                row(6.0)
                                    .child(field(
                                        shadcn::input()
                                            .named("lyrics-editor-line")
                                            .read_only(move || data.with(|p| p.on_sections_change.is_none()))
                                            .map(move |el| {
                                                el.aria_label(move || {
                                                    Some(format!("{}, line {}", label(), index.saturating_add(1)))
                                                })
                                                .on_key_down(
                                                    move |ev| {
                                                        if source.now(|p| p.on_sections_change.is_none()) {
                                                            return false;
                                                        }
                                                        if ev.is(NamedKey::Enter) {
                                                            update(&|lines| {
                                                                let at = index.saturating_add(1);
                                                                if at <= lines.len() {
                                                                    lines.insert(at, String::new());
                                                                }
                                                            });
                                                        } else if ev.is(NamedKey::Backspace)
                                                            && gui::untrack(value).is_empty()
                                                        {
                                                            update(&|lines| {
                                                                if index < lines.len() {
                                                                    lines.remove(index);
                                                                }
                                                            });
                                                        } else {
                                                            return false;
                                                        }
                                                        true
                                                    },
                                                )
                                            }),
                                        value,
                                        move |next| {
                                            update(&|lines| {
                                                if let Some(line) = lines.get_mut(index) {
                                                    line.clone_from(&next);
                                                }
                                            })
                                        },
                                    ))
                                    .child(text_bound(move || {
                                        let count = estimate_lyric_syllables(&value());
                                        let median = section.with(|s| {
                                            let mut all = s
                                                .lines
                                                .iter()
                                                .map(|line| estimate_lyric_syllables(line))
                                                .collect::<Vec<_>>();
                                            all.sort_unstable();
                                            all.get(all.len() / 2).copied().unwrap_or(count)
                                        });
                                        if count.abs_diff(median) >= 4 {
                                            format!("{count} syllables · check meter")
                                        } else {
                                            format!("{count} syllables")
                                        }
                                    }))
                            },
                        ))
                        .child(action(
                            "lyrics-editor-rewrite",
                            move || {
                                if data.with(|p| p.regenerating.as_ref() == Some(&section.with(|s| s.id.clone()))) {
                                    "Rewriting…"
                                } else {
                                    "Rewrite section"
                                }
                                .into()
                            },
                            move || {
                                data.with(|p| {
                                    p.on_regenerate.is_none()
                                        || p.regenerating.as_ref() == Some(&section.with(|s| s.id.clone()))
                                })
                            },
                            move || {
                                source.now(|p| {
                                    if let Some(rewrite) = &p.on_regenerate {
                                        rewrite.call(section.get_untracked());
                                    }
                                })
                            },
                        ))
                        .child(div().role(Role::Alert).child(text_bound(move || {
                            data.with(|p| section.with(|s| p.errors.get(&s.id).cloned().unwrap_or_default()))
                        })))
                },
            ))
    })
    .into_element()
}
