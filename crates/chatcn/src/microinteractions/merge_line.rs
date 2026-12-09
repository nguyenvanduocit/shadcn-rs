//! Merge line interaction.

use super::run_check::{button, column, note, phase, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, div, text_bound};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// An entry in a commit history.
pub struct MergeLineCommit {
    /// Stable commit identity.
    pub id: String,
    /// Subject line.
    pub message: String,
    /// Optional short hash.
    pub hash: Option<String>,
}
impl MergeLineCommit {
    /// Create a commit entry.
    pub fn new(id: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            message: message.into(),
            hash: None,
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct MergeLineProps {
    /// branch setting.
    pub branch: String,
    /// branch commits setting.
    pub branch_commits: Vec<MergeLineCommit>,
    /// main commits setting.
    pub main_commits: Vec<MergeLineCommit>,
    /// merged setting.
    pub merged: bool,
    /// on merge setting.
    pub on_merge: Option<gui::Callback<()>>,
}
impl Default for MergeLineProps {
    fn default() -> Self {
        Self {
            branch: "agent".into(),
            branch_commits: Default::default(),
            main_commits: Default::default(),
            merged: Default::default(),
            on_merge: None,
        }
    }
}
impl MergeLineProps {
    setters!(branch: String, branch_commits: Vec<MergeLineCommit>, main_commits: Vec<MergeLineCommit>, merged: bool);
    /// Install the on merge callback.
    #[must_use]
    pub fn on_merge(mut self, f: impl Fn() + 'static) -> Self {
        self.on_merge = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the merge line.
pub fn merge_line<M>(props: impl IntoValue<MergeLineProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let merged = move || p.with(|p| p.merged);
        let history = Computed::new(move || {
            p.with(|p| {
                let mut seen = std::collections::HashSet::new();
                p.branch_commits
                    .iter()
                    .map(|x| (true, x))
                    .chain(p.main_commits.iter().map(|x| (false, x)))
                    .filter(|(_, x)| seen.insert(x.id.as_str()))
                    .map(|(branch, x)| (branch, x.clone()))
                    .collect::<Vec<_>>()
            })
        });
        let (at, tick) = phase(merged, Duration::from_millis(620), |_, n| *n);
        let f = move || {
            at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |t| {
                (tick.get().saturating_sub(t).as_secs_f32() / 0.46).clamp(0.0, 1.0)
            })
        };
        let guard = crate::evals::scores_parts::OnePress::new(move || (merged(), history.get()));
        column()
            .named("merge-line")
            .padding(12.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.lg)
            .child(
                row()
                    .child(
                        text_bound(move || p.with(|p| p.branch.clone()))
                            .font_weight(650)
                            .flex_grow(1.0),
                    )
                    .child(show(
                        move || !merged() && p.with(|p| p.on_merge.is_some()),
                        move || {
                            button(
                                "merge-line-merge",
                                || "Merge".into(),
                                move || {
                                    if let Some(f) = source.now(|p| {
                                        (!p.merged && !p.branch_commits.is_empty())
                                            .then(|| p.on_merge.clone())
                                            .flatten()
                                    }) && guard.take()
                                    {
                                        let _ = f.call(());
                                    }
                                },
                            )
                            .unavailable(move || guard.held() || p.with(|p| p.branch_commits.is_empty()))
                        },
                    )),
            )
            .child(show(merged, move || {
                row()
                    .named("merge-line-commit")
                    .height(40.0)
                    .child(
                        crate::data::parts::canvas(move || {
                            let t = f();
                            let ink = c.get().accent;
                            let line = gui::Path::builder().move_to(35.0, 38.0).quad_to(
                                35.0,
                                38.0 - 26.0 * t,
                                35.0 - 25.0 * t,
                                38.0 - 26.0 * t,
                            );
                            vec![
                                crate::data::parts::stroke(line, ink, 2.0, None),
                                gui::Path::circle(10.0, 12.0, 4.0 + 5.0 * (1.0 - t)).fill(ink.opacity(t)),
                            ]
                        })
                        .width(46.0)
                        .height(40.0)
                        .aria_hidden(true),
                    )
                    .child(note(move || p.with(|p| format!("Merge {}", p.branch))))
            }))
            .child(
                crate::commerce::parts::windowed(
                    37.0,
                    296.0,
                    history,
                    |(_, x)| x.id.clone(),
                    move |item| {
                        let branch = move || item.with(|x| x.0);
                        row()
                            .named("merge-line-row")
                            .role(Role::ListItem)
                            .height(37.0)
                            .child(
                                div()
                                    .width(42.0)
                                    .height(37.0)
                                    .position(Position::Relative)
                                    .aria_hidden(true)
                                    .child(
                                        div()
                                            .position(Position::Absolute)
                                            .top(0.0)
                                            .bottom(0.0)
                                            .width(2.0)
                                            .left(move || if branch() { 34.0 } else { 9.0 })
                                            .background(move || if branch() { c.get().accent } else { c.get().border }),
                                    )
                                    .child(
                                        div()
                                            .position(Position::Absolute)
                                            .top(15.0)
                                            .height(8.0)
                                            .width(8.0)
                                            .radius(4.0)
                                            .left(move || if branch() { 31.0 } else { 6.0 })
                                            .background(
                                                move || if branch() { c.get().accent } else { c.get().fg_muted },
                                            ),
                                    ),
                            )
                            .child(
                                text_bound(move || item.with(|(_, x)| x.message.clone()))
                                    .flex_grow(1.0)
                                    .truncate(true),
                            )
                            .child(
                                note(move || item.with(|(_, x)| x.hash.clone().unwrap_or_default()))
                                    .font_family(c.mono()),
                            )
                            .translate_y(move || gui::style::Calc::px(if merged() { -32.0 * (1.0 - f()) } else { 0.0 }))
                    },
                )
                .role(Role::List)
                .aria_label("Commit history"),
            )
            .child(show(merged, move || {
                note(move || {
                    let n = history.with(|rows| rows.iter().filter(|(branch, _)| *branch).count());
                    format!("Merged into main, {n} commits")
                })
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
            }))
            .into_element()
    })
    .into_element()
}
