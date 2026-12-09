//! Turn a supplied image into editable prompt candidates.

use super::preference_pair::PreferenceHotkeys;
use super::studio_parts::{action, button, card, character, col, heading, picture, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, FocusHandle, Key, NamedKey, Role, Signal, TextField, text, text_bound};

/// An image supplied by the host picker, drop target or clipboard.
#[derive(Clone, Debug, PartialEq)]
pub struct DescribeImageSource {
    /// Image bytes decoded for display.
    pub image: Option<gui::ImageSource>,
    /// Alternative description.
    pub alt: String,
    /// File name.
    pub name: String,
    /// MIME type.
    pub media_type: String,
    /// Original byte size.
    pub size: u64,
}
/// An inference request with a stale-answer guard.
#[derive(Clone, Debug)]
pub struct DescribeImageRequest {
    /// Source image.
    pub source: DescribeImageSource,
    /// Expected number of prompts.
    pub count: usize,
    answer: Callback<Result<Vec<String>, String>>,
}
impl DescribeImageRequest {
    /// Deliver the result on the UI thread.
    pub fn finish(&self, result: Result<Vec<String>, String>) {
        self.answer.call(result);
    }
}
/// Candidate generation state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DescribeImageStatus {
    /// Waiting for a source.
    #[default]
    Idle,
    /// Inference in progress.
    Describing,
    /// Candidates available.
    Ready,
    /// Source or inference failed.
    Error,
}
#[derive(Clone, Default, PartialEq)]
struct DescribeAnswer {
    prompts: Vec<String>,
    error: Option<String>,
}
/// Configuration for describe image.
#[non_exhaustive]
#[derive(Clone)]
pub struct DescribeImageProps {
    /// Image to describe.
    pub image: Bind<Option<DescribeImageSource>>,
    /// Request candidate prompts.
    pub on_describe: Option<Callback<DescribeImageRequest>>,
    /// Open the host's picker or paste flow.
    pub on_pick_image: Option<Callback<()>>,
    /// Candidate prompts supplied by the app.
    pub prompts: Value<Option<Vec<String>>>,
    /// External state override.
    pub status: Value<Option<DescribeImageStatus>>,
    /// External failure explanation.
    pub error: Value<String>,
    /// Use a candidate in the composer.
    pub on_use: Option<Callback<(String, usize)>>,
    /// Commit a candidate edit.
    pub on_prompt_edit: Option<Callback<(String, usize)>>,
    /// Expected number of candidates.
    pub count: Value<usize>,
    /// Accepted media types.
    pub accept: Value<Vec<String>>,
    /// Maximum image file bytes.
    pub max_size: Value<u64>,
    /// Shortcut scope.
    pub hotkeys: Value<PreferenceHotkeys>,
    /// Disable actions.
    pub disabled: Value<bool>,
}

impl Default for DescribeImageProps {
    fn default() -> Self {
        Self {
            image: Bind::default_value(None),
            on_describe: None,
            on_pick_image: None,
            prompts: Value::Fixed(None),
            status: Value::Fixed(None),
            error: Value::Fixed(String::new()),
            on_use: None,
            on_prompt_edit: None,
            count: Value::Fixed(4),
            accept: Value::Fixed(["image/png", "image/jpeg", "image/webp"].map(str::to_owned).to_vec()),
            max_size: Value::Fixed(20_000_000),
            hotkeys: Value::Fixed(PreferenceHotkeys::Scoped),
            disabled: Value::Fixed(false),
        }
    }
}

impl DescribeImageProps {
    reactive!(prompts: Option<Vec<String>>, status: Option<DescribeImageStatus>, error: String, count: usize, accept: Vec<String>, max_size: u64, hotkeys: PreferenceHotkeys, disabled: bool);
    handler!(on_describe: DescribeImageRequest, on_pick_image: (), on_use: (String, usize), on_prompt_edit: (String, usize));
    binding!(
        image,
        Option<DescribeImageSource>,
        image_model,
        default_image,
        on_image_change
    );
}

/// Turn a supplied image into editable prompt candidates.
pub fn describe_image(props: DescribeImageProps) -> Element {
    component(move || {
        let image = use_model(props.image);
        let disabled = props.disabled.clone();
        let again_disabled = props.disabled.clone();
        let keyboard_disabled = disabled.clone();
        let epoch = Signal::new(0_u64);
        let local = Signal::new(DescribeAnswer::default());
        let busy = Signal::new(false);
        let describe = props.on_describe;
        let accept = props.accept;
        let max_size = props.max_size;
        let request = Callback::new(move |source: Option<DescribeImageSource>| {
            let generation = epoch.get_untracked().saturating_add(1);
            epoch.set(generation);
            local.set(DescribeAnswer::default());
            busy.set(false);
            let Some(source) = source else {
                return;
            };
            if source.size > read(&max_size) || !read(&accept).iter().any(|kind| kind == &source.media_type) {
                local.set(DescribeAnswer {
                    prompts: Vec::new(),
                    error: Some("Choose a supported image within the size limit.".into()),
                });
                return;
            }
            if let Some(f) = &describe {
                busy.set(true);
                f.call(DescribeImageRequest {
                    source,
                    count: read(&props.count),
                    answer: Callback::new(move |result| {
                        if epoch.is_alive() && epoch.get_untracked() == generation && busy.get_untracked() {
                            busy.set(false);
                            local.set(match result {
                                Ok(prompts) => DescribeAnswer { prompts, error: None },
                                Err(error) => DescribeAnswer {
                                    prompts: Vec::new(),
                                    error: Some(error),
                                },
                            });
                        }
                    }),
                });
            }
        });
        let changed = request.clone();
        let begin = request.clone();
        let _image = gui::watch(
            move || image.get().flatten(),
            move |src, _| {
                changed.call(src.clone());
            },
        );
        gui::on_mounted(move || {
            begin.call(image.get_untracked().flatten());
        });
        let prompts = props.prompts;
        let candidates = Computed::new(move || read(&prompts).unwrap_or_else(|| local.with(|r| r.prompts.clone())));
        let status = Computed::new(move || {
            read(&props.status).unwrap_or_else(|| {
                if busy.get() {
                    DescribeImageStatus::Describing
                } else if local.with(|r| r.error.is_some()) {
                    DescribeImageStatus::Error
                } else if candidates.with(Vec::is_empty) {
                    DescribeImageStatus::Idle
                } else {
                    DescribeImageStatus::Ready
                }
            })
        });
        let pick = props.on_pick_image;
        let pick_key = pick.clone();
        let hotkeys = props.hotkeys;
        let global = hotkeys.clone();
        let active = Signal::new(None::<usize>);
        let focus_request = move |e: &gui::KeyEvent| {
            if read(&keyboard_disabled) || e.repeat {
                return false;
            }
            if e.modifiers.primary() && character(e, "v") {
                if let Some(f) = &pick_key {
                    f.call(());
                    return true;
                }
            }
            let number = match &e.key {
                Key::Character(key) => key.parse::<usize>().ok(),
                _ => None,
            };
            if let Some(index) = number
                .and_then(|n| n.checked_sub(1))
                .filter(|i| *i < candidates.with(Vec::len))
            {
                active.set(Some(index));
                true
            } else {
                false
            }
        };
        let global_key = focus_request.clone();
        let editing = Signal::new(None::<(usize, String, u64)>);
        let draft = TextField::new("");
        card()
            .named("describe-image")
            .focusable()
            .on_key_down(move |e| {
                read(&hotkeys) == PreferenceHotkeys::Scoped && editing.get_untracked().is_none() && focus_request(e)
            })
            .on_window_key(move |e| {
                read(&global) == PreferenceHotkeys::Global && editing.get_untracked().is_none() && global_key(e)
            })
            .child(heading("Describe image"))
            .child(show(
                move || image.get().flatten().is_none(),
                move || {
                    let pick = pick.clone();
                    let disabled = disabled.clone();
                    action("describe-image-pick", "Choose an image", move || {
                        if let Some(f) = &pick {
                            f.call(());
                        }
                    })
                    .disabled(move || read(&disabled))
                },
            ))
            .child(show(
                move || image.get().flatten().is_some(),
                move || {
                    let request = request.clone();
                    let locked = again_disabled.clone();
                    col(6.0)
                        .child(picture(
                            move || image.get().flatten().and_then(|i| i.image),
                            move || image.get().flatten().map(|i| i.alt).unwrap_or_default(),
                            150.0,
                        ))
                        .child(
                            action("describe-image-again", "Describe again", move || {
                                request.call(image.get_untracked().flatten());
                            })
                            .disabled(move || read(&locked) || status.get() == DescribeImageStatus::Describing),
                        )
                },
            ))
            .child(show(
                move || status.get() == DescribeImageStatus::Describing,
                || text("Describing image…").role(Role::Status),
            ))
            .child(show(
                move || status.get() == DescribeImageStatus::Error,
                move || {
                    let error = props.error.clone();
                    text_bound(move || local.with(|r| r.error.clone()).unwrap_or_else(|| read(&error)))
                        .role(Role::Alert)
                },
            ))
            .child(
                col(6.0)
                    .aria_busy(move || status.get() == DescribeImageStatus::Describing)
                    .child(each(
                        move || candidates.get().into_iter().enumerate().collect(),
                        |(i, _)| *i,
                        move |item| {
                            let n = item.key();
                            let use_prompt = props.on_use.clone();
                            let used = use_prompt.clone();
                            let edit = props.on_prompt_edit.clone();
                            let locked = props.disabled.clone();
                            let name = FocusHandle::new();
                            let _focus = gui::watch(
                                move || active.get() == Some(n),
                                move |on, _| {
                                    if *on {
                                        name.focus();
                                    }
                                },
                            );
                            let start = move || {
                                let text = gui::untrack(|| item.with_item(|(_, s)| s.clone()));
                                draft.set_text(text.clone());
                                editing.set(Some((n, text, epoch.get_untracked())));
                                draft.focus.focus();
                            };
                            let copy = crate::hooks::use_copy();
                            col(4.0)
                                .child(show(
                                    move || editing.with(|s| !s.as_ref().is_some_and(|(i, _, _)| *i == n)),
                                    move || {
                                        let run = used.clone();
                                        let click = use_prompt.clone();
                                        let locked = locked.clone();
                                        row(4.0)
                                            .child(
                                                button("describe-image-candidate", move || {
                                                    item.with_item(|(_, s)| s.clone())
                                                })
                                                .flex_grow(1.0)
                                                .track_focus(name)
                                                .disabled(move || read(&locked))
                                                .on_click(move |_| {
                                                    if let Some(f) = &click {
                                                        f.call((item.with_item(|(_, s)| s.clone()), n));
                                                    }
                                                })
                                                .on_key_down(
                                                    move |e| {
                                                        if character(e, "e") {
                                                            start();
                                                            true
                                                        } else if e.key == Key::Named(NamedKey::Enter) {
                                                            if let Some(f) = &run {
                                                                f.call((item.with_item(|(_, s)| s.clone()), n));
                                                            }
                                                            true
                                                        } else {
                                                            false
                                                        }
                                                    },
                                                ),
                                            )
                                            .child(action("describe-image-edit", "Edit", start))
                                            .child(action("describe-image-copy", "Copy", move || {
                                                copy.copy(item.with_item(|(_, s)| s.clone()))
                                            }))
                                    },
                                ))
                                .child(show(
                                    move || editing.with(|s| s.as_ref().is_some_and(|(i, _, _)| *i == n)),
                                    move || {
                                        let edit = edit.clone();
                                        col(0.0).child(
                                            shadcn::textarea().field(draft).named("describe-image-edit-field").map(
                                                move |el| {
                                                    let edit = edit.clone();
                                                    el.on_key_down(move |e| {
                                                        if e.key == Key::Named(NamedKey::Escape) {
                                                            editing.set(None);
                                                            name.focus();
                                                            return true;
                                                        }
                                                        if e.key != Key::Named(NamedKey::Enter)
                                                            || e.modifiers.shift
                                                            || draft.edit.with_untracked(|e| e.preedit().is_some())
                                                        {
                                                            return false;
                                                        }
                                                        let original = item.with_item(|(_, s)| s.clone());
                                                        if editing.with_untracked(|v| {
                                                            v.as_ref().is_some_and(|(_, s, version)| {
                                                                s == &original && *version == epoch.get_untracked()
                                                            })
                                                        }) {
                                                            let words = draft.text();
                                                            local.update(|answer| {
                                                                if let Some(p) = answer.prompts.get_mut(n) {
                                                                    p.clone_from(&words);
                                                                }
                                                            });
                                                            if let Some(f) = &edit {
                                                                f.call((words, n));
                                                            }
                                                        }
                                                        editing.set(None);
                                                        name.focus();
                                                        true
                                                    })
                                                },
                                            ),
                                        )
                                    },
                                ))
                        },
                    )),
            )
    })
    .into_element()
}
