//! Generate images, save collections, and keep edit lineage while working on a credit budget.
use super::credits::{Ledger, credit_controls};
use super::parts::Source;
use super::parts::{
    OnePress, TemplateAccount, TemplateLayout, TemplateProject, Timer, action, button_label, choice, col, entered,
    heading, pane, quiet, rail, row, selected, shell, status, windowed,
};
use crate::billing::{CreditPack, CreditSpend, LimitPaywallProps, LimitPlan, limit_paywall};
use crate::media::*;
use gui::Element;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, NamedKey, Signal, TextField};
/// Image job type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StudioImageAction {
    /// The generate case.
    #[default]
    Generate,
    /// The vary case.
    Vary,
    /// The upscale case.
    Upscale,
    /// The inpaint case.
    Inpaint,
}
/// A saved collection of image identities.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StudioImageCollection {
    /// Stable identifier.
    pub id: String,
    /// The name for this record.
    pub name: String,
    /// The image ids for this record.
    pub image_ids: Vec<String>,
}
impl Default for StudioImageCollection {
    fn default() -> Self {
        Self {
            id: Default::default(),
            name: Default::default(),
            image_ids: Default::default(),
        }
    }
}
impl StudioImageCollection {
    setters!(id: String, name: String, image_ids: Vec<String>);
}
/// A model option and the per-image price.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StudioImageModel {
    /// The option for this record.
    pub option: Option<GenerationModel>,
    /// The credits per image for this record.
    pub credits_per_image: f64,
}
impl Default for StudioImageModel {
    fn default() -> Self {
        Self {
            option: Default::default(),
            credits_per_image: 1.0,
        }
    }
}
impl StudioImageModel {
    setters!(option: Option<GenerationModel>, credits_per_image: f64);
}
/// A run or edit and its result images.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StudioImageGroup {
    /// Stable identifier.
    pub id: String,
    /// The project id for this record.
    pub project_id: String,
    /// The prompt for this record.
    pub prompt: String,
    /// The images for this record.
    pub images: Vec<GeneratedImage>,
    /// The parent id for this record.
    pub parent_id: Option<String>,
    /// The action for this record.
    pub action: StudioImageAction,
}
impl Default for StudioImageGroup {
    fn default() -> Self {
        Self {
            id: Default::default(),
            project_id: Default::default(),
            prompt: Default::default(),
            images: Default::default(),
            parent_id: Default::default(),
            action: Default::default(),
        }
    }
}
impl StudioImageGroup {
    setters!(id: String, project_id: String, prompt: String, images: Vec<GeneratedImage>, parent_id: Option<String>, action: StudioImageAction);
}
/// The fixture plan offered when a request exceeds the credit balance.
#[derive(Clone)]
#[non_exhaustive]
pub struct StudioImageUpgrade {
    /// The plan for this record.
    pub plan: LimitPlan,
    /// The credits for this record.
    pub credits: f64,
}
impl Default for StudioImageUpgrade {
    fn default() -> Self {
        Self {
            plan: Default::default(),
            credits: 30.0,
        }
    }
}
impl StudioImageUpgrade {
    setters!(plan: LimitPlan, credits: f64);
}
/// A complete image-generation or inpaint request.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StudioImageRequest {
    /// Stable identifier.
    pub id: String,
    /// The project id for this record.
    pub project_id: String,
    /// The prompt for this record.
    pub prompt: String,
    /// The settings for this record.
    pub settings: GenerationSettingsValue,
    /// The styles for this record.
    pub styles: Vec<String>,
    /// The reference for this record.
    pub reference: Option<GeneratedImage>,
    /// The mask for this record.
    pub mask: Option<ChatcnMaskSelection>,
    /// The action for this record.
    pub action: StudioImageAction,
    /// The cost for this record.
    pub cost: f64,
}
impl Default for StudioImageRequest {
    fn default() -> Self {
        Self {
            id: Default::default(),
            project_id: Default::default(),
            prompt: Default::default(),
            settings: Default::default(),
            styles: Default::default(),
            reference: Default::default(),
            mask: Default::default(),
            action: Default::default(),
            cost: Default::default(),
        }
    }
}
impl StudioImageRequest {
    setters!(id: String, project_id: String, prompt: String, settings: GenerationSettingsValue, styles: Vec<String>, reference: Option<GeneratedImage>, mask: Option<ChatcnMaskSelection>, action: StudioImageAction, cost: f64);
}
#[derive(Clone, Debug, PartialEq)]
struct ImageRun {
    req: StudioImageRequest,
    status: GenerationStatus,
    progress: f32,
    images: Vec<GeneratedImage>,
    error: Option<String>,
}

/// Inputs for [`image_studio_app`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ImageStudioAppProps {
    /// The projects for this configuration.
    pub projects: Vec<TemplateProject>,
    /// The collections for this configuration.
    pub collections: Vec<StudioImageCollection>,
    /// The groups for this configuration.
    pub groups: Vec<StudioImageGroup>,
    /// The models for this configuration.
    pub models: Vec<StudioImageModel>,
    /// The styles for this configuration.
    pub styles: Vec<StylePreset>,
    /// The pool for this configuration.
    pub pool: Vec<GeneratedImage>,
    /// The credits for this configuration.
    pub credits: f64,
    /// The spend for this configuration.
    pub spend: Vec<CreditSpend>,
    /// The upgrade for this configuration.
    pub upgrade: Option<StudioImageUpgrade>,
    /// The packs for this configuration.
    pub packs: Vec<CreditPack>,
    /// The account for this configuration.
    pub account: TemplateAccount,
    /// Initial params when uncontrolled.
    pub default_params: GenerationSettingsValue,
    /// Initial prompt when uncontrolled.
    pub default_prompt: String,
    /// The inpaint cost for this configuration.
    pub inpaint_cost: f64,
    /// The now for this configuration.
    pub now: Option<u64>,
    /// The layout for this configuration.
    pub layout: TemplateLayout,
    /// Callback invoked for generate.
    pub on_generate: Option<gui::Callback<StudioImageRequest, Result<Vec<GeneratedImage>, String>>>,
    /// Callback invoked for download.
    pub on_download: Option<gui::Callback<GeneratedImage>>,
    /// Callback invoked for save.
    pub on_save: Option<gui::Callback<(String, String, bool)>>,
}
impl Default for ImageStudioAppProps {
    fn default() -> Self {
        Self {
            projects: Default::default(),
            collections: Default::default(),
            groups: Default::default(),
            models: Default::default(),
            styles: Default::default(),
            pool: Default::default(),
            credits: 20.0,
            spend: Default::default(),
            upgrade: Default::default(),
            packs: Default::default(),
            account: Default::default(),
            default_params: GenerationSettingsValue {
                count: 4,
                aspect_ratio: "3:2".into(),
                ..Default::default()
            },
            default_prompt: Default::default(),
            inpaint_cost: 4.0,
            now: Default::default(),
            layout: Default::default(),
            on_generate: Default::default(),
            on_download: Default::default(),
            on_save: Default::default(),
        }
    }
}
impl ImageStudioAppProps {
    setters!(projects: Vec<TemplateProject>, collections: Vec<StudioImageCollection>, groups: Vec<StudioImageGroup>, models: Vec<StudioImageModel>, styles: Vec<StylePreset>, pool: Vec<GeneratedImage>, credits: f64, spend: Vec<CreditSpend>, upgrade: Option<StudioImageUpgrade>, packs: Vec<CreditPack>, account: TemplateAccount, default_params: GenerationSettingsValue, default_prompt: String, inpaint_cost: f64, now: Option<u64>, layout: TemplateLayout, on_generate: Option<gui::Callback<StudioImageRequest,Result<Vec<GeneratedImage>,String>>>);
    /// Set the handler.
    #[must_use]
    pub fn on_download(mut self, handler: impl Fn(GeneratedImage) + 'static) -> Self {
        self.on_download = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_save(mut self, handler: impl Fn((String, String, bool)) + 'static) -> Self {
        self.on_save = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the image studio app.
pub fn image_studio_app<M>(props: impl IntoValue<ImageStudioAppProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let source = Source::new(props);

        let c = crate::use_chatcn();
        let ledger = Ledger::new(source.now(|p| p.credits), source.now(|p| p.spend.clone()));
        let project_id = Signal::new(None::<String>);
        let collection = Signal::new(None::<String>);
        let prompt = Signal::new(source.now(|p| p.default_prompt.clone()));
        let field = TextField::new(prompt.get_untracked());
        let focus = field.focus;
        let params = Signal::new(source.now(|p| p.default_params.clone()));
        let styles = Signal::new(Vec::<String>::new());
        let reference = Signal::new(None::<GeneratedImage>);
        let active = Signal::new(None::<ImageRun>);
        let history = Signal::new(Vec::<StudioImageGroup>::new());
        let saved_edits = Signal::new(std::collections::BTreeMap::<(String, String), bool>::new());
        let viewer = Signal::new(None::<String>);
        let editing = Signal::new(false);
        let settings_open = Signal::new(false);
        let buying = Signal::new(false);
        let upgraded = Signal::new(false);
        let notice = Signal::new(String::new());
        let serial = Signal::new(0_u64);
        let timer = Timer::scoped();
        let projects = Computed::new(move || source.read(|p| p.projects.clone()));
        let project = Computed::new(move || projects.with(|p| choice(p, project_id.get().as_deref(), |r| &r.id)));
        let collections = Computed::new(move || source.read(|p| p.collections.clone()));
        let groups = Computed::new(move || {
            source.read(|p| {
                let mut v = history.get();
                v.extend(p.groups.clone());
                v
            })
        });
        let image = Computed::new(move || {
            viewer.with(|id| {
                groups.with(|v| {
                    v.iter()
                        .flat_map(|g| g.images.iter())
                        .find(|r| id.as_ref() == Some(&r.id))
                        .cloned()
                })
            })
        });
        let visible = Computed::new(move || {
            groups.with(|v| {
                collection.with(|collection| {
                    let project = project.with(|p| p.id.clone());
                    v.iter()
                        .filter(|r| collection.is_some() || r.project_id.is_empty() || r.project_id == project)
                        .filter_map(|r| {
                            let mut group = r.clone();
                            if let Some(id) = collection {
                                let original = collections.with(|v| {
                                    v.iter()
                                        .find(|r| &r.id == id)
                                        .map(|r| r.image_ids.clone())
                                        .unwrap_or_default()
                                });
                                group.images.retain(|im| {
                                    saved_edits
                                        .with(|v| v.get(&(id.clone(), im.id.clone())).copied())
                                        .unwrap_or_else(|| original.contains(&im.id))
                                });
                            }
                            (!group.images.is_empty()).then_some(group)
                        })
                        .collect::<Vec<_>>()
                })
            })
        });
        let working = move || {
            active.with(|r| {
                r.as_ref()
                    .is_some_and(|r| matches!(r.status, GenerationStatus::Queued | GenerationStatus::Generating))
            })
        };
        let displayed_cost = move || source.read(|p| price(p, &params.get(), StudioImageAction::Generate));
        let guard = OnePress::new(move || active.with(|r| r.as_ref().map(|r| r.status)));
        let start = {
            let timer = timer.clone();
            move |request: StudioImageRequest| {
                if gui::untrack(working) {
                    return;
                }
                let mut req = request;
                req.prompt = req.prompt.trim().to_owned();
                if req.prompt.is_empty() {
                    return;
                }
                let id = serial.get_untracked();
                let name = (1..=groups.with_untracked(Vec::len).saturating_add(1))
                    .map(|i| format!("image-run-{}", id.saturating_add(u64::try_from(i).unwrap_or(u64::MAX))))
                    .find(|id| !groups.with_untracked(|g| g.iter().any(|g| &g.id == id)));
                let Some(name) = name else {
                    return;
                };
                req.id = name;
                serial.set(id.saturating_add(1));
                req.cost = source.now(|p| price(p, &req.settings, req.action));
                if !ledger.charge(&req.id, "Image generation", req.cost) {
                    active.set(Some(ImageRun {
                        req,
                        status: GenerationStatus::Blocked,
                        progress: 0.0,
                        images: Vec::new(),
                        error: None,
                    }));
                    notice.set("This run costs more than the available credits".into());
                    return;
                }
                active.set(Some(ImageRun {
                    req,
                    status: GenerationStatus::Queued,
                    progress: 0.0,
                    images: Vec::new(),
                    error: None,
                }));
                notice.set("Image run queued".into());
                image_tick(source, ledger, history, active, notice, timer.clone());
            }
        };
        let start = std::rc::Rc::new(start);
        let request =
            move |action, im: Option<GeneratedImage>, mask: Option<ChatcnMaskSelection>, text: Option<String>| {
                StudioImageRequest::default()
                    .project_id(project.with_untracked(|p| p.id.clone()))
                    .prompt(text.unwrap_or_else(|| prompt.get_untracked()))
                    .settings(params.get_untracked())
                    .styles(styles.get_untracked())
                    .reference(im.or_else(|| reference.get_untracked()))
                    .mask(mask)
                    .action(action)
            };
        let send = {
            let start = start.clone();
            move || {
                if field.edit.with_untracked(|e| e.preedit().is_some()) {
                    return;
                }
                guard.run(|| start(request(StudioImageAction::Generate, None, None, None)));
            }
        };
        let send = std::rc::Rc::new(send);
        let stop = {
            let timer = timer.clone();
            move || {
                if !gui::untrack(working) {
                    return;
                }
                timer.stop();
                if let Some(mut run) = active.get_untracked() {
                    ledger.credit(&run.req.id, "Canceled image refund", run.req.cost);
                    run.status = GenerationStatus::Failed;
                    run.error = Some("Generation canceled. Credits returned.".into());
                    active.set(Some(run));
                    notice.set("Generation stopped".into());
                }
            }
        };
        let save = move |im: GeneratedImage| {
            let Some(coll) = collection
                .get_untracked()
                .or_else(|| collections.with_untracked(|c| c.first().map(|c| c.id.clone())))
            else {
                notice.set("Create a collection before saving images".into());
                return;
            };
            let key = (coll.clone(), im.id.clone());
            let current = saved_edits.with_untracked(|v| v.get(&key).copied()).unwrap_or_else(|| {
                collections.with_untracked(|v| v.iter().any(|v| v.id == coll && v.image_ids.contains(&im.id)))
            });
            saved_edits.update(|v| {
                v.insert(key, !current);
            });
            if let Some(f) = source.now(|p| p.on_save.clone()) {
                f.call((coll, im.id, !current));
            }
            notice.set(if current {
                "Image removed from collection".into()
            } else {
                "Image saved to collection".into()
            });
        };
        let side = rail(
            "image-studio-rail",
            || "Image studio".into(),
            move || project.with(|p| p.name.clone()),
            move || source.read(|p| p.account.clone()),
        )
        .child(heading(2, || "Projects".into()))
        .child(windowed(
            35.0,
            174.0,
            projects,
            |p| p.id.clone(),
            move |p| {
                selected(
                    button_label(
                        "image-studio-project",
                        move || p.with(|p| p.name.clone()),
                        move || {
                            project_id.set(Some(p.with_untracked(|p| p.id.clone())));
                            collection.set(None);
                            viewer.set(None);
                        },
                    ),
                    move || p.with(|p| project.with(|v| p.id == v.id) && collection.with(Option::is_none)),
                )
            },
        ))
        .child(heading(2, || "Collections".into()))
        .child(windowed(
            35.0,
            158.0,
            collections,
            |r| r.id.clone(),
            move |r| {
                selected(
                    button_label(
                        "image-studio-collection",
                        move || r.with(|r| r.name.clone()),
                        move || {
                            collection.set(Some(r.with_untracked(|r| r.id.clone())));
                            viewer.set(None);
                        },
                    ),
                    move || collection.with(|c| r.with(|r| c.as_ref() == Some(&r.id))),
                )
            },
        ));
        let body = pane("image-studio-app")
            .on_window_key({
                let stop = stop.clone();
                let start = start.clone();
                move |e| {
                    if e.is(NamedKey::Escape) && viewer.with_untracked(Option::is_some) {
                        viewer.set(None);
                        editing.set(false);
                        return true;
                    }
                    if e.is(NamedKey::Escape) && gui::untrack(working) {
                        stop();
                        return true;
                    }
                    if e.modifiers.alt && matches!(e.key,gui::Key::Character(ref s) if s.eq_ignore_ascii_case("r")) {
                        if let Some(run) = active.get_untracked() {
                            start(run.req);
                        }
                        return true;
                    }
                    false
                }
            })
            .child(heading(1, move || {
                collection
                    .with(|id| {
                        collections.with(|r| r.iter().find(|r| id.as_ref() == Some(&r.id)).map(|r| r.name.clone()))
                    })
                    .unwrap_or_else(|| "Imagine".into())
            }))
            .child(credit_controls(ledger, "credits", buying, move || {
                source.read(|p| p.packs.clone())
            }))
            .child(status(move || notice.get()))
            .child(
                shadcn::textarea()
                    .field(field)
                    .model(prompt)
                    .named("image-studio-prompt")
                    .placeholder("Describe what to imagine")
                    .map({
                        let send = send.clone();
                        move |i| {
                            let send = send.clone();
                            i.aria_label("Image prompt").on_key_down(move |e| {
                                if entered(e, field) {
                                    send();
                                    true
                                } else {
                                    false
                                }
                            })
                        }
                    }),
            )
            .child(
                row(6.0)
                    .child(
                        button_label(
                            "image-studio-generate",
                            move || {
                                if working() {
                                    "Stop".into()
                                } else {
                                    format!("Generate · {} credits", displayed_cost())
                                }
                            },
                            {
                                let send = send.clone();
                                let stop = stop.clone();
                                move || {
                                    if gui::untrack(working) {
                                        stop();
                                    } else {
                                        send();
                                    }
                                }
                            },
                        )
                        .disabled(move || !working() && prompt.with(|p| p.trim().is_empty())),
                    )
                    .child(action("image-studio-settings", "Model and style", move || {
                        settings_open.set(!settings_open.get_untracked())
                    }))
                    .child(show(
                        move || reference.with(Option::is_some),
                        move || {
                            action("image-studio-clear-reference", "Remove reference", move || {
                                reference.set(None)
                            })
                        },
                    )),
            )
            .child(show(
                move || settings_open.get(),
                move || {
                    let mut controls = GenerationSettingsProps::default()
                        .models(move || source.read(|p| p.models.iter().filter_map(|m| m.option.clone()).collect()))
                        .generating(working);
                    controls.value = gui::Bind::from(params);
                    let mut style = StylePickerProps::default().styles(move || source.read(|p| p.styles.clone()));
                    style.value = gui::Bind::from(styles);
                    col(8.0).child(generation_settings(controls)).child(style_picker(style))
                },
            ))
            .child(show(
                move || active.with(|p| p.as_ref().is_some_and(|p| p.status == GenerationStatus::Blocked)),
                {
                    let start = start.clone();
                    move || {
                        let start = start.clone();
                        limit_paywall(
                            LimitPaywallProps::default()
                                .locked(true)
                                .title("This run needs more credits")
                                .description(move || {
                                    active.with(|r| {
                                        r.as_ref().map_or_else(String::new, |r| {
                                            format!(
                                                "Need {:.0} more credits to run this prompt.",
                                                (r.req.cost - ledger.balance.get()).max(0.0)
                                            )
                                        })
                                    })
                                })
                                .plan(move || source.read(|p| p.upgrade.as_ref().map(|u| u.plan.clone())))
                                .on_upgrade(move || {
                                    if !upgraded.get_untracked()
                                        && let Some(p) = source.now(|p| p.upgrade.clone())
                                    {
                                        upgraded.set(true);
                                        ledger.credit("image-upgrade", "Plan upgrade", p.credits);
                                        if let Some(run) = active.get_untracked() {
                                            start(run.req);
                                        }
                                    } else {
                                        buying.set(true);
                                    }
                                }),
                        )
                    }
                },
            ))
            .child(show(
                move || active.with(|p| p.as_ref().is_some_and(|p| p.status != GenerationStatus::Blocked)),
                {
                    let start = start.clone();
                    move || {
                        let retry = start.clone();
                        let cancel = stop.clone();
                        col(5.0).aria_busy(working).child(image_generation(
                            ImageGenerationProps::default()
                                .prompt(move || {
                                    active.with(|r| r.as_ref().map(|r| r.req.prompt.clone()).unwrap_or_default())
                                })
                                .status(move || active.with(|r| r.as_ref().map(|r| r.status).unwrap_or_default()))
                                .progress(move || active.with(|r| r.as_ref().map(|r| r.progress)))
                                .count(move || active.with(|r| r.as_ref().map(|r| usize::from(r.req.settings.count))))
                                .images(move || {
                                    active.with(|r| r.as_ref().map(|r| r.images.clone()).unwrap_or_default())
                                })
                                .error_text(move || {
                                    active.with(|r| r.as_ref().and_then(|r| r.error.clone()).unwrap_or_default())
                                })
                                .on_cancel(cancel)
                                .on_retry(move || {
                                    if let Some(run) = active.get_untracked() {
                                        retry(run.req);
                                    }
                                })
                                .on_use_as_reference(move |(im, _)| {
                                    reference.set(Some(im));
                                    field.focus.focus();
                                })
                                .on_download(move |(im, _)| {
                                    if let Some(f) = source.now(|p| p.on_download.clone()) {
                                        f.call(im);
                                    }
                                }),
                        ))
                    }
                },
            ))
            .child(heading(2, move || {
                collection
                    .with(|id| {
                        collections.with(|r| r.iter().find(|r| id.as_ref() == Some(&r.id)).map(|r| r.name.clone()))
                    })
                    .unwrap_or_else(|| "Generation history".into())
            }))
            .child(show(
                move || visible.with(Vec::is_empty),
                move || status(|| "No images in this view yet".into()),
            ))
            .child(windowed(
                98.0,
                380.0,
                visible,
                |r| r.id.clone(),
                move |r| {
                    let images = Computed::new(move || r.with(|r| r.images.clone()));
                    col(5.0)
                        .child(heading(2, move || r.with(|r| r.prompt.clone())))
                        .child(windowed(
                            37.0,
                            155.0,
                            images,
                            |im| im.id.clone(),
                            move |im| {
                                row(5.0)
                                    .child(button_label(
                                        "image-studio-open-image",
                                        move || {
                                            im.with(|i| {
                                                if i.alt.is_empty() {
                                                    "Open image".into()
                                                } else {
                                                    i.alt.clone()
                                                }
                                            })
                                        },
                                        move || {
                                            viewer.set(Some(im.with_untracked(|i| i.id.clone())));
                                            editing.set(false);
                                        },
                                    ))
                                    .child(action("image-studio-save-image", "Save image", move || {
                                        save(im.get_untracked())
                                    }))
                            },
                        ))
                },
            ))
            .child(show(move || image.with(Option::is_some), {
                let start = start.clone();
                move || {
                    let start = start.clone();
                    let edit_start = start.clone();
                    let take_action = move |action| {
                        if let Some(im) = image.get_untracked() {
                            start(request(action, Some(im), None, None));
                            viewer.set(None);
                        }
                    };
                    let take_action = std::rc::Rc::new(take_action);
                    crate::primitives::dialog::dialog(
                        crate::primitives::dialog::DialogSize::Xl,
                        "Image review",
                        move |p| {
                            p.child(
                                col(8.0)
                                    .child(image_generation(
                                        ImageGenerationProps::default()
                                            .status(GenerationStatus::Done)
                                            .images(move || image.get().into_iter().collect())
                                            .show_prompt(false),
                                    ))
                                    .child(
                                        row(5.0)
                                            .child(action("image-studio-vary", "Vary", {
                                                let run = take_action.clone();
                                                move || run(StudioImageAction::Vary)
                                            }))
                                            .child(action("image-studio-upscale", "Upscale", {
                                                let run = take_action.clone();
                                                move || run(StudioImageAction::Upscale)
                                            }))
                                            .child(action("image-studio-remix", "Remix prompt", move || {
                                                if let Some(text) = viewer.with_untracked(|id| {
                                                    groups.with_untracked(|v| {
                                                        v.iter()
                                                            .find(|g| {
                                                                g.images.iter().any(|i| id.as_ref() == Some(&i.id))
                                                            })
                                                            .map(|g| g.prompt.clone())
                                                    })
                                                }) {
                                                    prompt.set(text);
                                                    viewer.set(None);
                                                    field.focus.focus();
                                                }
                                            }))
                                            .child(action("image-studio-reference", "Use as reference", move || {
                                                reference.set(image.get_untracked());
                                                viewer.set(None);
                                                field.focus.focus();
                                            }))
                                            .child(action("image-studio-inpaint", "Edit with brush", move || {
                                                editing.set(!editing.get_untracked())
                                            }))
                                            .child(
                                                action("image-studio-download", "Download", move || {
                                                    if let Some(im) = image.get_untracked()
                                                        && let Some(f) = source.now(|p| p.on_download.clone())
                                                    {
                                                        f.call(im);
                                                    }
                                                })
                                                .disabled(move || source.read(|p| p.on_download.is_none())),
                                            ),
                                    )
                                    .child(show(
                                        move || editing.get(),
                                        move || {
                                            let start_inner = edit_start.clone();
                                            image_edit_region(
                                                ImageEditRegionProps::default()
                                                    .src(move || {
                                                        image.with(|im| im.as_ref().and_then(|im| im.src.clone()))
                                                    })
                                                    .alt(move || {
                                                        image.with(|v| {
                                                            v.as_ref().map(|v| v.alt.clone()).unwrap_or_default()
                                                        })
                                                    })
                                                    .default_mode(ImageEditMode::Brush)
                                                    .submit_label(move || {
                                                        format!("Apply · {} credits", source.read(|p| p.inpaint_cost))
                                                    })
                                                    .on_submit(move |edit| {
                                                        if let Some(im) = image.get_untracked() {
                                                            let next = request(
                                                                StudioImageAction::Inpaint,
                                                                Some(im),
                                                                Some(edit.selection),
                                                                Some(edit.prompt),
                                                            );
                                                            start_inner(next);
                                                            viewer.set(None);
                                                        }
                                                    }),
                                            )
                                        },
                                    ))
                                    .child(quiet(c, move || {
                                        let id = viewer.get();
                                        groups.with(|v| {
                                            v.iter()
                                                .filter(|g| g.parent_id.as_ref() == id.as_ref() && id.is_some())
                                                .map(|g| format!("{:?}", g.action))
                                                .collect::<Vec<_>>()
                                                .join(" · ")
                                        })
                                    }))
                                    .child(action("image-studio-close-viewer", "Close image", move || {
                                        viewer.set(None);
                                        editing.set(false);
                                    })),
                            )
                        },
                    )
                    .default_open(true)
                    .on_open_change(move |open| {
                        if !open {
                            viewer.set(None);
                            editing.set(false);
                        }
                    })
                }
            }));
        shell(
            move || source.read(|p| p.layout),
            focus,
            side,
            body,
            None,
            &[
                ("Generate image", "Enter", "Composer"),
                ("Repeat last request", "Alt+R", "Composer"),
                ("Stop generation or close image", "Escape", "Studio"),
            ],
        )
    })
    .into_element()
}

fn price(source: &ImageStudioAppProps, value: &GenerationSettingsValue, action: StudioImageAction) -> f64 {
    let each = source
        .models
        .iter()
        .find(|m| m.option.as_ref().is_some_and(|m| m.id == value.model))
        .or_else(|| source.models.first())
        .map_or(1.0, |m| m.credits_per_image);
    match action {
        StudioImageAction::Generate => each * f64::from(value.count.clamp(1, 8)),
        StudioImageAction::Inpaint => source.inpaint_cost,
        _ => each,
    }
}
fn image_tick(
    source: Source<ImageStudioAppProps>,
    ledger: Ledger,
    history: Signal<Vec<StudioImageGroup>>,
    active: Signal<Option<ImageRun>>,
    notice: Signal<String>,
    timer: Timer,
) {
    let next = timer.clone();
    timer.start(std::time::Duration::from_millis(115), move || {
        let Some(mut run) = active
            .get_untracked()
            .filter(|r| matches!(r.status, GenerationStatus::Queued | GenerationStatus::Generating))
        else {
            return;
        };
        run.status = GenerationStatus::Generating;
        run.progress = (run.progress + 20.0).min(100.0);
        if run.progress < 100.0 {
            active.set(Some(run));
            image_tick(source, ledger, history, active, notice, next.clone());
            return;
        }
        let answer = source
            .now(|p| p.on_generate.as_ref().and_then(|f| f.call(run.req.clone())))
            .unwrap_or_else(|| {
                let count = if run.req.action == StudioImageAction::Generate {
                    usize::from(run.req.settings.count.clamp(1, 8))
                } else {
                    1
                };
                Ok(source.now(|p| p.pool.iter().cycle().take(count).cloned().collect()))
            });
        if !active.with_untracked(|current| {
            current.as_ref().is_some_and(|current| {
                current.req.id == run.req.id
                    && matches!(current.status, GenerationStatus::Queued | GenerationStatus::Generating)
            })
        }) {
            return;
        }
        match answer {
            Ok(images) if !images.is_empty() => {
                let id = run.req.id.clone();
                let images = images
                    .into_iter()
                    .enumerate()
                    .map(|(n, mut im)| {
                        im.id = format!("{id}:{n}");
                        im
                    })
                    .collect::<Vec<_>>();
                history.update(|v| {
                    v.insert(
                        0,
                        StudioImageGroup::default()
                            .id(id)
                            .project_id(run.req.project_id.clone())
                            .prompt(run.req.prompt.clone())
                            .images(images.clone())
                            .action(run.req.action)
                            .parent_id(run.req.reference.as_ref().map(|v| v.id.clone())),
                    )
                });
                run.images = images;
                run.status = GenerationStatus::Done;
                notice.set("Images ready".into());
            }
            other => {
                run.error = Some(other.err().unwrap_or_else(|| "No images were returned".into()));
                run.status = GenerationStatus::Failed;
                ledger.credit(&run.req.id, "Failed image refund", run.req.cost);
                notice.set("Image run failed. Credits returned.".into());
            }
        }
        active.set(Some(run));
    });
}
