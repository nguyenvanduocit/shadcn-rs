//! Generate takes, review them in sync, and place finished shots into a project edit.
use super::credits::{Ledger, credit_controls};
use super::parts::Source;
use super::parts::{
    TemplateAccount, TemplateLayout, Timer, action, button_label, choice, col, heading, pane, quiet, rail, row,
    selected, shell, status, view_links, windowed,
};
use crate::billing::{CreditPack, CreditSpend};
use crate::video::*;
use gui::Element;
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, FocusHandle, Signal};
/// Video studio views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VsView {
    /// The generate case.
    #[default]
    Generate,
    /// The storyboard case.
    Storyboard,
    /// The edit case.
    Edit,
}
/// A video project and its editable shots and clips.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VsProject {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The shots for this record.
    pub shots: Vec<StoryboardShot>,
    /// The clips for this record.
    pub clips: Vec<TimelineClip>,
}
impl Default for VsProject {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            shots: Default::default(),
            clips: Default::default(),
        }
    }
}
impl VsProject {
    setters!(id: String, name: String, shots: Vec<StoryboardShot>, clips: Vec<TimelineClip>);
}
/// A generation model and the length and pricing contract it enforces.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VsModel {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The limits for this record.
    pub limits: VideoModelLimits,
}
impl Default for VsModel {
    fn default() -> Self {
        Self {
            id: "studio".into(),
            name: "Studio".into(),
            limits: Default::default(),
        }
    }
}
impl VsModel {
    setters!(id: String, name: String, limits: VideoModelLimits);
}
/// A decoded source still for a scripted take.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VideoStill {
    /// The image for this record.
    pub image: Option<gui::ImageSource>,
    /// Alternative text.
    pub alt: String,
}
impl Default for VideoStill {
    fn default() -> Self {
        Self {
            image: Default::default(),
            alt: Default::default(),
        }
    }
}
impl VideoStill {
    setters!(image: Option<gui::ImageSource>, alt: String);
}
/// A project take and its queue state.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VideoTake {
    /// Stable identifier.
    pub id: String,
    /// The project id for this record.
    pub project_id: String,
    /// The shot id for this record.
    pub shot_id: Option<String>,
    /// The prompt for this record.
    pub prompt: String,
    /// The model id for this record.
    pub model_id: String,
    /// The params for this record.
    pub params: VideoPromptParams,
    /// The cost for this record.
    pub cost: f64,
    /// The state for this record.
    pub state: QueueJobStatus,
    /// The source for this record.
    pub source: Option<ClipSource>,
    /// The poster for this record.
    pub poster: Option<gui::ImageSource>,
    /// Current progress, if available.
    pub progress: f64,
    /// Error message, if any.
    pub error: Option<String>,
}
impl Default for VideoTake {
    fn default() -> Self {
        Self {
            id: Default::default(),
            project_id: Default::default(),
            shot_id: Default::default(),
            prompt: Default::default(),
            model_id: Default::default(),
            params: Default::default(),
            cost: Default::default(),
            state: Default::default(),
            source: Default::default(),
            poster: Default::default(),
            progress: Default::default(),
            error: Default::default(),
        }
    }
}
impl VideoTake {
    setters!(id: String, project_id: String, shot_id: Option<String>, prompt: String, model_id: String, params: VideoPromptParams, cost: f64, state: QueueJobStatus, source: Option<ClipSource>, poster: Option<gui::ImageSource>, progress: f64, error: Option<String>);
}
/// A complete edit snapshot for the host encoder.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VsExportRequest {
    /// The project id for this record.
    pub project_id: String,
    /// The clips for this record.
    pub clips: Vec<TimelineClip>,
    /// The sources for this record.
    pub sources: Vec<(String, ClipSource)>,
    /// Frame rate used for time conversion.
    pub fps: FrameRate,
}
impl Default for VsExportRequest {
    fn default() -> Self {
        Self {
            project_id: Default::default(),
            clips: Default::default(),
            sources: Default::default(),
            fps: Default::default(),
        }
    }
}
impl VsExportRequest {
    setters!(project_id: String, clips: Vec<TimelineClip>, sources: Vec<(String,ClipSource)>, fps: FrameRate);
}
/// Inputs for [`video_studio_app`].
#[derive(Clone)]
#[non_exhaustive]
pub struct VideoStudioAppProps {
    /// The projects for this configuration.
    pub projects: Vec<VsProject>,
    /// The takes for this configuration.
    pub takes: Vec<VideoTake>,
    /// The models for this configuration.
    pub models: Vec<VsModel>,
    /// The pool for this configuration.
    pub pool: Vec<VideoStill>,
    /// The shot stills for this configuration.
    pub shot_stills: std::collections::BTreeMap<String, VideoStill>,
    /// The credits for this configuration.
    pub credits: f64,
    /// The spend for this configuration.
    pub spend: Vec<CreditSpend>,
    /// The packs for this configuration.
    pub packs: Vec<CreditPack>,
    /// The account for this configuration.
    pub account: TemplateAccount,
    /// Initial prompt when uncontrolled.
    pub default_prompt: String,
    /// Initial params when uncontrolled.
    pub default_params: VideoPromptParams,
    /// Initial view when uncontrolled.
    pub default_view: VsView,
    /// Initial queue open when uncontrolled.
    pub default_queue_open: bool,
    /// Initial export open when uncontrolled.
    pub default_export_open: bool,
    /// Callback invoked for export.
    pub on_export: Option<gui::Callback<VsExportRequest>>,
    /// Callback invoked for pick frame.
    pub on_pick_frame: Option<gui::Callback<VideoFrameSlot, gui::ImageSource>>,
    /// The fail for this configuration.
    pub fail: Option<gui::Callback<VideoTake, Option<String>>>,
    /// The layout for this configuration.
    pub layout: TemplateLayout,
    /// The now for this configuration.
    pub now: Option<u64>,
}
impl Default for VideoStudioAppProps {
    fn default() -> Self {
        Self {
            projects: Default::default(),
            takes: Default::default(),
            models: Default::default(),
            pool: Default::default(),
            shot_stills: Default::default(),
            credits: 30.0,
            spend: Default::default(),
            packs: Default::default(),
            account: Default::default(),
            default_prompt: Default::default(),
            default_params: Default::default(),
            default_view: Default::default(),
            default_queue_open: Default::default(),
            default_export_open: Default::default(),
            on_export: Default::default(),
            on_pick_frame: Default::default(),
            fail: Default::default(),
            layout: Default::default(),
            now: Default::default(),
        }
    }
}
impl VideoStudioAppProps {
    setters!(projects: Vec<VsProject>, takes: Vec<VideoTake>, models: Vec<VsModel>, pool: Vec<VideoStill>, shot_stills: std::collections::BTreeMap<String,VideoStill>, credits: f64, spend: Vec<CreditSpend>, packs: Vec<CreditPack>, account: TemplateAccount, default_prompt: String, default_params: VideoPromptParams, default_view: VsView, default_queue_open: bool, default_export_open: bool, on_pick_frame: Option<gui::Callback<VideoFrameSlot,gui::ImageSource>>, fail: Option<gui::Callback<VideoTake,Option<String>>>, layout: TemplateLayout, now: Option<u64>);
    /// Set the handler.
    #[must_use]
    pub fn on_export(mut self, handler: impl Fn(VsExportRequest) + 'static) -> Self {
        self.on_export = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the video studio app.
pub fn video_studio_app<M>(props: impl IntoValue<VideoStudioAppProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let source = Source::new(props);

        let c = crate::use_chatcn();
        let ledger = Ledger::new(source.now(|p| p.credits), source.now(|p| p.spend.clone()));
        let buy = Signal::new(false);
        let view = Signal::new(source.now(|p| p.default_view));
        let queue = Signal::new(source.now(|p| p.default_queue_open));
        let export = Signal::new(source.now(|p| p.default_export_open));
        let focus = FocusHandle::new();
        let open_take = Signal::new(None::<String>);
        let comparison = Signal::new(Vec::<String>::new());
        let picked = Signal::new(None::<String>);
        let show_compare = Signal::new(false);
        let project_id = Signal::new(None::<String>);
        let model_id = Signal::new(None::<String>);
        let prompt = Signal::new(source.now(|p| p.default_prompt.clone()));
        let params = Signal::new(source.now(|p| p.default_params.clone()));
        let drafts = Signal::new(std::collections::BTreeMap::<String, Vec<StoryboardShot>>::new());
        let edits = Signal::new(std::collections::BTreeMap::<String, Vec<TimelineClip>>::new());
        let local = Signal::new(Vec::<VideoTake>::new());
        let playhead = Signal::new(0.0);
        let notices = Signal::new(String::new());
        let count = Signal::new(0_u64);
        let timer = Timer::scoped();
        let project =
            Computed::new(move || source.read(|p| choice(&p.projects, project_id.get().as_deref(), |r| &r.id)));
        let model = Computed::new(move || source.read(|p| choice(&p.models, model_id.get().as_deref(), |r| &r.id)));
        let all = Computed::new(move || {
            source.read(|p| {
                let mut rows = local.get();
                rows.extend(
                    p.takes
                        .iter()
                        .filter(|t| !local.with(|v| v.iter().any(|v| v.id == t.id)))
                        .cloned(),
                );
                rows
            })
        });
        let takes = Computed::new(move || {
            all.with(|rows| {
                project.with(|p| {
                    rows.iter()
                        .filter(|r| r.project_id == p.id)
                        .cloned()
                        .collect::<Vec<_>>()
                })
            })
        });
        let latest = Computed::new(move || takes.with(|v| v.first().cloned()));
        let viewer = Computed::new(move || {
            open_take.with(|id| takes.with(|r| r.iter().find(|r| id.as_ref() == Some(&r.id)).cloned()))
        });
        let shots = Computed::new(move || {
            project.with(|p| {
                drafts
                    .with(|v| v.get(&p.id).cloned())
                    .unwrap_or_else(|| p.shots.clone())
            })
        });
        let clips = Computed::new(move || {
            project.with(|p| edits.with(|v| v.get(&p.id).cloned()).unwrap_or_else(|| p.clips.clone()))
        });
        let running = Computed::new(move || {
            local.with(|v| {
                v.iter()
                    .any(|r| r.state == QueueJobStatus::Rendering || r.state == QueueJobStatus::Waiting)
            })
        });
        let arm = {
            let timer = timer.clone();
            move || schedule_video(source, local, ledger, notices, timer.clone())
        };
        let arm = std::rc::Rc::new(arm);
        let next_take = {
            let arm = arm.clone();
            move |request: VideoGenerationRequest, shot: Option<String>| {
                let project = project.get_untracked();
                let model = model.get_untracked();
                if project.id.is_empty() {
                    notices.set("Create a project before rendering".into());
                    return;
                }
                if request.prompt.trim().is_empty() || !model.limits.allows(request.params.duration) {
                    return;
                }
                if let Some(id) = &shot
                    && local.with_untracked(|v| {
                        v.iter().any(|r| {
                            r.project_id == project.id
                                && r.shot_id.as_ref() == Some(id)
                                && matches!(r.state, QueueJobStatus::Waiting | QueueJobStatus::Rendering)
                        })
                    })
                {
                    return;
                }
                let seq = count.get_untracked();
                let id = (1..=all.with_untracked(Vec::len).saturating_add(1))
                    .map(|i| format!("take-{}", seq.saturating_add(u64::try_from(i).unwrap_or(u64::MAX))))
                    .find(|id| !all.with_untracked(|r| r.iter().any(|t| &t.id == id)));
                let Some(id) = id else {
                    return;
                };
                let cost = model.limits.cost(request.params.duration);
                if !ledger.charge(&id, "Video render", cost) {
                    notices.set("Not enough credits for this take".into());
                    buy.set(true);
                    return;
                }
                count.set(seq.saturating_add(1));
                let poster = request.params.start_frame.clone().or_else(|| {
                    source.now(|p| {
                        shot.as_ref()
                            .and_then(|id| p.shot_stills.get(id))
                            .or_else(|| p.pool.first())
                            .and_then(|p| p.image.clone())
                    })
                });
                local.update(|v| {
                    v.insert(
                        0,
                        VideoTake::default()
                            .id(id)
                            .project_id(project.id)
                            .shot_id(shot)
                            .prompt(request.prompt)
                            .params(request.params)
                            .model_id(model.id)
                            .cost(cost)
                            .poster(poster),
                    )
                });
                notices.set("Take added to the render queue".into());
                arm();
            }
        };
        let next_take = std::rc::Rc::new(next_take);
        let cancel = move |id: String| {
            let mut report = None;
            local.update(|v| {
                if let Some(job) = v
                    .iter_mut()
                    .find(|t| t.id == id && matches!(t.state, QueueJobStatus::Waiting | QueueJobStatus::Rendering))
                {
                    report = Some(job.cost);
                    job.state = QueueJobStatus::Canceled;
                }
            });
            if let Some(cost) = report {
                ledger.credit(&id, "Canceled render refund", cost);
                notices.set("Take canceled. Credits returned.".into());
            }
        };
        let reorder = move |order: Vec<QueueJob>| {
            local.update(|rows| {
                rows.sort_by_key(|r| {
                    if r.state == QueueJobStatus::Waiting {
                        order.iter().position(|j| j.id == r.id).unwrap_or(usize::MAX)
                    } else {
                        0
                    }
                })
            });
        };
        let add_to_edit = move |take: VideoTake| {
            if take.state != QueueJobStatus::Done {
                return;
            }
            let mut next = clips.get_untracked();
            let end = next
                .iter()
                .map(|v| v.span.end)
                .filter(|v| v.is_finite())
                .fold(0.0, f64::max);
            let Some(id) = (1..=next.len().saturating_add(1))
                .map(|i| format!("{}:clip-{i}", take.id))
                .find(|id| !next.iter().any(|v| &v.id == id))
            else {
                return;
            };
            next.push(
                TimelineClip::default()
                    .id(id)
                    .track_id("video".into())
                    .label(take.prompt.clone())
                    .span(VideoSpan {
                        start: end,
                        end: end + take.params.duration,
                    })
                    .source_duration(Some(take.params.duration))
                    .thumbnail(take.poster),
            );
            edits.update(|v| {
                v.insert(take.project_id, next);
            });
            view.set(VsView::Edit);
            notices.set("Take placed on the timeline".into());
        };
        let change_project = move |id: String| {
            project_id.set(Some(id));
            open_take.set(None);
            comparison.set(Vec::new());
            show_compare.set(false);
            picked.set(None);
            playhead.set(0.0);
        };
        let projects = Computed::new(move || source.read(|p| p.projects.clone()));
        let models = Computed::new(move || source.read(|p| p.models.clone()));
        let sidebar = rail(
            "video-studio-rail",
            || "Video studio".into(),
            move || project.with(|p| p.name.clone()),
            move || source.read(|p| p.account.clone()),
        )
        .child(view_links(&VIDEO_TABS, view, move |v| {
            open_take.set(None);
            view.set(v);
        }))
        .child(windowed(
            34.0,
            180.0,
            projects,
            |p| p.id.clone(),
            move |r| {
                selected(
                    button_label(
                        "video-studio-project",
                        move || r.with(|r| r.name.clone()),
                        move || change_project(r.with_untracked(|r| r.id.clone())),
                    ),
                    move || r.with(|r| project.with(|p| p.id == r.id)),
                )
            },
        ))
        .child(
            action("video-studio-queue-toggle", "Render queue", move || {
                queue.set(!queue.get_untracked())
            })
            .aria_expanded(move || Some(queue.get())),
        );
        let body = pane("video-studio-app")
            .on_window_key(move |e| {
                if e.is(gui::NamedKey::Escape) {
                    if show_compare.get_untracked() {
                        show_compare.set(false);
                        return true;
                    }
                    if open_take.with_untracked(Option::is_some) {
                        open_take.set(None);
                        return true;
                    }
                }
                if (e.modifiers.control || e.modifiers.command)
                    && e.modifiers.shift
                    && matches!(e.key,gui::Key::Character(ref s) if s.eq_ignore_ascii_case("e"))
                {
                    export.set(true);
                    return true;
                }
                false
            })
            .child(
                heading(1, move || {
                    match view.get() {
                        VsView::Generate => "Generate video",
                        VsView::Storyboard => "Storyboard",
                        VsView::Edit => "Edit timeline",
                    }
                    .into()
                })
                .focusable()
                .track_focus(focus),
            )
            .child(credit_controls(ledger, "credits", buy, move || {
                source.read(|p| p.packs.clone())
            }))
            .child(status(move || notices.get()))
            .child(show(
                move || !queue.get() && running.get(),
                move || {
                    row(5.0).child(status(|| "Render queue is active".into())).child(action(
                        "video-studio-view-queue",
                        "View queue",
                        move || queue.set(true),
                    ))
                },
            ))
            .child(dynamic_view(move || view.get(), {
                let next_take = next_take.clone();
                move |v| match v {
                    VsView::Generate => {
                        let generate = next_take.clone();
                        col(9.0)
                            .child(windowed(
                                32.0,
                                110.0,
                                models,
                                |r| r.id.clone(),
                                move |r| {
                                    selected(
                                        button_label(
                                            "video-studio-model",
                                            move || r.with(|r| r.name.clone()),
                                            move || model_id.set(Some(r.with_untracked(|r| r.id.clone()))),
                                        ),
                                        move || model.with(|m| r.with(|r| m.id == r.id)),
                                    )
                                },
                            ))
                            .child(video_prompt_bar(move || {
                                let next = generate.clone();
                                let m = model.get();
                                let mut p = VideoPromptBarProps::default()
                                    .value(Some(prompt.get()))
                                    .params(Some(params.get()))
                                    .limits(m.limits)
                                    .model_name(m.name)
                                    .balance(Some(ledger.balance.get()))
                                    .disabled(project.with(|p| p.id.is_empty()))
                                    .on_value_change(move |v| prompt.set(v))
                                    .on_params_change(move |v| params.set(v))
                                    .on_generate(move |req| next(req, None));
                                if source.read(|p| p.on_pick_frame.is_some()) {
                                    p = p.on_pick_frame(move |slot| {
                                        if let Some(im) =
                                            source.now(|p| p.on_pick_frame.as_ref().and_then(|f| f.call(slot)))
                                        {
                                            params.update(|p| match slot {
                                                VideoFrameSlot::Start => p.start_frame = Some(im),
                                                VideoFrameSlot::End => p.end_frame = Some(im),
                                            });
                                        }
                                    });
                                }
                                p
                            }))
                            .child(show(
                                move || latest.with(Option::is_some),
                                move || {
                                    render_filmstrip(move || {
                                        let Some(t) = latest.get() else {
                                            return RenderFilmstripProps::default();
                                        };
                                        let state = match t.state {
                                            QueueJobStatus::Done => FilmstripStatus::Done,
                                            QueueJobStatus::Failed => FilmstripStatus::Error,
                                            QueueJobStatus::Canceled => FilmstripStatus::Canceled,
                                            _ => FilmstripStatus::Rendering,
                                        };
                                        let render_id = t.id.clone();
                                        let n = 8_u16;
                                        let frames = (0..n)
                                            .map(|i| {
                                                let ready = t.state == QueueJobStatus::Done
                                                    || f64::from(i.saturating_add(1)) / f64::from(n) <= t.progress;
                                                FilmstripFrame::default()
                                                    .id(format!("{}-{i}", t.id))
                                                    .frame(Some(u64::from(i).saturating_mul(12)))
                                                    .src(if ready { t.poster.clone() } else { None })
                                                    .status(if ready {
                                                        FilmstripFrameStatus::Ready
                                                    } else {
                                                        FilmstripFrameStatus::Waiting
                                                    })
                                            })
                                            .collect();
                                        RenderFilmstripProps::default()
                                            .frames(frames)
                                            .status(state)
                                            .layout(FilmstripLayout::Grid)
                                            .error(t.error)
                                            .on_stop(move || cancel(render_id.clone()))
                                            .on_frame_select(move |_| open_take.set(Some(t.id.clone())))
                                    })
                                },
                            ))
                            .child(heading(2, || "Takes".into()))
                            .child(windowed(
                                166.0,
                                405.0,
                                takes,
                                |t| t.id.clone(),
                                move |t| {
                                    col(5.0)
                                        .child(loop_card(move || {
                                            t.with(|t| {
                                                LoopCardProps::default()
                                                    .clip(t.source.clone())
                                                    .poster(t.poster.clone())
                                                    .title(t.prompt.clone())
                                                    .meta(format!("{:.1} s · {}", t.params.duration, t.model_id))
                                                    .status(match t.state {
                                                        QueueJobStatus::Done => LoopCardStatus::Ready,
                                                        QueueJobStatus::Failed | QueueJobStatus::Canceled => {
                                                            LoopCardStatus::Error
                                                        }
                                                        QueueJobStatus::Rendering => LoopCardStatus::Rendering,
                                                        QueueJobStatus::Waiting => LoopCardStatus::Loading,
                                                    })
                                                    .progress(Some(t.progress))
                                                    .error(t.error.clone())
                                                    .on_open(move |_| {
                                                        open_take.set(Some(t.with_untracked(|t| t.id.clone())))
                                                    })
                                            })
                                        }))
                                        .child(show(
                                            move || t.with(|t| t.state == QueueJobStatus::Done),
                                            move || {
                                                button_label(
                                                    "video-studio-compare-select",
                                                    move || {
                                                        if comparison.with(|v| t.with(|t| v.contains(&t.id))) {
                                                            "Remove from comparison".into()
                                                        } else {
                                                            "Add to comparison".into()
                                                        }
                                                    },
                                                    move || {
                                                        let id = t.with_untracked(|t| t.id.clone());
                                                        comparison.update(|v| {
                                                            if v.contains(&id) {
                                                                v.retain(|r| r != &id);
                                                            } else if v.len() < 4 {
                                                                v.push(id);
                                                            }
                                                        });
                                                    },
                                                )
                                            },
                                        ))
                                },
                            ))
                            .child(
                                action("video-studio-compare", "Compare selected takes", move || {
                                    show_compare.set(true)
                                })
                                .disabled(move || comparison.with(Vec::len) < 2),
                            )
                            .into_element()
                    }
                    VsView::Storyboard => {
                        let generate = next_take.clone();
                        col(9.0)
                            .child(shot_storyboard(move || {
                                let one = generate.clone();
                                let many = generate.clone();
                                let retry = generate.clone();
                                let mut rows = shots.get();
                                for shot in &mut rows {
                                    if let Some(take) =
                                        takes.with(|v| v.iter().find(|r| r.shot_id.as_ref() == Some(&shot.id)).cloned())
                                    {
                                        shot.status = match take.state {
                                            QueueJobStatus::Done => StoryboardStatus::Ready,
                                            QueueJobStatus::Failed => StoryboardStatus::Failed,
                                            QueueJobStatus::Canceled => StoryboardStatus::Draft,
                                            _ => StoryboardStatus::Generating,
                                        };
                                        shot.image = take.poster;
                                        shot.error = take.error;
                                        shot.progress = Some(take.progress);
                                    }
                                }
                                ShotStoryboardProps::default()
                                    .shots(Some(rows))
                                    .limits(model.with(|m| m.limits.clone()))
                                    .balance(Some(ledger.balance.get()))
                                    .on_shots_change(move |rows| {
                                        drafts.update(|v| {
                                            v.insert(project.with_untracked(|p| p.id.clone()), rows);
                                        });
                                    })
                                    .on_generate(move |id| {
                                        if let Some(shot) =
                                            shots.with_untracked(|v| v.iter().find(|s| s.id == id).cloned())
                                        {
                                            one(shot_request(&shot), Some(id));
                                        }
                                    })
                                    .on_retry(move |id| {
                                        if let Some(shot) =
                                            shots.with_untracked(|v| v.iter().find(|s| s.id == id).cloned())
                                        {
                                            retry(shot_request(&shot), Some(id));
                                        }
                                    })
                                    .on_generate_all(move |list| {
                                        for shot in list {
                                            many(shot_request(&shot), Some(shot.id));
                                        }
                                    })
                                    .on_stop(move |id| {
                                        if let Some(job) = takes.with_untracked(|v| {
                                            v.iter().find(|r| r.shot_id.as_ref() == Some(&id)).map(|r| r.id.clone())
                                        }) {
                                            cancel(job);
                                        }
                                    })
                            }))
                            .child(action(
                                "video-studio-place-shots",
                                "Place finished shots on timeline",
                                move || {
                                    let order = shots.get_untracked();
                                    let rows = takes.get_untracked();
                                    for shot in order {
                                        if let Some(t) = rows.iter().find(|r| {
                                            r.shot_id.as_ref() == Some(&shot.id) && r.state == QueueJobStatus::Done
                                        }) {
                                            add_to_edit(t.clone());
                                        }
                                    }
                                },
                            ))
                            .into_element()
                    }
                    VsView::Edit => col(9.0)
                        .child(clip_view(
                            move || {
                                let at = playhead.get();
                                clips.with(|v| {
                                    v.iter()
                                        .rev()
                                        .find(|clip| clip.span.start <= at && clip.span.end >= at)
                                        .and_then(|clip| takes.with(|r| source_for_clip(r, clip).cloned()))
                                })
                            },
                            move || {
                                let at = playhead.get();
                                clips.with(|v| {
                                    v.iter()
                                        .rev()
                                        .find(|clip| clip.span.start <= at && clip.span.end >= at)
                                        .map_or(0.0, |clip| at - clip.span.start + clip.source_in)
                                })
                            },
                            || "Timeline preview".into(),
                        ))
                        .child(clip_timeline(move || {
                            ClipTimelineProps::default()
                                .tracks(video_tracks())
                                .clips(Some(clips.get()))
                                .time(Some(playhead.get()))
                                .on_time_change(move |v| playhead.set(v))
                                .on_clips_change(move |v| {
                                    edits.update(|r| {
                                        r.insert(project.with_untracked(|p| p.id.clone()), v);
                                    });
                                })
                        }))
                        .child(
                            action("video-studio-export", "Export edit", move || export.set(true))
                                .disabled(move || clips.with(Vec::is_empty)),
                        )
                        .into_element(),
                }
            }))
            .child(show(move || viewer.with(Option::is_some), {
                let retry = next_take.clone();
                move || {
                    let retry = retry.clone();
                    crate::primitives::dialog::dialog(
                        crate::primitives::dialog::DialogSize::Xl,
                        "Take review",
                        move |panel| {
                            panel.child(
                                col(8.0)
                                    .child(video_player_pro(move || {
                                        VideoPlayerProProps::default()
                                            .source(viewer.with(|v| v.as_ref().and_then(|v| v.source.clone())))
                                            .label(viewer.with(|v| {
                                                v.as_ref().map_or_else(|| "Take".into(), |v| v.prompt.clone())
                                            }))
                                    }))
                                    .child(
                                        row(5.0)
                                            .child(action("video-studio-take-place", "Add to timeline", move || {
                                                if let Some(t) = viewer.get_untracked() {
                                                    add_to_edit(t);
                                                    open_take.set(None);
                                                }
                                            }))
                                            .child(action("video-studio-take-start", "Use as start frame", move || {
                                                if let Some(t) = viewer.get_untracked() {
                                                    params.update(|v| v.start_frame = t.poster);
                                                    open_take.set(None);
                                                }
                                            }))
                                            .child(action(
                                                "video-studio-take-another",
                                                "Render another take",
                                                move || {
                                                    if let Some(t) = viewer.get_untracked() {
                                                        retry(
                                                            VideoGenerationRequest::default()
                                                                .prompt(t.prompt)
                                                                .params(t.params)
                                                                .cost(t.cost),
                                                            t.shot_id,
                                                        );
                                                        open_take.set(None);
                                                    }
                                                },
                                            ))
                                            .child(action("video-studio-take-best", "Pick as best", move || {
                                                picked.set(viewer.with_untracked(|v| v.as_ref().map(|v| v.id.clone())));
                                                notices.set("Best take selected".into());
                                                open_take.set(None);
                                            }))
                                            .child(action("video-studio-close-take", "Close take", move || {
                                                open_take.set(None)
                                            })),
                                    ),
                            )
                        },
                    )
                    .default_open(true)
                    .on_open_change(move |on| {
                        if !on {
                            open_take.set(None);
                        }
                    })
                }
            }))
            .child(
                crate::primitives::dialog::dialog(
                    crate::primitives::dialog::DialogSize::Xl,
                    "Compare takes",
                    move |p| {
                        p.child(video_compare(move || {
                            let found = takes.with(|v| {
                                comparison.with(|ids| {
                                    ids.iter()
                                        .filter_map(|id| {
                                            v.iter().find(|t| &t.id == id).map(|t| {
                                                CompareVariant::default()
                                                    .id(t.id.clone())
                                                    .label(t.prompt.clone())
                                                    .source(t.source.clone())
                                            })
                                        })
                                        .collect()
                                })
                            });
                            VideoCompareProps::default()
                                .variants(found)
                                .picked(picked.get())
                                .on_picked_change(move |id| picked.set(id))
                        }))
                    },
                )
                .open(show_compare),
            )
            .child(
                crate::primitives::dialog::dialog(
                    crate::primitives::dialog::DialogSize::Md,
                    "Export video",
                    move |p| {
                        p.child(
                            col(7.0)
                                .child(quiet(c, move || {
                                    format!("{} clips in the edit · 24 frames per second", clips.with(Vec::len))
                                }))
                                .child(
                                    action("video-studio-confirm-export", "Export", move || {
                                        if let Some(f) = source.now(|p| p.on_export.clone()) {
                                            let clips = clips.get_untracked();
                                            if clips.is_empty() {
                                                return;
                                            }
                                            let sources = takes.with_untracked(|v| {
                                                clips
                                                    .iter()
                                                    .filter_map(|clip| {
                                                        source_for_clip(v, clip)
                                                            .cloned()
                                                            .map(|source| (clip.id.clone(), source))
                                                    })
                                                    .collect()
                                            });
                                            f.call(
                                                VsExportRequest::default()
                                                    .project_id(project.with_untracked(|p| p.id.clone()))
                                                    .clips(clips)
                                                    .sources(sources),
                                            );
                                            notices.set("Export requested".into());
                                            export.set(false);
                                        }
                                    })
                                    .disabled(move || {
                                        source.read(|p| p.on_export.is_none()) || clips.with(Vec::is_empty)
                                    }),
                                ),
                        )
                    },
                )
                .open(export),
            );
        let panel = pane("video-studio-queue-panel")
            .child(action("video-studio-queue-close", "Close queue", move || {
                queue.set(false)
            }))
            .child(generation_queue(move || {
                let jobs = local.with(|v| {
                    v.iter()
                        .rev()
                        .map(|t| {
                            QueueJob::default()
                                .id(t.id.clone())
                                .prompt(t.prompt.clone())
                                .status(t.state)
                                .progress(Some(t.progress))
                                .thumbnail(t.poster.clone())
                                .credits(t.cost)
                                .error(t.error.clone())
                        })
                        .collect()
                });
                GenerationQueueProps::default()
                    .jobs(jobs)
                    .on_jobs_change(reorder)
                    .on_cancel(cancel)
                    .on_open(move |id| open_take.set(Some(id)))
                    .on_clear_finished(move || {
                        local.update(|v| {
                            v.retain(|t| t.state != QueueJobStatus::Canceled && t.state != QueueJobStatus::Failed)
                        })
                    })
            }));
        shell(
            move || source.read(|p| p.layout),
            focus,
            sidebar,
            body,
            Some(("Render queue", queue, panel)),
            &[
                ("Export edit", "Mod+Shift+E", "Edit"),
                ("Move selected shot", "Alt + arrows", "Storyboard"),
            ],
        )
    })
    .into_element()
}

const VIDEO_TABS: [(VsView, &str, &str); 3] = [
    (VsView::Generate, "video-studio-generate", "Generate"),
    (VsView::Storyboard, "video-studio-storyboard", "Storyboard"),
    (VsView::Edit, "video-studio-edit", "Edit"),
];
fn source_for_clip<'a>(takes: &'a [VideoTake], clip: &TimelineClip) -> Option<&'a ClipSource> {
    takes
        .iter()
        .filter(|t| clip.id == t.id || clip.id.strip_prefix(&t.id).is_some_and(|s| s.starts_with(":clip-")))
        .max_by_key(|t| t.id.len())
        .and_then(|t| t.source.as_ref())
}
fn shot_request(shot: &StoryboardShot) -> VideoGenerationRequest {
    VideoGenerationRequest::default().prompt(shot.prompt.clone()).params(
        VideoPromptParams::default()
            .duration(shot.seconds)
            .camera(shot.camera.clone()),
    )
}
fn video_tracks() -> Vec<TimelineTrack> {
    vec![
        TimelineTrack::default().id("overlay".into()).label("Overlay".into()),
        TimelineTrack::default().id("video".into()).label("Shots".into()),
        TimelineTrack::default()
            .id("score".into())
            .label("Score".into())
            .kind(TimelineTrackKind::Audio),
    ]
}
fn schedule_video(
    source: Source<VideoStudioAppProps>,
    rows: Signal<Vec<VideoTake>>,
    ledger: Ledger,
    report: Signal<String>,
    timer: Timer,
) {
    let mut all = rows.get_untracked();
    if !all.iter().any(|r| r.state == QueueJobStatus::Rendering) {
        if let Some(job) = all.iter_mut().rev().find(|r| r.state == QueueJobStatus::Waiting) {
            job.state = QueueJobStatus::Rendering;
            rows.set(all);
        } else {
            return;
        }
    }
    let next = timer.clone();
    timer.start(std::time::Duration::from_millis(140), move || {
        let current = rows.with_untracked(|jobs| jobs.iter().find(|r| r.state == QueueJobStatus::Rendering).cloned());
        if let Some(mut job) = current {
            job.progress = (job.progress + 0.125).min(1.0);
            let id = job.id.clone();
            if job.progress >= 1.0 {
                let error = source.now(|p| p.fail.as_ref().and_then(|f| f.call(job.clone())).flatten());
                if !rows.with_untracked(|jobs| jobs.iter().any(|r| r.id == id && r.state == QueueJobStatus::Rendering))
                {
                    return;
                }
                if let Some(error) = error {
                    job.state = QueueJobStatus::Failed;
                    job.error = Some(error);
                    ledger.credit(&job.id, "Failed render refund", job.cost);
                    report.set("Render failed. Credits returned.".into());
                } else {
                    job.state = QueueJobStatus::Done;
                    job.source = Some(job.poster.clone().map_or_else(
                        || ClipSource::new(job.params.duration, FrameRate::F24, Vec::new()),
                        |image| ClipSource::still(job.params.duration, image),
                    ));
                    report.set("Take ready".into());
                }
            }
            rows.update(|jobs| {
                if let Some(row) = jobs
                    .iter_mut()
                    .find(|r| r.id == id && r.state == QueueJobStatus::Rendering)
                {
                    *row = job;
                }
            });
        }
        schedule_video(source, rows, ledger, report, next.clone());
    });
}
