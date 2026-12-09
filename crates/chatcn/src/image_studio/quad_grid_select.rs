//! Review, pick, and act on up to four generation results.

use super::generation_parts::{StudioAnswer, StudioImage, hotkey_scope};
use super::preference_pair::PreferenceHotkeys;
use super::studio_parts::{action, button, card, character, col, double_press, finite, picture, row};
use super::studio_parts::{binding, handler, reactive};
use super::variation_actions::{ActionRuns, ActionStatus};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, FocusHandle, Key, NamedKey, Role, Signal, text};
use std::collections::BTreeMap;

/// Per-tile operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum QuadAction {
    /// Increase output resolution.
    Upscale,
    /// Generate a variation.
    Vary,
}
impl QuadAction {
    fn label(self) -> &'static str {
        match self {
            Self::Upscale => "Upscale",
            Self::Vary => "Vary",
        }
    }
}
/// Render request for one tile.
#[derive(Clone, Debug)]
pub struct QuadRequest {
    /// Operation.
    pub action: QuadAction,
    /// Tile at the time of the request.
    pub index: usize,
    /// Original output.
    pub image: StudioImage,
    /// Completion handle.
    pub answer: StudioAnswer<()>,
}
/// Configuration for quad grid select.
#[non_exhaustive]
#[derive(Clone)]
pub struct QuadGridSelectProps {
    /// Results in tile order.
    pub images: Value<Vec<StudioImage>>,
    /// Selected tile index.
    pub value: Bind<Option<usize>>,
    /// Start a variation or upscale.
    pub on_action: Option<Callback<QuadRequest>>,
    /// Controlled per-button state.
    pub status: Value<BTreeMap<(QuadAction, usize), ActionStatus>>,
    /// Reroll the grid.
    pub on_reroll: Option<Callback<()>>,
    /// Open a ready tile.
    pub on_open: Option<Callback<usize>>,
    /// Override tile aspect.
    pub aspect_ratio: Value<Option<f32>>,
    /// Lock picking and actions.
    pub disabled: Value<bool>,
    /// Shortcut scope.
    pub hotkeys: Value<PreferenceHotkeys>,
    /// Grid name.
    pub label: Value<String>,
}

impl Default for QuadGridSelectProps {
    fn default() -> Self {
        Self {
            images: Value::Fixed(Vec::new()),
            value: Bind::default_value(None),
            on_action: None,
            status: Value::Fixed(BTreeMap::new()),
            on_reroll: None,
            on_open: None,
            aspect_ratio: Value::Fixed(None),
            disabled: Value::Fixed(false),
            hotkeys: Value::Fixed(PreferenceHotkeys::Scoped),
            label: Value::Fixed("Results".into()),
        }
    }
}

impl QuadGridSelectProps {
    reactive!(images: Vec<StudioImage>, status: BTreeMap<(QuadAction,usize),ActionStatus>, aspect_ratio: Option<f32>, disabled: bool, hotkeys: PreferenceHotkeys, label: String);
    handler!(on_action: QuadRequest, on_reroll: (), on_open: usize);
    binding!(value, Option<usize>, value_model, default_value, on_value_change);
}

/// Review, pick, and act on up to four generation results.
pub fn quad_grid_select(props: QuadGridSelectProps) -> Element {
    component(move || {
        let images = Computed::new(move || read(&props.images).into_iter().take(4).collect::<Vec<_>>());
        let selected = use_model(props.value);
        let disabled = Computed::new(move || read(&props.disabled));
        let external = Computed::new(move || read(&props.status));
        let scope = Computed::new(move || read(&props.hotkeys));
        let focus_request = Signal::new(None::<usize>);
        let actions = ActionRuns::<(QuadAction, u64)>::new();
        let request = props.on_action;
        let has_actions = request.is_some();
        let image_key = move |index: usize| images.with(|all| all.get(index).map(|i| gui::key_of(&i.id)));
        let phase = move |a, index| {
            external
                .with(|all| all.get(&(a, index)).cloned())
                .or_else(|| image_key(index).map(|key| actions.status((a, key))))
                .unwrap_or_default()
        };
        let operate = Callback::new(move |(action, index): (QuadAction, usize)| {
            if disabled.get() || phase(action, index) == ActionStatus::Running {
                return;
            }
            let image = images.with_untracked(|all| all.get(index).filter(|image| image.ready()).cloned());
            if let (Some(f), Some(image)) = (&request, image) {
                let key = (action, gui::key_of(&image.id));
                if !actions.running(key) {
                    f.call(QuadRequest {
                        action,
                        index,
                        image,
                        answer: actions.start(key, 2000),
                    });
                }
            }
        });
        let open = props.on_open;
        let choose = move |index: usize| {
            if !disabled.get() && images.with(|all| index < all.len()) {
                selected.set(Some(index));
                focus_request.set(Some(index));
                true
            } else {
                false
            }
        };
        let shortcut = operate.clone();
        let keys = move |e: &gui::KeyEvent| {
            if disabled.get() || e.repeat || e.modifiers.primary() || e.modifiers.alt {
                return false;
            }
            if let Key::Character(s) = &e.key {
                if let Some(index) = s.parse::<usize>().ok().and_then(|n| n.checked_sub(1)) {
                    return choose(index);
                }
            }
            let current = selected.get().flatten().unwrap_or_default();
            let action = if character(e, "u") {
                Some(QuadAction::Upscale)
            } else if character(e, "v") {
                Some(QuadAction::Vary)
            } else {
                None
            };
            if let Some(action) = action {
                shortcut.call((action, current));
                return true;
            }
            false
        };
        let global = keys.clone();
        let clicks = Signal::new(None);
        let c = crate::use_chatcn();
        let ratio = props.aspect_ratio;
        card()
            .named("quad-grid-select")
            .role(Role::ListBox)
            .aria_label(move || Some(read(&props.label)))
            .on_window_key(move |e| hotkey_scope(scope.get(), true) && global(e))
            .on_key_down(move |e| {
                let current = selected.get().flatten().unwrap_or_default();
                let next = match e.key {
                    Key::Named(NamedKey::ArrowUp) => Some(current.saturating_sub(2)),
                    Key::Named(NamedKey::ArrowDown) => Some(current.saturating_add(2)),
                    Key::Named(NamedKey::ArrowLeft) => Some(current.saturating_sub(1)),
                    Key::Named(NamedKey::ArrowRight) => Some(current.saturating_add(1)),
                    _ => None,
                };
                if let Some(next) = next {
                    return choose(next.min(images.with(Vec::len).saturating_sub(1)));
                }
                hotkey_scope(scope.get(), false) && keys(e)
            })
            .child(show(move || images.with(Vec::is_empty), || text("No results yet")))
            .child(each(
                move || (0..images.with(Vec::len).div_ceil(2)).collect(),
                |i| *i,
                move |r| {
                    let open = open.clone();
                    let operate = operate.clone();
                    let ratio = ratio.clone();
                    row(8.0).child(each(
                        move || {
                            let start = r.key().saturating_mul(2);
                            images.with(|all| {
                                all.iter()
                                    .enumerate()
                                    .skip(start)
                                    .take(2)
                                    .map(|(i, image)| (image.id.clone(), i))
                                    .collect()
                            })
                        },
                        |(id, _)| id.clone(),
                        move |cell| {
                            let open_key = open.clone();
                            let open_click = open.clone();
                            let op = operate.clone();
                            let ratio = ratio.clone();
                            let at = move || cell.with_item(|(_, i)| *i);
                            let available = move || images.with(|all| all.get(at()).is_some_and(StudioImage::ready));
                            let picked = move || selected.get().flatten() == Some(at());
                            let focus = FocusHandle::new();
                            let _focus = gui::watch(
                                move || focus_request.get() == Some(at()),
                                move |on, _| {
                                    if *on {
                                        focus.focus();
                                    }
                                },
                            );
                            col(4.0)
                                .flex_grow(1.0)
                                .child(
                                    button("quad-grid-select-tile", move || {
                                        images.with(|all| {
                                            all.get(at()).map_or_else(String::new, |i| {
                                                format!("{} · {}", i.alt, i.status.label())
                                            })
                                        })
                                    })
                                    .flex_direction(FlexDirection::Column)
                                    .role(Role::ListBoxOption)
                                    .track_focus(focus)
                                    .aria_selected(move || Some(picked()))
                                    .tab_stop(move || picked() || selected.get().flatten().is_none() && at() == 0)
                                    .disabled(move || disabled.get())
                                    .border(1.0)
                                    .border_color(move || if picked() { c.get().accent } else { c.get().border })
                                    .on_click(move |_| {
                                        choose(at());
                                        if double_press(clicks, &cell.key()) && available() {
                                            if let Some(f) = &open_click {
                                                f.call(at());
                                            }
                                        }
                                    })
                                    .on_key_down(move |e| {
                                        if e.key == Key::Named(NamedKey::Enter) && available() {
                                            if let Some(f) = &open_key {
                                                f.call(at());
                                            }
                                            true
                                        } else {
                                            false
                                        }
                                    })
                                    .child(
                                        col(0.0)
                                            .width(move || finite(read(&ratio).unwrap_or(1.0), 0.4, 2.0, 1.0) * 108.0)
                                            .child(picture(
                                                move || images.with(|all| all.get(at()).and_then(StudioImage::preview)),
                                                move || {
                                                    images.with(|all| {
                                                        all.get(at()).map(|i| i.alt.clone()).unwrap_or_default()
                                                    })
                                                },
                                                108.0,
                                            )),
                                    ),
                                )
                                .child(show(
                                    move || has_actions && available(),
                                    move || {
                                        let op = op.clone();
                                        row(4.0).children([QuadAction::Upscale, QuadAction::Vary].map(|action| {
                                            let op = op.clone();
                                            button("quad-grid-select-action", move || {
                                                format!("{} {}", action.label(), at().saturating_add(1))
                                            })
                                            .aria_busy(move || phase(action, at()) == ActionStatus::Running)
                                            .aria_description(move || match phase(action, at()) {
                                                ActionStatus::Error(error) => error,
                                                ActionStatus::Done => "Done".into(),
                                                _ => String::new(),
                                            })
                                            .disabled(move || {
                                                disabled.get() || phase(action, at()) == ActionStatus::Running
                                            })
                                            .on_click(move |_| {
                                                op.call((action, at()));
                                            })
                                        }))
                                    },
                                ))
                        },
                    ))
                },
            ))
            .children(props.on_reroll.into_iter().map(|f| {
                action("quad-grid-select-reroll", "Reroll", move || {
                    f.call(());
                })
                .disabled(move || disabled.get())
            }))
    })
    .into_element()
}
