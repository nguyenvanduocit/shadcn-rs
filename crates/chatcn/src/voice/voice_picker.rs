//! Choose a voice and control host-supplied sample playback.
use crate::{read, use_chatcn};
use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Element, div, text, text_bound};
use gui::{FocusHandle, NamedKey, Role, Toggled};
use shadcn::{ButtonSize, ButtonVariant, button};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoicePickerVariant {
    /// Inline.
    #[default]
    Inline,
    /// Popover.
    Popover,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoicePreviewState {
    /// Playing.
    #[default]
    Playing,
    /// Loading.
    Loading,
}

/// Available voice and its optional sample.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceOption {
    /// Stable voice id.
    pub id: String,
    /// Voice name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Search or classification labels.
    pub tags: Vec<String>,
    /// Optional sample URL.
    pub preview_url: Option<String>,
    /// Unavailable for selection.
    pub disabled: bool,
    /// Explanation to show for an unavailable voice.
    pub disabled_reason: Option<String>,
}

/// Error for one voice's preview.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoicePreviewError {
    /// Voice that failed.
    pub id: String,
    /// Suggested recovery.
    pub message: Option<String>,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct VoicePickerProps {
    /// Voices.
    pub voices: Value<Vec<VoiceOption>>,
    /// Value.
    pub value: Bind<Option<String>>,
    /// Variant.
    pub variant: Value<VoicePickerVariant>,
    /// Previewing.
    pub previewing: Value<Option<String>>,
    /// Preview state.
    pub preview_state: Value<VoicePreviewState>,
    /// Preview progress.
    pub preview_progress: Value<f32>,
    /// On preview.
    pub on_preview: Option<Callback<String>>,
    /// On stop preview.
    pub on_stop_preview: Option<Callback<()>>,
    /// Preview error.
    pub preview_error: Value<Option<VoicePreviewError>>,
    /// Loading.
    pub loading: Value<bool>,
    /// Disabled.
    pub disabled: Value<bool>,
    /// Label.
    pub label: Value<String>,
    /// Empty message.
    pub empty_message: Value<String>,
    /// Open.
    pub open: Bind<bool>,
}

impl Default for VoicePickerProps {
    fn default() -> Self {
        Self {
            voices: Value::Fixed(Vec::new()),
            value: Bind::default(),
            variant: Value::Fixed(VoicePickerVariant::Inline),
            previewing: Value::Fixed(None),
            preview_state: Value::Fixed(VoicePreviewState::Playing),
            preview_progress: Value::Fixed(0.0),
            on_preview: None,
            on_stop_preview: None,
            preview_error: Value::Fixed(None),
            loading: Value::Fixed(false),
            disabled: Value::Fixed(false),
            label: Value::Fixed("Voice".to_owned()),
            empty_message: Value::Fixed("No voices available".to_owned()),
            open: Bind::default(),
        }
    }
}

impl VoicePickerProps {
    setters!(value: Bind<Option<String>>, open: Bind<bool>);
    /// Bind voices to a value or getter.
    pub fn voices<M>(mut self, value: impl IntoValue<Vec<VoiceOption>, M>) -> Self {
        self.voices = value.into_value();
        self
    }

    /// Bind variant to a value or getter.
    pub fn variant<M>(mut self, value: impl IntoValue<VoicePickerVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Bind previewing to a value or getter.
    pub fn previewing<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.previewing = value.into_value();
        self
    }

    /// Bind preview state to a value or getter.
    pub fn preview_state<M>(mut self, value: impl IntoValue<VoicePreviewState, M>) -> Self {
        self.preview_state = value.into_value();
        self
    }

    /// Bind preview progress to a value or getter.
    pub fn preview_progress<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.preview_progress = value.into_value();
        self
    }

    /// Register the preview handler.
    pub fn on_preview(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_preview = Some(Callback::from(f));
        self
    }

    /// Register the stop preview handler.
    pub fn on_stop_preview(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop_preview = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind preview error to a value or getter.
    pub fn preview_error<M>(mut self, value: impl IntoValue<Option<VoicePreviewError>, M>) -> Self {
        self.preview_error = value.into_value();
        self
    }

    /// Bind loading to a value or getter.
    pub fn loading<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.loading = value.into_value();
        self
    }

    /// Bind disabled to a value or getter.
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }

    /// Bind label to a value or getter.
    pub fn label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.label = value.into_value();
        self
    }

    /// Bind empty message to a value or getter.
    pub fn empty_message<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.empty_message = value.into_value();
        self
    }
}
impl VoicePickerProps {
    /// Initial selection.
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(Some(id.into()));
        self
    }
    /// Report selection changes.
    pub fn on_value_change(mut self, f: impl Into<Callback<Option<String>>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
    /// Initial open state.
    pub fn default_open(mut self, v: bool) -> Self {
        self.open = self.open.with_default(v);
        self
    }
    /// Report open state changes.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}

/// Choose a voice from a radio list, with separate sample buttons.
pub fn voice_picker(p: VoicePickerProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let chosen = use_model(p.value.clone());
        let open = use_model(p.open.clone());
        let (root, state, trigger, popup, empty, rows, escape) = (
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        );
        let focus = FocusHandle::new();
        div()
            .named("voice-picker")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(6.0)
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Escape)
                    && read(&escape.variant) == VoicePickerVariant::Popover
                    && open.get_untracked() == Some(true)
                {
                    open.set(false);
                    if let Some(f) = &escape.on_stop_preview {
                        f.call(());
                    }
                    focus.focus();
                    true
                } else {
                    false
                }
            })
            .child(show(
                move || read(&root.variant) == VoicePickerVariant::Popover,
                move || {
                    let disabled = super::parts::live(&trigger.disabled);
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .track_focus(focus)
                        .named("voice-picker-trigger")
                        .disabled(disabled)
                        .child(text("Choose voice"))
                        .on_click(move |_| open.set(!open.get_untracked().unwrap_or_default()))
                },
            ))
            .child(show(
                move || read(&popup.variant) == VoicePickerVariant::Inline || open.get().unwrap_or_default(),
                move || {
                    let (state, empty, p, row_props) = (state.clone(), empty.clone(), p.clone(), rows.clone());
                    let voices = p.voices.clone();
                    let name = p.label;
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .role(Role::RadioGroup)
                        .aria_label(move || Some(read(&name)))
                        .child(dynamic_view(
                            move || {
                                if read(&state.loading) {
                                    0
                                } else if read(&state.voices).is_empty() {
                                    1
                                } else {
                                    2
                                }
                            },
                            move |view| match view {
                                0 => text("Loading voices").into_element(),
                                1 => {
                                    let copy = empty.empty_message.clone();
                                    text_bound(move || read(&copy)).into_element()
                                }
                                _ => {
                                    let (voices, p) = (voices.clone(), row_props.clone());
                                    div()
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .child(each(
                                            move || read(&voices),
                                            |v| v.id.clone(),
                                            move |row| {
                                                let (disabled, select, keys, description, visible, sample) =
                                                    (p.clone(), p.clone(), p.clone(), p.clone(), p.clone(), p.clone());
                                                let focus = FocusHandle::new();
                                                let selected = move || {
                                                    chosen.get().flatten().as_deref() == Some(row.key().as_str())
                                                };
                                                let option_key = row.key();
                                                div()
                                                    .named("voice-picker-option")
                                                    .display(Display::Flex)
                                                    .gap(8.0)
                                                    .align_items(Align::Center)
                                                    .child(
                                                        button(ButtonVariant::Ghost, ButtonSize::Default)
                                                            .into_div()
                                                            .track_focus(focus)
                                                            .role(Role::RadioButton)
                                                            .aria_checked(move || {
                                                                Some(if selected() {
                                                                    Toggled::True
                                                                } else {
                                                                    Toggled::False
                                                                })
                                                            })
                                                            .disabled(move || {
                                                                read(&disabled.disabled) || row.item().disabled
                                                            })
                                                            .child(text_bound(move || row.item().name))
                                                            .on_key_down(move |ev| {
                                                                let back = ev.is(NamedKey::ArrowUp)
                                                                    || ev.is(NamedKey::ArrowLeft);
                                                                if !back
                                                                    && !ev.is(NamedKey::ArrowDown)
                                                                    && !ev.is(NamedKey::ArrowRight)
                                                                {
                                                                    return false;
                                                                }
                                                                let options: Vec<_> = read(&keys.voices)
                                                                    .into_iter()
                                                                    .filter(|v| !v.disabled)
                                                                    .collect();
                                                                if let Some(at) =
                                                                    options.iter().position(|v| v.id == row.key())
                                                                {
                                                                    // `at` is a position in `options`, so the
                                                                    // list is not empty: wrap at both ends.
                                                                    let last = options.len().saturating_sub(1);
                                                                    let next = if back {
                                                                        at.checked_sub(1).unwrap_or(last)
                                                                    } else if at >= last {
                                                                        0
                                                                    } else {
                                                                        at.saturating_add(1)
                                                                    };
                                                                    if let Some(v) = options.get(next) {
                                                                        chosen.set(Some(v.id.clone()));
                                                                    }
                                                                }
                                                                true
                                                            })
                                                            .on_click(move |_| {
                                                                chosen.set(Some(option_key.clone()));
                                                                if read(&select.variant) == VoicePickerVariant::Popover
                                                                {
                                                                    open.set(false);
                                                                }
                                                            }),
                                                    )
                                                    .child(
                                                        text_bound(move || {
                                                            let v = row.item();
                                                            if let Some(err) = read(&description.preview_error)
                                                                .filter(|e| e.id == v.id)
                                                            {
                                                                return err.message.unwrap_or_else(|| {
                                                                    "Sample failed. Try again.".into()
                                                                });
                                                            }
                                                            v.disabled_reason.unwrap_or_else(|| {
                                                                [v.description, v.tags.join(" · ")]
                                                                    .into_iter()
                                                                    .filter(|s| !s.is_empty())
                                                                    .collect::<Vec<_>>()
                                                                    .join(" · ")
                                                            })
                                                        })
                                                        .text_size(12.0)
                                                        .text_color(move || c.get().fg_muted),
                                                    )
                                                    .child(show(
                                                        move || {
                                                            row.item().preview_url.is_some()
                                                                || visible.on_preview.is_some()
                                                        },
                                                        move || {
                                                            let (label, action, disabled) = (
                                                                sample.clone(),
                                                                sample.clone(),
                                                                sample.disabled.clone(),
                                                            );
                                                            button(ButtonVariant::Ghost, ButtonSize::Xs)
                                                                .named("voice-picker-preview")
                                                                .disabled(move || {
                                                                    read(&disabled) || row.item().disabled
                                                                })
                                                                .child(text_bound(move || {
                                                                    if read(&label.previewing).as_deref()
                                                                        == Some(row.key().as_str())
                                                                    {
                                                                        if read(&label.preview_state)
                                                                            == VoicePreviewState::Loading
                                                                        {
                                                                            "Loading sample".into()
                                                                        } else {
                                                                            format!(
                                                                                "Stop · {:.0}%",
                                                                                super::waveform::unit(read(
                                                                                    &label.preview_progress
                                                                                )) * 100.0
                                                                            )
                                                                        }
                                                                    } else {
                                                                        "Play sample".into()
                                                                    }
                                                                }))
                                                                .on_click(move |_| {
                                                                    if read(&action.previewing).as_deref()
                                                                        == Some(row.key().as_str())
                                                                    {
                                                                        if let Some(f) = &action.on_stop_preview {
                                                                            f.call(());
                                                                        }
                                                                    } else if let Some(f) = &action.on_preview {
                                                                        f.call(row.key());
                                                                    }
                                                                })
                                                        },
                                                    ))
                                            },
                                        ))
                                        .into_element()
                                }
                            },
                        ))
                },
            ))
    })
    .into_element()
}
