//! A bottom sheet for an ongoing voice call.

use super::shell_parts::{action, col, control, modal, row, window_rows};
use super::shell_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::list::ListState;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element, IntoElement};
use gui::{Computed, Key, NamedKey, Role, Signal, div, text_bound};
use shadcn::SheetSide;

/// The phase of the call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoiceSheetState {
    /// Establishing the session.
    Connecting,
    /// Waiting for the speaker.
    #[default]
    Listening,
    /// Preparing a response.
    Thinking,
    /// Playing the response.
    Speaking,
    /// The call stopped unexpectedly.
    Error,
}

impl VoiceSheetState {
    fn label(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting",
            Self::Listening => "Listening",
            Self::Thinking => "Thinking",
            Self::Speaking => "Speaking",
            Self::Error => "Call interrupted",
        }
    }
}

/// One transcript segment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoiceSheetSegment {
    /// Stable segment id.
    pub id: String,
    /// Speaker name.
    pub speaker: String,
    /// Transcript text.
    pub text: String,
}
/// Configuration for voice sheet.
#[non_exhaustive]
#[derive(Clone)]
pub struct VoiceSheetProps {
    /// Call sheet visibility.
    pub open: Bind<bool>,
    /// Current call phase.
    pub state: Value<VoiceSheetState>,
    /// Transcript segments.
    pub segments: Value<Vec<VoiceSheetSegment>>,
    /// Elapsed seconds.
    pub elapsed: Value<u64>,
    /// Whether the microphone is muted.
    pub muted: Bind<bool>,
    /// Interrupt the current response.
    pub on_interrupt: Option<Callback<()>>,
    /// End the call.
    pub on_end: Option<Callback<()>>,
    /// Microphone level in 0–1.
    pub input_level: Value<f32>,
    /// Playback level in 0–1.
    pub output_level: Value<f32>,
    /// Demonstrate the level display.
    pub simulate: Value<bool>,
    /// Start in the full-height state.
    pub default_expanded: bool,
    /// Sheet heading.
    pub title: Value<String>,
}

impl Default for VoiceSheetProps {
    fn default() -> Self {
        Self {
            open: Bind::default_value(false),
            state: Value::Fixed(VoiceSheetState::Listening),
            segments: Value::Fixed(Vec::new()),
            elapsed: Value::Fixed(0),
            muted: Bind::default_value(false),
            on_interrupt: None,
            on_end: None,
            input_level: Value::Fixed(0.0),
            output_level: Value::Fixed(0.0),
            simulate: Value::Fixed(false),
            default_expanded: false,
            title: Value::Fixed("Voice call".into()),
        }
    }
}

impl VoiceSheetProps {
    setters!(default_expanded: bool);
    reactive!(state: VoiceSheetState, segments: Vec<VoiceSheetSegment>, elapsed: u64, input_level: f32, output_level: f32, simulate: bool, title: String);
    handler!(on_interrupt: (), on_end: ());
    binding!(open, bool, open_model, default_open, on_open_change);
    binding!(muted, bool, muted_model, default_muted, on_muted_change);
}

/// A bottom sheet for an ongoing voice call.
pub fn voice_sheet(props: VoiceSheetProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let muted = use_model(props.muted);
        let transcript = ListState::new(28.0);
        transcript.fit_rows(Some(360.0));
        let segments = Computed::new(move || read(&props.segments));
        let expanded = Signal::new(props.default_expanded);
        let c = crate::use_chatcn();
        let end = props.on_end;
        let end_key = end.clone();
        let end_button = move || {
            if !open.get_untracked().unwrap_or_default() {
                return;
            }
            if let Some(f) = &end {
                f.call(());
            }
            open.set(false);
        };
        let close = end_button.clone();
        let sheet = shadcn::sheet(SheetSide::Bottom, text_bound(move || read(&props.title)), move |p| {
            let end = end_button.clone();
            p.named("voice-sheet-panel")
                .background(move || c.get().surface)
                .max_height(move || pct(if expanded.get() { 95.0 } else { 50.0 }))
                .child(
                    action("voice-sheet-grabber", "Resize call sheet", move || {
                        expanded.set(!expanded.get_untracked())
                    })
                    .on_key_down(move |e| match e.key {
                        Key::Named(NamedKey::ArrowUp) => {
                            expanded.set(true);
                            true
                        }
                        Key::Named(NamedKey::ArrowDown) => {
                            if expanded.get_untracked() {
                                expanded.set(false);
                            } else {
                                end();
                            }
                            true
                        }
                        _ => false,
                    }),
                )
                .child(
                    col(8.0)
                        .padding(16.0)
                        .align_items(Align::Center)
                        .child(
                            div()
                                .named("voice-sheet-orb")
                                .size(move || {
                                    let level = read(&props.input_level).max(read(&props.output_level));
                                    56.0 + 24.0
                                        * if read(&props.simulate) {
                                            level.max(0.4)
                                        } else {
                                            level.clamp(0.0, 1.0)
                                        }
                                })
                                .radius(64.0)
                                .background(move || c.get().accent),
                        )
                        .child(text_bound(move || read(&props.state).label().to_owned()).role(Role::Status))
                        .child(text_bound(move || {
                            let t = read(&props.elapsed);
                            format!("{:02}:{:02}", t / 60, t % 60)
                        }))
                        .child(
                            row(8.0)
                                .child(
                                    control("voice-sheet-mute", move || {
                                        if muted.get().unwrap_or_default() {
                                            "Unmute".into()
                                        } else {
                                            "Mute".into()
                                        }
                                    })
                                    .on_click(move |_| muted.set(!muted.get_untracked().unwrap_or_default())),
                                )
                                .children(props.on_interrupt.into_iter().map(|f| {
                                    action("voice-sheet-interrupt", "Interrupt", move || {
                                        f.call(());
                                    })
                                }))
                                .child(action("voice-sheet-end", "End call", close)),
                        ),
                )
                .child(show(
                    move || expanded.get(),
                    move || {
                        col(6.0)
                            .padding(12.0)
                            .max_height(360.0)
                            .overflow(Overflow::Scroll)
                            .child(window_rows(
                                &transcript,
                                segments,
                                |s| &s.id,
                                |item| text_bound(move || item.with(|s| format!("{}: {}", s.speaker, s.text))),
                            ))
                    },
                ))
        });
        col(0.0)
            .named("voice-sheet")
            .on_window_key(move |e| {
                if e.key == Key::Named(NamedKey::Escape) && open.get_untracked().unwrap_or_default() {
                    if let Some(f) = &end_key {
                        f.call(());
                    }
                    open.set(false);
                    true
                } else {
                    false
                }
            })
            .child(modal(sheet, open))
    })
    .into_element()
}
