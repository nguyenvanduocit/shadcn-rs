//! Scripted image generation with an opt-in editable prompt.
use super::section::{Slot, Visibility, after, button, column, frame, live, row, section};
use gui::component::{dynamic_view, once::component};
use gui::prelude::*;
use gui::{Callback, Element, ImageSource, Scope, Signal, TextField, div, image, text, text_bound};
use std::rc::Rc;

/// A preset and the decoded stages of its image reveal, from coarse to fine.
#[derive(Clone)]
pub struct PromptToImagePreset {
    /// Stable identifier.
    pub id: String,
    /// Prompt text.
    pub prompt: String,
    /// Display label.
    pub label: Option<String>,
    /// Source image.
    pub src: ImageSource,
    /// Intermediate images shown during the reveal.
    pub reveal_frames: Vec<ImageSource>,
    /// Accessible description of the image.
    pub alt: String,
    /// Optional metadata for the preview.
    pub meta: String,
}

/// Copy and playback options.
#[derive(Clone)]
#[non_exhaustive]
pub struct HeroPromptToImageProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Optional section actions.
    pub actions: Option<Slot>,
    /// Available demonstration prompts.
    pub presets: Vec<PromptToImagePreset>,
    /// Identifier of the initial preset.
    pub default_preset: Option<String>,
    /// Generation delay in milliseconds.
    pub generate_ms: u64,
    /// Reveal duration in milliseconds.
    pub reveal_ms: u64,
    /// Width divided by height.
    pub aspect_ratio: f32,
    /// Called with the submitted value.
    pub on_submit: Option<Callback<String>>,
    /// Label for the generate action.
    pub generate_label: String,
    /// Label while generation is in progress.
    pub generating_label: String,
    /// Accessible label for the preset controls.
    pub presets_label: String,
    /// Accessible label for the input.
    pub input_label: String,
    /// Whether to show the image immediately.
    pub image_start: bool,
    /// Host visibility gate for playback.
    pub visible: gui::value::Value<bool>,
}
impl Default for HeroPromptToImageProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            actions: None,
            presets: Vec::new(),
            default_preset: None,
            generate_ms: 1400,
            reveal_ms: 2200,
            aspect_ratio: 1.0,
            on_submit: None,
            generate_label: "Generate".to_owned(),
            generating_label: "Generating".to_owned(),
            presets_label: "Try another".to_owned(),
            input_label: "Prompt".to_owned(),
            image_start: false,
            visible: gui::value::Value::Fixed(true),
        }
    }
}
impl HeroPromptToImageProps {
    setters!(title: String, description: String, actions: Option<Slot>, presets: Vec<PromptToImagePreset>,
        default_preset: Option<String>, generate_ms: u64, reveal_ms: u64, aspect_ratio: f32,
        generate_label: String, generating_label: String, presets_label: String, input_label: String, image_start: bool);
    /// Set the visible binding.
    pub fn visible<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.visible = value.into_value();
        self
    }

    /// Set the submit callback.
    pub fn on_submit(mut self, action: impl Fn(String) + 'static) -> Self {
        self.on_submit = Some(Callback::new(action));
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Empty,
    Generating,
    Reveal(usize),
    Ready,
}

#[derive(Clone)]
struct Run {
    scope: Scope,
    selected: Signal<Option<usize>>,
    stage: Signal<Stage>,
    timer: Signal<Option<gui::clock::TimerId>>,
    elapsed: Signal<u64>,
    paused_at: Signal<Option<u64>>,
    started: Signal<u64>,
    presets: Rc<[PromptToImagePreset]>,
    generate: u64,
    reveal: u64,
}
impl Run {
    fn stop_timer(&self) {
        if let Some(timer) = self.timer.get_untracked() {
            gui::clock::cancel(timer);
            self.timer.set(None);
        }
    }

    fn pause(&self) {
        if matches!(self.stage.get_untracked(), Stage::Generating | Stage::Reveal(_))
            && self.paused_at.get_untracked().is_none()
        {
            self.stop_timer();
            self.paused_at.set(Some(gui::clock::current_nanos()));
        }
    }

    fn resume(&self) {
        if let Some(paused) = self.paused_at.get_untracked() {
            let held = gui::clock::current_nanos().saturating_sub(paused);
            self.started.update(|started| *started = started.saturating_add(held));
            self.paused_at.set(None);
        }
        if let Some(index) = self.selected.get_untracked() {
            match self.stage.get_untracked() {
                Stage::Empty => self.start(index),
                Stage::Generating | Stage::Reveal(_) if self.timer.get_untracked().is_none() => self.update(index),
                _ => {}
            }
        }
    }

    fn start(&self, index: usize) {
        self.stop_timer();
        self.paused_at.set(None);
        self.selected.set(Some(index));
        self.started.set(gui::clock::current_nanos());
        self.elapsed.set(0);
        self.stage.set(Stage::Generating);
        self.update(index);
    }

    fn update(&self, index: usize) {
        let Some(preset) = self.presets.get(index) else {
            self.stage.set(Stage::Empty);
            return;
        };
        let elapsed = gui::clock::current_nanos().saturating_sub(self.started.get_untracked()) / 1_000_000;
        self.elapsed.set(elapsed);
        let reveal = if gui::environment::reduced_motion() || preset.reveal_frames.is_empty() {
            0
        } else {
            self.reveal
        };
        if elapsed >= self.generate.saturating_add(reveal) {
            self.stage.set(Stage::Ready);
            self.timer.set(None);
            return;
        }
        let delay = if elapsed < self.generate {
            self.generate.saturating_sub(elapsed).min(100)
        } else {
            let after_generate = elapsed.saturating_sub(self.generate);
            let frames = u64::try_from(preset.reveal_frames.len()).unwrap_or(u64::MAX);
            let hold = reveal.checked_div(frames).unwrap_or(0).max(1);
            let frame = usize::try_from(after_generate.checked_div(hold).unwrap_or(0))
                .unwrap_or(usize::MAX)
                .min(preset.reveal_frames.len().saturating_sub(1));
            self.stage.set(Stage::Reveal(frame));
            hold.saturating_sub(after_generate.checked_rem(hold).unwrap_or(0))
                .min(reveal.saturating_sub(after_generate))
        };
        let next = self.clone();
        self.timer
            .set(Some(after(self.scope, delay, move || next.update(index))));
    }
}

/// Mount the image-generation hero.
#[must_use]
pub fn hero_prompt_to_image(props: HeroPromptToImageProps) -> Element {
    component(move || {
        let p = props;
        let presets: Rc<[_]> = p.presets.into();
        let first = p
            .default_preset
            .as_ref()
            .and_then(|id| presets.iter().position(|preset| &preset.id == id))
            .or_else(|| (!presets.is_empty()).then_some(0));
        let selected = Signal::new(first);
        let stage = Signal::new(Stage::Empty);
        let elapsed = Signal::new(0);
        let viewport = Visibility::new();
        let visible = p.visible;
        let showing = move || viewport.share() > 0.0 && crate::read(&visible);
        let run = Run {
            scope: Scope::new(),
            selected,
            stage,
            timer: Signal::new(None),
            elapsed,
            paused_at: Signal::new(None),
            started: Signal::new(0),
            presets: presets.clone(),
            generate: p.generate_ms,
            reveal: p.reveal_ms,
        };
        let first_run = run.clone();
        let initial = showing.clone();
        gui::on_mounted(move || {
            if initial() {
                first_run.resume();
            }
        });
        let visibility_run = run.clone();
        let _visibility = gui::watch(showing.clone(), move |showing, _| {
            if *showing {
                visibility_run.resume();
            } else {
                visibility_run.pause();
            }
        });
        let request = move |index| {
            if showing() {
                run.start(index);
            } else {
                run.stop_timer();
                run.paused_at.set(None);
                selected.set(Some(index));
                stage.set(Stage::Empty);
            }
        };
        let field = TextField::new(
            first
                .and_then(|index| presets.get(index))
                .map_or("", |preset| &preset.prompt),
        );
        let generate = p.generate_label;
        let generating = p.generating_label;
        let action = p.on_submit.clone();
        let controls = if let Some(action) = action {
            crate::composer::prompt_input(
                crate::composer::PromptInputProps::default()
                    .label(p.input_label.clone())
                    .clear_on_submit(false)
                    .on_submit(move |request| {
                        action.call(request.text);
                    }),
            )
            .editor(crate::composer::PromptEditor::default().field(field))
            .actions(crate::composer::prompt_input_submit)
            .into_element()
        } else {
            let prompts = presets.clone();
            let replay = request.clone();
            column(8.0)
                .child(text_bound(move || {
                    selected
                        .get()
                        .and_then(|index| prompts.get(index))
                        .map_or_else(String::new, |preset| preset.prompt.clone())
                }))
                .child(button(
                    "hero-prompt-to-image-generate",
                    move || {
                        if stage.get() == Stage::Generating {
                            generating.clone()
                        } else {
                            generate.clone()
                        }
                    },
                    move || {
                        if let Some(index) = selected.get_untracked() {
                            replay(index);
                        }
                    },
                ))
                .into_element()
        };
        let captions = presets.clone();
        let images = presets.clone();
        let plate = frame()
            .named("hero-prompt-to-image-plate")
            .on_measured(move |gui::Placed { bounds, .. }| viewport.update(bounds))
            .aspect_ratio(super::section::aspect(p.aspect_ratio, 1.0))
            .aria_busy(move || matches!(stage.get(), Stage::Generating | Stage::Reveal(_)))
            .child(dynamic_view(
                move || (selected.get(), stage.get()),
                move |(index, stage)| {
                    let preset = index.and_then(|index| images.get(index));
                    let source = match stage {
                        Stage::Ready => preset.map(|p| p.src.clone()),
                        Stage::Reveal(frame) => preset.and_then(|p| p.reveal_frames.get(*frame).cloned()),
                        _ => None,
                    };
                    if let Some(source) = source {
                        div()
                            .role(gui::Role::Image)
                            .aria_label(preset.map(|p| p.alt.clone()))
                            .child(image(source).width(gui::pct(100.0)))
                    } else {
                        let empty = *stage == Stage::Empty;
                        div().min_height(180.0).child(text_bound(move || {
                            if empty {
                                "Choose a prompt to generate an image.".to_owned()
                            } else if elapsed.get() == 0 {
                                "Preparing image…".to_owned()
                            } else {
                                format!(
                                    "Generating · {}.{:01} s",
                                    elapsed.get() / 1000,
                                    elapsed.get() % 1000 / 100
                                )
                            }
                        }))
                    }
                },
            ))
            .child(live(move || {
                if stage.get() == Stage::Ready {
                    selected
                        .get()
                        .and_then(|index| captions.get(index))
                        .map_or_else(String::new, |p| format!("Image ready: {} · {}", p.alt, p.meta))
                } else {
                    String::new()
                }
            }));
        let mut stage = column(12.0).child(controls).child(plate);
        if presets.len() > 1 {
            let chips = presets.iter().enumerate().map(|(index, preset)| {
                let request = request.clone();
                let label = preset.label.clone().unwrap_or_else(|| preset.prompt.clone());
                let prompt = preset.prompt.clone();
                button(
                    "hero-prompt-to-image-preset",
                    move || label.clone(),
                    move || {
                        field.set_text(prompt.clone());
                        request(index);
                    },
                )
                .aria_selected(move || Some(selected.get() == Some(index)))
            });
            stage = stage.child(text(p.presets_label)).child(row(8.0).children(chips));
        }
        section(
            &p.title,
            &p.description,
            p.actions.as_ref(),
            stage,
            true,
            true,
            p.image_start,
        )
    })
    .into_element()
}
