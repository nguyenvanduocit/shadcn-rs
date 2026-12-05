//! Select a checkpoint, inspect its changes, and request a fork or replay.

use std::collections::{BTreeSet, HashMap, HashSet};

use gui::component::{
    each,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, FocusHandle, Key, Keyed, Live, NamedKey, Role, Signal, Toggled, div, text,
    text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::{JsonViewerProps, json_viewer};
use crate::theme::use_chatcn;
use crate::{Json, read};

use super::parts::{Mark, Sketch, col, fl, panel, row, sketch};

const LANE_HEIGHT: f32 = 40.0;
const BRANCH_LABEL_WIDTH: f32 = 104.0;
const CHECKPOINT_SPACE: f32 = 156.0;
const CHECKPOINT_WIDTH: f32 = 140.0;

/// One saved graph state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checkpoint {
    /// Stable checkpoint identifier.
    pub id: String,
    /// Name of the step that stored this checkpoint.
    pub node: String,
    /// Display timestamp.
    pub at: String,
    /// State saved at the checkpoint.
    pub state: Json,
    /// Id of the checkpoint this one follows.
    pub parent_id: Option<String>,
    /// Branch name, or the main lane when absent.
    pub branch: Option<String>,
}

/// Completes a fork request once. A string error is presented by the editor.
pub struct CheckpointFork {
    /// Stable checkpoint identifier.
    pub id: String,
    finish: Callback<Result<(), String>>,
}

impl CheckpointFork {
    /// Complete the request with a result.
    pub fn finish(self, result: Result<(), String>) {
        self.finish.call(result);
    }
}

/// Checkpoints and the host's actions.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct CheckpointTravelProps {
    /// Checkpoints in ascending time order.
    pub checkpoints: Vec<Checkpoint>,
    /// Host handler for a fork request.
    pub on_fork: Option<Callback<CheckpointFork>>,
    /// Host handler for replaying a selected checkpoint.
    pub on_replay: Option<Callback<String>>,
}

impl CheckpointTravelProps {
    setters!(checkpoints: Vec<Checkpoint>);

    #[must_use]
    /// Host handler for a fork request.
    pub fn on_fork(mut self, f: impl Fn(CheckpointFork) + 'static) -> Self {
        self.on_fork = Some(Callback::new(f));
        self
    }

    #[must_use]
    /// Host handler for replaying a selected checkpoint.
    pub fn on_replay(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_replay = Some(Callback::new(f));
        self
    }
}

/// A checkpoint viewer being built.
#[must_use]
pub struct CheckpointTravel {
    props: Value<CheckpointTravelProps>,
    selection: Bind<String>,
}

/// Show a set of saved checkpoints.
pub fn checkpoint_travel<M>(props: impl IntoValue<CheckpointTravelProps, M>) -> CheckpointTravel {
    CheckpointTravel {
        props: props.into_value(),
        selection: Bind::default(),
    }
}

impl CheckpointTravel {
    bind_setters!(selection: String, model, value, default_value, on_value_change);
}

fn branch(checkpoint: &Checkpoint) -> &str {
    checkpoint.branch.as_deref().unwrap_or("Main")
}

fn changes(previous: &Json, current: &Json) -> Vec<String> {
    let mut keys = BTreeSet::new();
    keys.extend(previous.as_object().into_iter().flat_map(|object| object.keys()));
    keys.extend(current.as_object().into_iter().flat_map(|object| object.keys()));
    if keys.is_empty() && previous != current {
        return vec!["Changed state".to_owned()];
    }
    keys.into_iter()
        .filter_map(|key| {
            let kind = match (previous.get(key), current.get(key)) {
                (None, Some(_)) => "Added",
                (Some(_), None) => "Removed",
                (Some(before), Some(after)) if before != after => "Changed",
                _ => return None,
            };
            Some(format!("{kind} {key}"))
        })
        .collect()
}

fn lane_step(lanes: &[Vec<Checkpoint>], id: &str, key: &Key) -> Option<String> {
    let (lane, index) = lanes
        .iter()
        .enumerate()
        .find_map(|(lane, items)| items.iter().position(|item| item.id == id).map(|index| (lane, index)))?;
    let items = lanes.get(lane)?;
    let next = match key {
        Key::Named(NamedKey::ArrowLeft) => items.get(index.saturating_sub(1)),
        Key::Named(NamedKey::ArrowRight) => items.get(index.saturating_add(1)).or_else(|| items.last()),
        Key::Named(NamedKey::Home) => items.first(),
        Key::Named(NamedKey::End) => items.last(),
        Key::Named(NamedKey::ArrowUp) => lanes
            .get(lane.saturating_sub(1))
            .and_then(|items| items.get(index).or_else(|| items.last())),
        Key::Named(NamedKey::ArrowDown) => lanes
            .get(lane.saturating_add(1))
            .and_then(|items| items.get(index).or_else(|| items.last())),
        _ => None,
    };
    next.map(|next| next.id.clone())
}

impl IntoElement for CheckpointTravel {
    fn into_element(self) -> Element {
        let Self { props, selection } = self;
        component(move || {
            let c = use_chatcn();
            let actions = props.clone();
            let replay = props.clone();
            let data = Computed::new(move || read(&props));
            let selection = use_model(selection);
            let pending = Signal::new(None::<String>);
            let error = Signal::new(None::<(String, String)>);
            let lanes = Computed::new(move || {
                data.with(|p| {
                    let mut names = Vec::new();
                    let mut items: Vec<Vec<Checkpoint>> = Vec::new();
                    let mut seen = HashSet::new();
                    for checkpoint in p.checkpoints.iter().rev() {
                        if seen.insert(checkpoint.id.as_str()) {
                            let lane = branch(checkpoint);
                            if let Some(index) = names.iter().position(|name| *name == lane) {
                                if let Some(lane) = items.get_mut(index) {
                                    lane.push(checkpoint.clone());
                                }
                            } else {
                                names.push(lane);
                                items.push(vec![checkpoint.clone()]);
                            }
                        }
                    }
                    items.reverse();
                    for lane in &mut items {
                        lane.reverse();
                    }
                    items
                })
            });
            let chosen = Computed::new(move || {
                let id = selection.get().unwrap_or_default();
                lanes.with(|lanes| {
                    lanes
                        .iter()
                        .flatten()
                        .find(|checkpoint| checkpoint.id == id)
                        .or_else(|| {
                            if selection.is_controlled() || !id.is_empty() {
                                None
                            } else {
                                lanes.first()?.first()
                            }
                        })
                        .cloned()
                })
            });
            let handles = Keyed::<String, FocusHandle>::new();
            let points = Computed::new(move || {
                let order = data.with(|props| {
                    props
                        .checkpoints
                        .iter()
                        .enumerate()
                        .map(|(index, item)| (item.id.clone(), index))
                        .collect::<HashMap<_, _>>()
                });
                lanes.with(|lanes| {
                    lanes
                        .iter()
                        .enumerate()
                        .flat_map(|(lane, items)| {
                            let order = &order;
                            items.iter().filter_map(move |item| {
                                let column = *order.get(&item.id)?;
                                let x = BRANCH_LABEL_WIDTH + CHECKPOINT_SPACE * (fl(column) + 0.5);
                                let y = LANE_HEIGHT * (fl(lane) + 0.5);
                                Some((item.id.clone(), (x, y)))
                            })
                        })
                        .collect::<HashMap<_, _>>()
                })
            });
            let revision = Signal::new(0_u64);
            let _selection = gui::watch(
                move || chosen.with(|item| item.as_ref().map(|item| item.id.clone())),
                move |_, _| {
                    revision.update(|r| *r = r.saturating_add(1));
                    error.set(None);
                },
            );
            let keyboard = move |key: &Key| {
                let Some(id) = chosen.with(|item| item.as_ref().map(|item| item.id.clone())) else {
                    return false;
                };
                let next = lanes.with(|lanes| lane_step(lanes, &id, key));
                if let Some(next) = next {
                    if let Some(handle) = handles.peek(&next) {
                        handle.focus();
                    }
                    selection.set(next);
                    true
                } else {
                    false
                }
            };
            panel(c, "checkpoint-travel")
                .padding(14.0)
                .gap(12.0)
                .child(show(move || lanes.with(Vec::is_empty), || text("No checkpoints yet")))
                .child(
                    div()
                        .named("checkpoint-travel-lanes")
                        .overflow_x(Overflow::Scroll)
                        .min_width(0.0)
                        .on_key_down(move |event| keyboard(&event.key))
                        .child(
                            col(0.0)
                                .position(Position::Relative)
                                .min_width(move || {
                                    BRANCH_LABEL_WIDTH
                                        + CHECKPOINT_SPACE * fl(data.with(|props| props.checkpoints.len()))
                                })
                                .child(sketch(move || {
                                    let ink = c.get().fg_subtle;
                                    let marks = points.with(|points| {
                                        lanes.with(|lanes| {
                                            lanes
                                                .iter()
                                                .flat_map(|items| {
                                                    items.iter().enumerate().filter_map(|(index, item)| {
                                                        let parent = item.parent_id.as_deref().or_else(|| {
                                                            index
                                                                .checked_sub(1)
                                                                .and_then(|i| items.get(i))
                                                                .map(|previous| previous.id.as_str())
                                                        })?;
                                                        let (source_x, source_y) = *points.get(parent)?;
                                                        let (target_x, target_y) = *points.get(&item.id)?;
                                                        if source_x == target_x {
                                                            return None;
                                                        }
                                                        let direction = (target_x - source_x).signum();
                                                        let half = CHECKPOINT_WIDTH / 2.0;
                                                        let from = (source_x + direction * half, source_y);
                                                        let to = (target_x - direction * half, target_y);
                                                        let pts = if source_y == target_y {
                                                            vec![from, to]
                                                        } else {
                                                            let start_gap = from.0 + direction * 5.0;
                                                            let end_gap = to.0 - direction * 5.0;
                                                            let lane_gap = source_y
                                                                + (target_y - source_y).signum() * LANE_HEIGHT / 2.0;
                                                            vec![
                                                                from,
                                                                (start_gap, source_y),
                                                                (start_gap, lane_gap),
                                                                (end_gap, lane_gap),
                                                                (end_gap, target_y),
                                                                to,
                                                            ]
                                                        };
                                                        Some(Mark::Line {
                                                            pts,
                                                            color: ink,
                                                            width: 1.25,
                                                            dash: None,
                                                        })
                                                    })
                                                })
                                                .collect()
                                        })
                                    });
                                    Sketch { marks, relative: false }
                                }))
                                .child(each(
                                    move || {
                                        lanes.with(|lanes| {
                                            lanes
                                                .iter()
                                                .filter_map(|items| items.first().map(|item| branch(item).to_owned()))
                                                .collect::<Vec<_>>()
                                        })
                                    },
                                    |name: &String| name.clone(),
                                    move |lane| {
                                        let name = lane.key();
                                        let lookup = name.clone();
                                        let ids = move || {
                                            lanes.with(|lanes| {
                                                lanes
                                                    .iter()
                                                    .find(|items| {
                                                        items.first().is_some_and(|item| branch(item) == lookup)
                                                    })
                                                    .map(|items| {
                                                        items.iter().map(|item| item.id.clone()).collect::<Vec<_>>()
                                                    })
                                                    .unwrap_or_default()
                                            })
                                        };
                                        row(6.0)
                                            .position(Position::Relative)
                                            .height(LANE_HEIGHT)
                                            .role(Role::Group)
                                            .aria_label(Some(name.clone()))
                                            .child(text(name).width(BRANCH_LABEL_WIDTH).truncate(true))
                                            .child(each(
                                                ids,
                                                |id: &String| id.clone(),
                                                move |item| {
                                                    let id = item.key();
                                                    let click_id = id.clone();
                                                    let lookup = id.clone();
                                                    let position_id = id.clone();
                                                    let focus = handles.hold(&id, FocusHandle::new);
                                                    let selected = move || {
                                                        chosen.with(|item| {
                                                            item.as_ref().is_some_and(|item| item.id == id)
                                                        })
                                                    };
                                                    let selected_border = selected.clone();
                                                    let checkpoint = move || {
                                                        data.with(|p| {
                                                            p.checkpoints
                                                                .iter()
                                                                .rev()
                                                                .find(|item| item.id == lookup)
                                                                .cloned()
                                                        })
                                                    };
                                                    let caption = checkpoint.clone();
                                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                                        .child(
                                                            text_bound(move || {
                                                                caption().map_or_else(String::new, |item| {
                                                                    format!("{} · {}", item.node, item.at)
                                                                })
                                                            })
                                                            .width(pct(100.0))
                                                            .truncate(true),
                                                        )
                                                        .into_div()
                                                        .named("checkpoint-travel-checkpoint")
                                                        .aria_description(move || {
                                                            checkpoint()
                                                                .and_then(|item| item.parent_id)
                                                                .map_or_else(String::new, |id| {
                                                                    format!("From checkpoint {id}")
                                                                })
                                                        })
                                                        .track_focus(focus)
                                                        .position(Position::Absolute)
                                                        .left(move || {
                                                            points.with(|points| {
                                                                points
                                                                    .get(&position_id)
                                                                    .map_or(0.0, |(x, _)| *x - CHECKPOINT_WIDTH / 2.0)
                                                            })
                                                        })
                                                        .top(4.0)
                                                        .width(CHECKPOINT_WIDTH)
                                                        .overflow(Overflow::Hidden)
                                                        .border_color(move || {
                                                            if selected_border() {
                                                                c.get().accent
                                                            } else {
                                                                c.get().border
                                                            }
                                                        })
                                                        .aria_pressed(move || {
                                                            Some(if selected() {
                                                                Toggled::True
                                                            } else {
                                                                Toggled::False
                                                            })
                                                        })
                                                        .on_click(move |_| selection.set(click_id.clone()))
                                                },
                                            ))
                                    },
                                )),
                        ),
                )
                .child(show(
                    move || chosen.with(Option::is_some),
                    move || {
                        let actions = actions.clone();
                        let replay = replay.clone();
                        let diffs = Computed::new(move || {
                            let Some(item) = chosen.get() else { return Vec::new() };
                            let previous = data.with(|p| {
                                if let Some(parent) = item.parent_id.as_deref() {
                                    return p
                                        .checkpoints
                                        .iter()
                                        .rev()
                                        .find(|previous| previous.id == parent)
                                        .map(|previous| previous.state.clone());
                                }
                                let index = p.checkpoints.iter().rposition(|checkpoint| checkpoint.id == item.id)?;
                                p.checkpoints
                                    .iter()
                                    .take(index)
                                    .rev()
                                    .find(|previous| branch(previous) == branch(&item))
                                    .map(|previous| previous.state.clone())
                            });
                            changes(&previous.unwrap_or_default(), &item.state)
                        });
                        let can_fork = {
                            let actions = actions.clone();
                            move || read(&actions).on_fork.is_none() || pending.get().is_some()
                        };
                        let can_replay = {
                            let replay = replay.clone();
                            move || read(&replay).on_replay.is_none()
                        };
                        col(8.0)
                            .child(
                                row(6.0)
                                    .child(
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .child(text("Fork"))
                                            .into_div()
                                            .named("checkpoint-travel-fork")
                                            .disabled(can_fork)
                                            .on_click(move |_| {
                                                if pending.get_untracked().is_some() {
                                                    return;
                                                }
                                                let Some(item) = gui::untrack(|| chosen.get()) else {
                                                    return;
                                                };
                                                let Some(callback) = gui::untrack(|| read(&actions).on_fork) else {
                                                    return;
                                                };
                                                let id = item.id;
                                                let requested = id.clone();
                                                let request_revision = revision.get_untracked();
                                                pending.set(Some(id.clone()));
                                                error.set(None);
                                                callback.call(CheckpointFork {
                                                    id,
                                                    finish: Callback::new(move |result: Result<(), String>| {
                                                        if !pending.is_alive()
                                                            || pending.get_untracked().as_deref() != Some(&requested)
                                                        {
                                                            return;
                                                        }
                                                        pending.set(None);
                                                        if let Err(message) = result
                                                            && revision.get_untracked() == request_revision
                                                            && gui::untrack(|| {
                                                                chosen.with(|item| {
                                                                    item.as_ref()
                                                                        .is_some_and(|item| item.id == requested)
                                                                })
                                                            })
                                                        {
                                                            error.set(Some((requested.clone(), message)));
                                                        }
                                                    }),
                                                });
                                            }),
                                    )
                                    .child(
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .child(text("Replay"))
                                            .into_div()
                                            .named("checkpoint-travel-replay")
                                            .disabled(can_replay)
                                            .on_click(move |_| {
                                                let callback = gui::untrack(|| read(&replay).on_replay);
                                                let item = gui::untrack(|| chosen.get());
                                                if let (Some(callback), Some(item)) = (callback, item) {
                                                    callback.call(item.id);
                                                }
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .role(Role::Status)
                                    .aria_live(Live::Polite)
                                    .child(text_bound(move || {
                                        error.with(|error| {
                                            error
                                                .as_ref()
                                                .filter(|(id, _)| {
                                                    chosen.with(|item| item.as_ref().is_some_and(|item| item.id == *id))
                                                })
                                                .map(|(_, message)| message.clone())
                                                .unwrap_or_default()
                                        })
                                    })),
                            )
                            .child(
                                text_bound(move || diffs.with(|diffs| diffs.join(" · ")))
                                    .named("checkpoint-travel-changes"),
                            )
                            .child(json_viewer(
                                JsonViewerProps::default()
                                    .label("Checkpoint state".to_owned())
                                    .data(move || {
                                        chosen.with(|item| {
                                            item.as_ref().map(|item| item.state.clone()).unwrap_or_default()
                                        })
                                    }),
                            ))
                    },
                ))
        })
        .into_element()
    }
}
