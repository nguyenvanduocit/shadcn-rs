//! Branching chat with a navigable map and a transcript of the open path.

use std::time::Duration;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Computed, Element, FocusHandle, Interaction, NamedKey, ScrollHandle, Signal, TextField, div, drawing, key_of, text,
    text_bound,
};

use super::BranchStatus;
use super::branches::{
    BranchProps, Edges, Placed, Tween, body, branch_composer, branch_setters, column, control, direction, excerpt,
    graph,
};
use crate::theme::use_chatcn;

/// Where the branch map sits relative to the transcript.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TreeMapPosition {
    /// Place the map above the transcript below 720 px.
    #[default]
    Auto,
    /// Keep the map beside the transcript.
    Side,
    /// Keep the map above the transcript.
    Top,
}

/// Builder for a transcript with a branch map.
#[must_use]
pub struct TreeChat {
    props: BranchProps,
    position: Value<TreeMapPosition>,
    loading: Value<bool>,
}

/// Build a transcript with a branch map.
pub fn tree_chat() -> TreeChat {
    TreeChat {
        props: BranchProps::default(),
        position: Value::Fixed(TreeMapPosition::Auto),
        loading: Value::Fixed(false),
    }
}

impl TreeChat {
    branch_setters!(value, model, default_value, on_value_change, render_message);

    /// Position the map relative to the transcript.
    pub fn map_position<M>(mut self, position: impl IntoValue<TreeMapPosition, M>) -> Self {
        self.position = position.into_value();
        self
    }

    /// Show placeholders while the conversation loads.
    pub fn loading<M>(mut self, loading: impl IntoValue<bool, M>) -> Self {
        self.loading = loading.into_value();
        self
    }
}

fn coordinates(row: &Placed, top: bool) -> (f32, f32) {
    let depth = f32::from(u16::try_from(row.depth).unwrap_or(u16::MAX));
    if top {
        (12.0 + depth * 64.0, 12.0 + row.lane * 24.0)
    } else {
        (12.0 + row.lane * 24.0, 12.0 + depth * 52.0)
    }
}

fn path_enter(forward: bool) -> gui::Animation {
    let pose = gui::motion::Pose::default().opacity(Some(0.0));
    let pose = if crate::motion::reduced() {
        pose
    } else {
        pose.translate_x(Some(gui::Calc::px(if forward { 12.0 } else { -12.0 })))
    };
    gui::Animation::new(
        vec![gui::motion::Keyframe::new(0.0, pose)],
        0.18,
        crate::motion::EASE_OUT,
    )
}

impl IntoElement for TreeChat {
    fn into_element(self) -> Element {
        let Self {
            props,
            position,
            loading,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = graph(props.nodes.clone());
            let selected = once::use_model(props.selection.clone());
            let path = Computed::new(move || {
                data.with(|tree| {
                    let selected = selected
                        .get()
                        .flatten()
                        .filter(|id| tree.get(id).is_some())
                        .or_else(|| {
                            if selected.is_controlled() {
                                None
                            } else {
                                tree.newest.clone()
                            }
                        });
                    tree.path(selected, true)
                })
            });
            let branch_target = Signal::new(None::<String>);
            let target = Computed::new(move || {
                branch_target
                    .get()
                    .filter(|id| path.with(|path| path.contains(id)))
                    .or_else(|| path.with(|path| path.last().cloned()))
            });
            let _clear_target = gui::watch(
                move || path.get(),
                move |next, _| {
                    if branch_target.with_untracked(|target| target.as_ref().is_some_and(|id| !next.contains(id))) {
                        branch_target.set(None);
                    }
                },
            );
            let focus = Signal::new(None::<String>);
            let sliding = Signal::new(None::<(String, Vec<String>, bool)>);
            let inked = Signal::new(Vec::<String>::new());
            let ink_progress = Signal::new(1.0_f32);
            let ink_motion = Tween::new();
            let _ink = gui::watch(
                move || path.get(),
                move |next, previous| {
                    let pointer =
                        sliding.with_untracked(|slide| slide.as_ref().is_some_and(|(_, path, _)| path == next));
                    if !pointer {
                        ink_motion.cancel();
                        inked.set(Vec::new());
                        return;
                    }
                    let shared = next.iter().zip(previous).take_while(|(a, b)| a == b).count();
                    let suffix: Vec<_> = next.iter().skip(shared.max(1)).cloned().collect();
                    inked.set(suffix);
                    ink_motion.start(Duration::from_millis(220), move |progress| {
                        ink_progress.set(progress);
                        if progress >= 1.0 {
                            inked.set(Vec::new());
                        }
                    });
                },
            );
            let hovered = Signal::new(None::<String>);
            let preview_hidden = Signal::new(false);
            let focused = Signal::new(None::<String>);
            let by_key = Signal::new(false);
            let narrow = Signal::new(false);
            let top = Computed::new(move || match crate::read(&position) {
                TreeMapPosition::Auto => narrow.get(),
                TreeMapPosition::Side => false,
                TreeMapPosition::Top => true,
            });
            let stop = props.chat.clone();
            let field = TextField::new("");
            let scroll = ScrollHandle::new();
            let pending_scroll = Signal::new(None::<String>);
            let _selection_scroll = gui::watch(
                move || selected.get().flatten(),
                move |next, _| {
                    branch_target.set(None);
                    pending_scroll.set(next.clone());
                },
            );
            scroll.on_layout(move |layout| {
                let Some(id) = pending_scroll.get_untracked() else {
                    return false;
                };
                let key = key_of(&id);
                let Some(child) = layout.children.iter().find(|child| child.key == Some(key)) else {
                    return false;
                };
                pending_scroll.set(None);
                let offset = (child.bounds.y - layout.padding.top).clamp(0.0, layout.max.1);
                if (offset - layout.offset.1).abs() < 0.5 {
                    return false;
                }
                scroll.scroll_to((layout.offset.0, offset));
                true
            });
            let disabled_value = props.chat.disabled.clone();
            let disabled = Computed::new(move || crate::read(&disabled_value));
            let busy = Computed::new(move || crate::read(&loading));
            let map_size = Computed::new(move || {
                data.with(|tree| {
                    tree.rows
                        .iter()
                        .map(|row| coordinates(row, top.get()))
                        .fold((24.0_f32, 24.0_f32), |(w, h), (x, y)| {
                            (w.max(x + 24.0), h.max(y + 24.0))
                        })
                })
            });
            let current = Computed::new(move || {
                data.with(|tree| {
                    focus
                        .get()
                        .filter(|id| tree.get(id).is_some())
                        .or_else(|| path.with(|path| path.last().cloned()))
                        .or_else(|| tree.rows.first().map(|row| row.node.id.clone()))
                })
            });
            let choose = move |id: String, animate: bool| {
                branch_target.set(None);
                let slide = animate.then(|| {
                    gui::untrack(|| {
                        data.with(|tree| {
                            let previous =
                                path.with(|path| path.last().and_then(|id| tree.get(id)).map_or(0.0, |row| row.lane));
                            let next_path = tree.path(Some(id.clone()), true);
                            let next = next_path
                                .last()
                                .and_then(|id| tree.get(id))
                                .map_or(previous, |row| row.lane);
                            (id.clone(), next_path, next >= previous)
                        })
                    })
                });
                sliding.set(slide);
                selected.set(Some(id));
            };
            let labels = props.labels.clone();
            let dots = {
                let labels = labels.clone();
                each(
                    move || data.with(|tree| tree.rows.clone()),
                    |row: &Placed| row.node.id.clone(),
                    move |row| {
                        let id = move || row.key();
                        let handle = FocusHandle::new();
                        let i = Interaction::new();
                        let position = move || row.with_item(|r| coordinates(r, top.get()));
                        let active = move || path.with(|path| path.contains(&id()));
                        let leaf = move || path.with(|path| path.last() == Some(&id()));
                        let label = labels.clone();
                        let current = move || current.with(|current| current.as_ref() == Some(&id()));
                        let _follow = gui::watch(current, move |on, _| {
                            if *on && by_key.get_untracked() {
                                by_key.set(false);
                                handle.focus();
                            }
                        });
                        let _preview = gui::watch(
                            move || i.focused(),
                            move |on, _| {
                                if *on {
                                    focused.set(Some(id()));
                                    preview_hidden.set(false);
                                } else if focused.with_untracked(|focused| focused.as_ref() == Some(&id())) {
                                    focused.set(None);
                                }
                            },
                        );
                        let dot_color = move || {
                            if row.with_item(|r| r.node.status == BranchStatus::Failed) {
                                c.get().status.red.fg
                            } else if active() {
                                c.get().fg
                            } else {
                                c.get().fg_subtle
                            }
                        };
                        div()
                            .named("tree-chat-node")
                            .position(Position::Absolute)
                            .left(move || position().0)
                            .top(move || position().1)
                            .width(12.0)
                            .height(12.0)
                            .radius(6.0)
                            .border(1.5)
                            .hit_slop(6.0)
                            .border_color(dot_color)
                            .background(move || {
                                if row.with_item(|r| r.node.role == crate::Role::User) {
                                    c.get().bg
                                } else {
                                    dot_color()
                                }
                            })
                            .ring(move || (i.focus_visible() || leaf()).then(|| Ring::new(2.0, dot_color())))
                            .role(gui::Role::TreeItem)
                            .track_focus(handle)
                            .tab_stop(current)
                            .interaction(i)
                            .aria_level(move || row.with_item(|row| row.depth.saturating_add(1)))
                            .aria_pos_in_set(
                                move || data.with(|tree| tree.siblings(&id()).0.saturating_add(1)),
                                move || data.with(|tree| tree.siblings(&id()).1.len()),
                            )
                            .aria_selected(move || Some(active()))
                            .aria_label(move || {
                                Some(row.with_item(|row| {
                                    let role = if row.node.role == crate::Role::User {
                                        &label.prompt
                                    } else {
                                        &label.answer
                                    };
                                    let status = match row.node.status {
                                        BranchStatus::Ready => "",
                                        BranchStatus::Writing => &label.writing,
                                        BranchStatus::Failed => &label.failed,
                                    };
                                    format!("{role}, {} {status}", excerpt(&row.node))
                                }))
                            })
                            .cursor(Cursor::Pointer)
                            .on_hover(move |on| {
                                if on {
                                    hovered.set(Some(id()));
                                    preview_hidden.set(false);
                                } else if hovered.with_untracked(|hovered| hovered.as_ref() == Some(&id())) {
                                    hovered.set(None);
                                }
                            })
                            .on_click(move |_| {
                                by_key.set(false);
                                focus.set(Some(id()));
                                choose(id(), true);
                            })
                            .on_key_down(move |event| {
                                if event.is(NamedKey::Escape) {
                                    preview_hidden.set(true);
                                    return true;
                                }
                                if event.is(NamedKey::Enter) || event.is(NamedKey::Space) {
                                    choose(id(), false);
                                    return true;
                                }
                                if let Some(key) = direction(event) {
                                    if let Some(next) =
                                        gui::untrack(|| data.with(|tree| tree.step(&id(), key, &path.get(), top.get())))
                                    {
                                        by_key.set(true);
                                        focus.set(Some(next));
                                    }
                                    return true;
                                }
                                false
                            })
                    },
                )
            };
            let preview = Computed::new(move || {
                if preview_hidden.get() {
                    return None;
                }
                data.with(|tree| {
                    hovered
                        .get()
                        .or_else(|| focused.get())
                        .and_then(|id| tree.get(&id).map(|row| excerpt(&row.node)))
                })
            });
            let map_label = labels.map.clone();
            let map = column()
                .named("tree-chat-map")
                .width(move || pct(if top.get() { 100.0 } else { 32.0 }))
                .max_height(move || if top.get() { 180.0 } else { f32::MAX })
                .flex_shrink(0.0)
                .gap(8.0)
                .padding(12.0)
                .border_right(move || if top.get() { 0.0 } else { 1.0 })
                .border_bottom(move || if top.get() { 1.0 } else { 0.0 })
                .border_color(move || c.get().border)
                .child(text(map_label.clone()).font_weight(600).text_size(13.0))
                .child(
                    div().overflow(Overflow::Scroll).min_height(0.0).flex_grow(1.0).child(
                        div()
                            .position(Position::Relative)
                            .role(gui::Role::Tree)
                            .aria_label(Some(map_label))
                            .width(move || map_size.get().0)
                            .height(move || map_size.get().1)
                            .child(
                                drawing(move || {
                                    let across = top.get();
                                    let inked = inked.get();
                                    let progress =
                                        ink_progress.get() * f32::from(u16::try_from(inked.len()).unwrap_or(u16::MAX));
                                    let mut ink = Vec::new();
                                    let lines = data.with(|tree| {
                                        path.with(|path| {
                                            tree.rows
                                                .iter()
                                                .filter_map(|row| {
                                                    let parent = tree.get(row.parent.as_deref()?)?;
                                                    let (x1, y1) = coordinates(parent, across);
                                                    let (x2, y2) = coordinates(row, across);
                                                    let from = (x1 + 6.0, y1 + 6.0);
                                                    let to = (x2 + 6.0, y2 + 6.0);
                                                    let color = if let Some(i) =
                                                        inked.iter().position(|id| id == &row.node.id)
                                                    {
                                                        let t = (progress
                                                            - f32::from(u16::try_from(i).unwrap_or(u16::MAX)))
                                                        .clamp(0.0, 1.0);
                                                        ink.push(((from, to, c.get().fg), t));
                                                        c.get().border_strong
                                                    } else if path.contains(&row.node.id) {
                                                        c.get().fg
                                                    } else {
                                                        c.get().border_strong
                                                    };
                                                    Some((from, to, color))
                                                })
                                                .collect()
                                        })
                                    });
                                    gui::chunk::Drawing::new(Edges { lines, ink, across })
                                })
                                .position(Position::Absolute)
                                .inset(0.0),
                            )
                            .child(dots),
                    ),
                )
                .child(show(
                    move || preview.get().is_some(),
                    move || {
                        text_bound(move || preview.get().unwrap_or_default())
                            .named("tree-chat-preview")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ));
            let messages = {
                let labels = labels.clone();
                let render = props.render.clone();
                let composer = props.composer.clone();
                each(
                    move || path.get(),
                    Clone::clone,
                    move |row| {
                        let id = move || row.key();
                        let name = row.key();
                        let node = Computed::new(move || {
                            data.with(|tree| {
                                tree.get(&id())
                                    .map(|row| row.node.clone())
                                    .unwrap_or_else(|| super::BranchNode::new(id(), crate::Role::User, ""))
                            })
                        });
                        let user = move || node.with(|node| node.role == crate::Role::User);
                        let branch_label = labels.branch.clone();
                        let composer = composer.clone();
                        let version = move || {
                            data.with(|tree| {
                                let (index, siblings) = tree.siblings(&id());
                                (index, siblings.len())
                            })
                        };
                        let change = move |delta: isize, animate: bool| {
                            if let Some(other) = gui::untrack(|| {
                                data.with(|tree| {
                                    let (index, siblings) = tree.siblings(&id());
                                    siblings.get(index.checked_add_signed(delta)?).cloned()
                                })
                            }) {
                                choose(other, animate);
                            }
                        };
                        let previous = labels.previous.clone();
                        let next = labels.next.clone();
                        let slide = gui::untrack(|| {
                            sliding.with(|slide| {
                                let (target, ids, forward) = slide.as_ref()?;
                                (ids.contains(&name) && selected.get().flatten().as_ref() == Some(target))
                                    .then_some(*forward)
                            })
                        });
                        column()
                            .when_some(slide, |row, forward| row.animation(path_enter(forward)))
                            .key(key_of(&name))
                            .named("tree-chat-message")
                            .gap(5.0)
                            .align_self(move || if user() { Align::End } else { Align::Stretch })
                            .max_width(pct(95.0))
                            .child(
                                column()
                                    .padding(12.0)
                                    .radius(move || c.get().radius.lg)
                                    .background(move || if user() { c.get().inset } else { c.get().bg })
                                    .child(body(node, render.as_ref(), labels.clone())),
                            )
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(6.0)
                                    .child(show(
                                        move || version().1 > 1,
                                        move || {
                                            div()
                                                .display(Display::Flex)
                                                .align_items(Align::Center)
                                                .gap(4.0)
                                                .child(
                                                    control(c, "tree-chat-previous", previous.clone(), "‹")
                                                        .disabled(move || version().0 == 0)
                                                        .on_key_down(move |event| {
                                                            if event.is(NamedKey::Enter) || event.is(NamedKey::Space) {
                                                                change(-1, false);
                                                                return true;
                                                            }
                                                            false
                                                        })
                                                        .on_click(move |_| change(-1, true)),
                                                )
                                                .child(
                                                    text_bound(move || {
                                                        let (index, len) = version();
                                                        format!("{} / {len}", index.saturating_add(1))
                                                    })
                                                    .text_size(12.0),
                                                )
                                                .child(
                                                    control(c, "tree-chat-next", next.clone(), "›")
                                                        .disabled(move || version().0.saturating_add(1) >= version().1)
                                                        .on_key_down(move |event| {
                                                            if event.is(NamedKey::Enter) || event.is(NamedKey::Space) {
                                                                change(1, false);
                                                                return true;
                                                            }
                                                            false
                                                        })
                                                        .on_click(move |_| change(1, true)),
                                                )
                                        },
                                    ))
                                    .child(show(
                                        move || !user() && crate::read(&composer),
                                        move || {
                                            control(c, "tree-chat-branch", branch_label.clone(), branch_label.clone())
                                                .disabled(move || disabled.get())
                                                .on_click(move |_| {
                                                    branch_target.set(Some(id()));
                                                    field.focus.focus();
                                                })
                                        },
                                    )),
                            )
                    },
                )
            };
            let empty_label = labels.empty.clone();
            let footer = column()
                .gap(6.0)
                .padding(12.0)
                .child(show(
                    {
                        let composer = props.composer.clone();
                        move || crate::read(&composer) && branch_target.get().is_some()
                    },
                    move || {
                        let prefix = labels.branching_from.clone();
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .child(
                                text_bound(move || {
                                    data.with(|tree| {
                                        target
                                            .get()
                                            .as_deref()
                                            .and_then(|id| tree.get(id))
                                            .map_or_else(String::new, |row| {
                                                format!("{prefix} “{}”", excerpt(&row.node))
                                            })
                                    })
                                })
                                .text_size(12.0),
                            )
                            .child(
                                control(c, "tree-chat-clear-branch", labels.clear_branch.clone(), "×")
                                    .on_click(move |_| branch_target.set(None)),
                            )
                    },
                ))
                .child(branch_composer(&props, data, move || target.get(), field));
            let loading = props.labels.loading;
            let log_name = props.labels.thread;
            div()
                .named("tree-chat")
                .display(Display::Flex)
                .flex_direction(move || {
                    if top.get() {
                        FlexDirection::Column
                    } else {
                        FlexDirection::Row
                    }
                })
                .width(pct(100.0))
                .height(pct(100.0))
                .overflow(Overflow::Hidden)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().bg)
                .text_color(move || c.get().fg)
                .on_measured(move |gui::Placed { bounds, .. }| {
                    let now = bounds.width < 720.0;
                    if narrow.get_untracked() != now {
                        narrow.set(now);
                    }
                })
                .on_key_down(move |event| event.is(NamedKey::Escape) && stop.stop())
                .child(map)
                .child(
                    column()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .min_height(0.0)
                        .child(
                            column()
                                .named("tree-chat-log")
                                .role(gui::Role::Log)
                                .aria_label(Some(log_name))
                                .flex_grow(1.0)
                                .min_height(0.0)
                                .overflow_y(Overflow::Scroll)
                                .track_scroll(&scroll)
                                .gap(16.0)
                                .padding(14.0)
                                .child(show(
                                    move || busy.get(),
                                    move || {
                                        column()
                                            .named("tree-chat-loading")
                                            .role(gui::Role::Status)
                                            .aria_live(gui::Live::Polite)
                                            .gap(12.0)
                                            .child(text(loading.clone()).text_color(move || c.get().fg_muted))
                                            .child(shadcn::skeleton().aria_hidden(true).width(pct(56.0)).height(16.0))
                                            .child(shadcn::skeleton().aria_hidden(true).width(pct(83.0)).height(16.0))
                                            .child(shadcn::skeleton().aria_hidden(true).width(pct(64.0)).height(16.0))
                                    },
                                ))
                                .child(show(
                                    move || !busy.get() && path.with(Vec::is_empty),
                                    move || text(empty_label.clone()).text_color(move || c.get().fg_muted),
                                ))
                                .child(messages),
                        )
                        .child(footer),
                )
        })
        .into_element()
    }
}
