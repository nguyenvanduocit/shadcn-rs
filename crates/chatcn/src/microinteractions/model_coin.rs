//! Model coin interaction.

use super::run_check::{icon_mark, pointer_motion, row};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Signal, text_bound};

/// Color of the model mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelCoinTone {
    /// Information blue.
    Blue,
    /// Teal accent.
    Teal,
    /// Purple.
    Purple,
    /// Amber.
    Amber,
    /// Green.
    Green,
    /// Red.
    Red,
}

/// Current model identity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelCoinModel {
    /// Stable identity. Changing it plays the flip.
    pub id: String,
    /// Name shown beside the coin.
    pub name: String,
    /// Mark, or initials when omitted.
    pub mark: Option<Icon>,
    /// Explicit tone, or a stable tone based on the id.
    pub tone: Option<ModelCoinTone>,
}
impl ModelCoinModel {
    /// A model with an initial-based mark.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }
    setters!(mark: Option<Icon>, tone: Option<ModelCoinTone>);
}
fn tone(id: &str) -> ModelCoinTone {
    let hash = id
        .bytes()
        .fold(0_u32, |hash, b| hash.wrapping_mul(31).wrapping_add(u32::from(b)));
    match hash % 6 {
        0 => ModelCoinTone::Blue,
        1 => ModelCoinTone::Teal,
        2 => ModelCoinTone::Purple,
        3 => ModelCoinTone::Amber,
        4 => ModelCoinTone::Green,
        _ => ModelCoinTone::Red,
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ModelCoinProps {
    /// model setting.
    pub model: ModelCoinModel,
    /// trailing setting.
    pub trailing: Option<Icon>,
    /// on open setting.
    pub on_open: Option<gui::Callback<()>>,
    /// expanded setting.
    pub expanded: Option<bool>,
}
impl Default for ModelCoinProps {
    fn default() -> Self {
        Self {
            model: Default::default(),
            trailing: Default::default(),
            on_open: None,
            expanded: Default::default(),
        }
    }
}
impl ModelCoinProps {
    setters!(model: ModelCoinModel, trailing: Option<Icon>, expanded: Option<bool>);
    /// Install the on open callback.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the model coin.
pub fn model_coin<M>(props: impl IntoValue<ModelCoinProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let id = move || p.with(|p| p.model.id.clone());
        let active = Signal::new(false);
        let generation = Signal::new(0_u64);
        let _watch = gui::watch(id, move |_, _| {
            active.set(pointer_motion());
            generation.update(|n| *n = n.wrapping_add(1));
        });
        let viz = row()
            .child(dynamic_view(
                move || (generation.get(), p.with(|p| p.model.mark)),
                move |(_, mark)| {
                    let face = gui::div()
                        .size(25.0)
                        .radius(12.5)
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .background(move || {
                            let tone = p.with(|p| p.model.tone.unwrap_or_else(|| tone(&p.model.id)));
                            let ink = c.get();
                            match tone {
                                ModelCoinTone::Blue => ink.status.blue.bg,
                                ModelCoinTone::Teal => ink.accent.opacity(0.22),
                                ModelCoinTone::Purple => ink.status.purple.bg,
                                ModelCoinTone::Amber => ink.status.amber.bg,
                                ModelCoinTone::Green => ink.status.green.bg,
                                ModelCoinTone::Red => ink.status.red.bg,
                            }
                        })
                        .child(mark.map(|m| icon_mark(m, 15.0)))
                        .child(show(
                            move || p.with(|p| p.model.mark.is_none()),
                            move || {
                                text_bound(move || {
                                    p.with(|p| {
                                        p.model
                                            .name
                                            .split_whitespace()
                                            .take(2)
                                            .filter_map(|word| word.chars().next())
                                            .flat_map(char::to_uppercase)
                                            .collect()
                                    })
                                })
                                .text_size(11.0)
                                .font_weight(650)
                                .text_color(move || c.get().fg)
                            },
                        ));
                    if gui::untrack(|| active.get()) {
                        face.animation(gui::Animation::new(
                            vec![
                                Keyframe::new(0.0, Pose::default().rotate(Some(-120.0)).scale(Some(0.93))),
                                Keyframe::new(0.45, Pose::default().scale(Some(0.36)).opacity(Some(0.55))),
                                Keyframe::new(0.63, Pose::default().rotate(Some(14.0)).scale(Some(0.94))),
                            ],
                            0.52,
                            crate::motion::EASE_OUT,
                        ))
                    } else {
                        face
                    }
                },
            ))
            .child(dynamic_view(
                move || (generation.get(), active.get()),
                move |(_, animated)| {
                    let name = text_bound(move || p.with(|p| p.model.name.clone()));
                    if *animated {
                        name.animation(gui::Animation::new(
                            vec![Keyframe::new(
                                0.0,
                                Pose::default().translate_y(Some(Calc::px(5.0))).opacity(Some(0.0)),
                            )],
                            0.32,
                            crate::motion::EASE_OUT,
                        ))
                    } else {
                        name
                    }
                },
            ))
            .child(dynamic_view(
                move || p.with(|p| p.trailing),
                |mark| mark.map(|mark| icon_mark(mark, 13.0)),
            ));
        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
            .named("model-coin")
            .aria_label(move || p.with(|p| p.model.name.clone()))
            .aria_expanded(move || p.with(|p| p.expanded))
            .child(viz)
            .on_click(move |_| {
                if let Some(f) = source.now(|p| p.on_open.clone()) {
                    let _ = f.call(());
                }
            })
            .into_element()
    })
    .into_element()
}
