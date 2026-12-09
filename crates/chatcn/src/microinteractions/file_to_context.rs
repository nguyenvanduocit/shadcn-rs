//! File to context interaction.

use super::run_check::{button, column, note, pointer_motion, row};
use super::send_morph::{flight_layer, valid_bounds};
use gui::component::once;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bounds, DragPhase, Icon, Signal, TextField, div, text_bound, text_input};
use gui::{Computed, Element};
use std::{collections::HashSet, time::Duration};

#[derive(Clone, Debug, PartialEq)]
struct ContextGrab {
    id: String,
    pointer: gui::events::PointerId,
    start: (f32, f32),
    point: (f32, f32),
    tilt: f32,
    active: bool,
}
fn inside(b: Bounds, x: f32, y: f32) -> bool {
    x >= b.x && x <= b.right() && y >= b.y && y <= b.bottom()
}
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
fn unique(paths: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    paths
        .iter()
        .filter(|path| seen.insert(path.as_str()))
        .cloned()
        .collect()
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct FileToContextProps {
    /// files setting.
    pub files: Vec<String>,
    /// value setting.
    pub value: Option<Vec<String>>,
    /// default value setting.
    pub default_value: Vec<String>,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<Vec<String>>>,
    /// placeholder setting.
    pub placeholder: String,
    /// label setting.
    pub label: String,
}
impl Default for FileToContextProps {
    fn default() -> Self {
        Self {
            files: Default::default(),
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: None,
            placeholder: "Ask about these files".into(),
            label: "Files".into(),
        }
    }
}
impl FileToContextProps {
    setters!(files: Vec<String>, value: Option<Vec<String>>, default_value: Vec<String>, placeholder: String, label: String);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the file to context.
pub fn file_to_context<M>(props: impl IntoValue<FileToContextProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = once::use_model(gui::Bind::default_value(gui::untrack(move || {
            p.with(|x| x.default_value.clone())
        })));
        let files = Computed::new(move || p.with(|x| unique(&x.files)));
        let paths = Computed::new(move || {
            p.with(|x| x.value.as_ref().map(|v| unique(v)))
                .unwrap_or_else(|| unique(&own.get().unwrap_or_default()))
        });
        let area = Signal::new(None::<Bounds>);
        let root = Signal::new(None::<Bounds>);
        let grab = Signal::new(None::<ContextGrab>);
        let ghost = Signal::new(None::<(u64, Bounds, Bounds, String, u64)>);
        let revision = Signal::new(0_u64);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let fly = move |from: Bounds, to: Bounds, path: &str, ms: u64| {
            let Some(base) = root
                .get_untracked()
                .filter(|_| pointer_motion() && valid_bounds(from) && valid_bounds(to))
            else {
                return;
            };
            let local = |mut b: Bounds| {
                b.x -= base.x;
                b.y -= base.y;
                b
            };
            let id = revision.get_untracked().wrapping_add(1);
            revision.set(id);
            ghost.set(Some((id, local(from), local(to), file_name(path).to_owned(), ms)));
            timer.start(Duration::from_millis(ms), move || ghost.set(None));
        };
        let forward = fly.clone();
        let _keep_active = gui::watch(
            move || files.get(),
            move |paths, _| {
                if grab.with_untracked(|press| press.as_ref().is_some_and(|press| !paths.contains(&press.id))) {
                    grab.set(None);
                }
            },
        );
        let action = move |path: String, add: bool, bounds: Option<(Bounds, u64)>| {
            let (controlled, callback, allowed) =
                source.now(|x| (x.value.clone(), x.on_value_change.clone(), x.files.contains(&path)));
            let mut next = unique(
                &controlled
                    .clone()
                    .unwrap_or_else(|| own.get_untracked().unwrap_or_default()),
            );
            if add {
                if !allowed || next.contains(&path) {
                    return;
                }
                next.push(path.clone());
            } else {
                let before = next.len();
                next.retain(|v| v != &path);
                if before == next.len() {
                    return;
                }
            }
            if controlled.is_some() && callback.is_none() {
                return;
            }
            if add && let Some(((from, ms), to)) = bounds.zip(area.get_untracked()) {
                forward(from, to, &path, ms);
            }
            if controlled.is_none() {
                own.set(next.clone());
            }
            if let Some(callback) = callback {
                let _ = callback.call(next);
            }
        };
        let lock = crate::evals::scores_parts::OnePress::new(move || paths.get());
        let action = move |name, add, bounds| lock.run(|| action(name, add, bounds));
        let field = TextField::new("");
        let in_target = move |x, y| area.get().is_some_and(|a| inside(a, x, y));
        let action_row = action.clone();
        column()
            .named("file-to-context")
            .position(Position::Relative)
            .on_measured(move |gui::Placed { bounds: b, .. }| root.set(Some(*b)))
            .child(text_bound(move || p.with(|x| x.label.clone())).font_weight(650))
            .child(crate::commerce::parts::windowed(
                36.0,
                216.0,
                files,
                String::clone,
                move |item| {
                    let action_click = action_row.clone();
                    let return_flight = fly.clone();
                    let action_drag = action_row.clone();
                    let id = move || item.get();
                    let selected = move || paths.with(|v| v.contains(&id()));
                    let bounds = Signal::new(None::<Bounds>);
                    button(
                        "file-to-context-file",
                        move || file_name(&id()).to_owned(),
                        move || {
                            action_click(id(), true, bounds.get_untracked().map(|b| (b, 520)));
                        },
                    )
                    .width(pct(100.0))
                    .height(36.0)
                    .justify_content(Justify::Start)
                    .aria_label(move || {
                        if selected() {
                            format!("{} in context", id())
                        } else {
                            format!("Add {} to context", id())
                        }
                    })
                    .unavailable(move || selected() || p.with(|x| x.value.is_some() && x.on_value_change.is_none()))
                    .on_measured(move |gui::Placed { bounds: b, .. }| bounds.set(Some(*b)))
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start if grab.get_untracked().is_none() && !selected() => {
                            grab.set(Some(ContextGrab {
                                id: id(),
                                pointer: e.pointer,
                                start: (e.x, e.y),
                                point: (e.x, e.y),
                                tilt: 0.0,
                                active: false,
                            }));
                        }
                        DragPhase::Move => {
                            if let Some(mut press) =
                                grab.get_untracked().filter(|g| g.pointer == e.pointer && g.id == id())
                            {
                                let distance = (e.x - press.start.0).hypot(e.y - press.start.1);
                                if !press.active && distance > primitives::carousel::CLICK_SLOP {
                                    gui::interact::claim_press();
                                    press.active = true;
                                }
                                if press.active {
                                    press.tilt = ((e.x - press.point.0) * 1.6).clamp(-15.0, 15.0);
                                    press.point = (e.x, e.y);
                                    grab.set(Some(press));
                                }
                            }
                        }
                        DragPhase::End | DragPhase::Cancel => {
                            if let Some(press) = grab.get_untracked().filter(|g| g.pointer == e.pointer && g.id == id())
                            {
                                grab.set(None);
                                if e.phase == DragPhase::End && press.active {
                                    let release = Bounds {
                                        x: e.x,
                                        y: e.y,
                                        width: 100.0,
                                        height: 24.0,
                                    };
                                    if in_target(e.x, e.y) {
                                        action_drag(press.id, true, Some((release, 300)));
                                    } else if let Some(home) = bounds.get_untracked() {
                                        return_flight(release, home, &press.id, 230);
                                    }
                                }
                            }
                        }
                        _ => {}
                    })
                    .child(super::run_check::icon_mark(Icon::FileText, 14.0))
                    .child(note(move || {
                        id().rsplit_once('/')
                            .map_or_else(String::new, |(dir, _)| dir.to_owned())
                    }))
                },
            ))
            .child(
                column()
                    .named("file-to-context-composer")
                    .padding(10.0)
                    .border(1.0)
                    .radius(move || c.get().radius.lg)
                    .on_measured(move |gui::Placed { bounds: b, .. }| area.set(Some(*b)))
                    .border_color(move || {
                        if grab.with(|g| g.as_ref().is_some_and(|g| g.active && in_target(g.point.0, g.point.1))) {
                            c.get().accent
                        } else {
                            c.get().border
                        }
                    })
                    .child(row().flex_wrap(true).child(each(
                        move || paths.get(),
                        String::clone,
                        move |item| {
                            let action = action.clone();
                            button(
                                "file-to-context-remove",
                                move || file_name(&item.item()).to_owned(),
                                move || action(item.item(), false, None),
                            )
                            .aria_label(move || format!("Remove {}", item.item()))
                            .child(super::run_check::icon_mark(Icon::X, 12.0))
                            .unavailable(move || p.with(|x| x.value.is_some() && x.on_value_change.is_none()))
                        },
                    )))
                    .child(
                        text_input(&field)
                            .placeholder(move || p.with(|x| x.placeholder.clone()))
                            .aria_label("Message")
                            .padding(5.0),
                    ),
            )
            .child(dynamic_view(
                move || {
                    if crate::motion::reduced() {
                        None
                    } else {
                        ghost.with(|v| v.as_ref().map(|v| v.0))
                    }
                },
                move |id| {
                    if id.is_none() {
                        return div();
                    }
                    ghost.get_untracked().map_or_else(div, |(_, from, to, name, ms)| {
                        flight_layer(from, to, ms, move || name.clone(), false)
                    })
                },
            ))
            .child(show(
                move || grab.with(|g| g.as_ref().is_some_and(|g| g.active)),
                move || {
                    let local = move || {
                        grab.with(|g| {
                            g.as_ref().map_or((0.0, 0.0, 0.0), |g| {
                                root.get().map_or((0.0, 0.0, 0.0), |b| {
                                    (
                                        g.point.0 - b.x + 5.0,
                                        g.point.1 - b.y + 5.0,
                                        if crate::motion::reduced() { 0.0 } else { g.tilt },
                                    )
                                })
                            })
                        })
                    };
                    div()
                        .position(Position::Absolute)
                        .left(move || local().0)
                        .top(move || local().1)
                        .rotate(move || local().2)
                        .aria_hidden(true)
                        .inert(true)
                        .padding(7.0)
                        .radius(move || c.get().radius.md)
                        .background(move || c.get().fill_active)
                        .child(text_bound(move || {
                            grab.with(|g| g.as_ref().map_or_else(String::new, |v| file_name(&v.id).to_owned()))
                        }))
                },
            ))
            .into_element()
    })
    .into_element()
}
