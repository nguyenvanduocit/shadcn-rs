//! Knowledge-base.
use super::parts::{action, card, col, fraction, heading, meter, progress, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::Role;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// Where a file stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KnowledgeFileStatus {
    /// Waiting to be indexed.
    #[default]
    Queued,
    /// Being indexed.
    Indexing,
    /// Indexed and searchable.
    Ready,
    /// Indexing failed.
    Failed,
}
/// One file in the knowledge base.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct KnowledgeFile {
    /// Its stable id.
    pub id: String,
    /// Its file name.
    pub name: String,
    /// Where it stands.
    pub status: KnowledgeFileStatus,
    /// Its size in bytes.
    pub size: Option<u64>,
    /// How far indexing got, 0 to 1.
    pub progress: Option<f64>,
    /// How many tokens it holds, once indexed.
    pub tokens: Option<u64>,
    /// What went wrong, when it failed.
    pub error: Option<String>,
    /// A quiet line under its name.
    pub detail: Option<String>,
}

impl KnowledgeFile {
    setters!(id: String, name: String, status: KnowledgeFileStatus, size: Option<u64>, progress: Option<f64>, tokens: Option<u64>, error: Option<String>, detail: Option<String>);
}

/// A native picker or drop result supplied by the host.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct KnowledgeUpload {
    /// The file's path as the host names it.
    pub path: String,
    /// Its size in bytes.
    pub size: u64,
}

impl KnowledgeUpload {
    /// A file the host grants access to, with its byte count.
    #[must_use]
    pub fn new(path: impl Into<String>, size: u64) -> Self {
        Self {
            path: path.into(),
            size,
        }
    }
}

/// Reply to an Add files request. The host can use the same reply for a drop it owns.
pub type KnowledgePickReply = gui::Callback<Vec<KnowledgeUpload>>;

/// Options and live data for knowledge-base.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct KnowledgeBaseProps {
    /// The files.
    pub files: Vec<KnowledgeFile>,
    /// The file extensions it takes (`.pdf`); empty takes any.
    pub accept: Vec<String>,
    /// The largest file it takes, in bytes.
    pub max_size: Option<u64>,
    /// How many tokens the base holds at most.
    pub capacity: Option<u64>,
    /// Its heading.
    pub title: String,
    /// The line under its heading.
    pub description: String,
    /// What files it takes, under the add button.
    pub hint: String,
    /// Called with the paths of files that passed the checks.
    pub on_add: Option<gui::Callback<Vec<String>>>,
    /// Ask the host for files; it answers through the reply.
    pub on_pick: Option<gui::Callback<KnowledgePickReply>>,
    /// Called with the id of a file to remove.
    pub on_remove: Option<gui::Callback<String>>,
    /// Called with the id of a failed file to index again.
    pub on_retry: Option<gui::Callback<String>>,
}
impl Default for KnowledgeBaseProps {
    fn default() -> Self {
        Self {
            files: Default::default(),
            accept: Default::default(),
            max_size: Default::default(),
            capacity: Default::default(),
            title: "Project knowledge".into(),
            description: Default::default(),
            hint: Default::default(),
            on_add: Default::default(),
            on_pick: Default::default(),
            on_remove: Default::default(),
            on_retry: Default::default(),
        }
    }
}
impl KnowledgeBaseProps {
    setters!(files: Vec<KnowledgeFile>, accept: Vec<String>, max_size: Option<u64>, capacity: Option<u64>, title: String, description: String, hint: String);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_add(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_add = Some(gui::Callback::new(f));
        self
    }
    /// Ask the host to pick files and report their metadata.
    #[must_use]
    pub fn on_pick(mut self, f: impl Fn(KnowledgePickReply) + 'static) -> Self {
        self.on_pick = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
}
/// Build the knowledge-base.
pub fn knowledge_base<M>(props: impl IntoValue<KnowledgeBaseProps, M>) -> Element {
    let props: Value<KnowledgeBaseProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let files = Computed::new(move || data.with(|p| p.files.clone()));
        let feedback = gui::Signal::new(String::new());
        let scope = gui::Scope::new();
        let request = gui::Signal::new(0_u64);
        let waiting = gui::Signal::new(false);
        card("knowledge-base")
            .child(heading(move || data.with(|p| p.title.clone())))
            .child(quiet(c, move || data.with(|p| p.description.clone())))
            .child(quiet(c, move || data.with(|p| p.hint.clone())))
            .child(
                col(4.0)
                    .role(Role::Status)
                    .child(quiet(c, move || {
                        files.with(|f| {
                            format!(
                                "{} files · {} indexing",
                                f.len(),
                                f.iter().filter(|f| f.status == KnowledgeFileStatus::Indexing).count()
                            )
                        })
                    }))
                    .child(quiet(c, move || feedback.get())),
            )
            .child(show(
                move || data.with(|p| p.on_add.is_some() && p.on_pick.is_some()),
                move || {
                    action("knowledge-base-add", "Add files", move || {
                        if waiting.get_untracked() {
                            return;
                        }
                        let Some(pick) = latest.now(|p| p.on_pick.clone()) else {
                            return;
                        };
                        let id = request.get_untracked().saturating_add(1);
                        request.set(id);
                        waiting.set(true);
                        let reply = scope.run(|| {
                            gui::Callback::new(move |chosen: Vec<KnowledgeUpload>| {
                                if !request.is_alive() || request.get_untracked() != id || !waiting.get_untracked() {
                                    return;
                                }
                                waiting.set(false);
                                let mut accepted = Vec::new();
                                let mut refused = Vec::new();
                                latest.now(|p| {
                                    for file in chosen {
                                        let extension_ok = p.accept.is_empty()
                                            || std::path::Path::new(&file.path)
                                                .extension()
                                                .and_then(|ext| ext.to_str())
                                                .is_some_and(|ext| {
                                                    p.accept.iter().any(|accepted| {
                                                        accepted.trim_start_matches('.').eq_ignore_ascii_case(ext)
                                                    })
                                                });
                                        if extension_ok && p.max_size.is_none_or(|max| file.size <= max) {
                                            accepted.push(file.path);
                                        } else {
                                            refused.push(file.path);
                                        }
                                    }
                                });
                                feedback.set(if refused.is_empty() {
                                    String::new()
                                } else {
                                    format!("Files refused: {}", refused.join(", "))
                                });
                                if !accepted.is_empty()
                                    && let Some(add) = latest.now(|p| p.on_add.clone())
                                {
                                    add.call(accepted);
                                }
                            })
                        });
                        pick.call(reply);
                    })
                    .disabled(move || waiting.get())
                },
            ))
            .child(show(
                move || data.with(|p| p.capacity.is_some()),
                move || {
                    meter(
                        || "Token capacity".into(),
                        move || {
                            data.with(|p| {
                                let tokens = files.with(|f| {
                                    f.iter()
                                        .filter(|f| f.status == KnowledgeFileStatus::Ready)
                                        .filter_map(|f| f.tokens)
                                        .fold(0, u64::saturating_add)
                                });
                                fraction(
                                    crate::observability::parts::fd64(tokens),
                                    crate::observability::parts::fd64(p.capacity.unwrap_or_default()),
                                )
                            })
                        },
                    )
                },
            ))
            .child(show(
                move || files.with(Vec::is_empty),
                move || quiet(c, || "No files yet".into()),
            ))
            .child(windowed(
                65.0,
                360.0,
                files,
                |f| f.id.clone(),
                move |f| {
                    col(4.0)
                        .child(heading(move || f.with(|f| f.name.clone())))
                        .child(quiet(c, move || {
                            f.with(|f| match f.status {
                                KnowledgeFileStatus::Queued => "Queued".into(),
                                KnowledgeFileStatus::Indexing => "Indexing".into(),
                                KnowledgeFileStatus::Ready => f
                                    .tokens
                                    .map_or_else(|| "Ready".into(), |n| format!("Ready · {n} tokens")),
                                KnowledgeFileStatus::Failed => f
                                    .error
                                    .as_ref()
                                    .map_or_else(|| "Indexing failed".into(), |s| format!("Indexing failed · {s}")),
                            })
                        }))
                        .child(quiet(c, move || {
                            f.with(|f| {
                                f.detail
                                    .clone()
                                    .or_else(|| f.size.map(|n| format!("{n} bytes")))
                                    .unwrap_or_default()
                            })
                        }))
                        .child(show(
                            move || f.with(|f| f.status == KnowledgeFileStatus::Indexing),
                            move || progress(move || f.with(|f| f.name.clone()), move || f.with(|f| f.progress)),
                        ))
                        .child(
                            row(6.0)
                                .child(show(
                                    move || {
                                        f.with(|f| f.status == KnowledgeFileStatus::Failed)
                                            && data.with(|p| p.on_retry.is_some())
                                    },
                                    move || {
                                        action("knowledge-base-retry", "Retry", move || {
                                            if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                                cb.call(f.with_untracked(|f| f.id.clone()));
                                            }
                                        })
                                    },
                                ))
                                .child(show(
                                    move || data.with(|p| p.on_remove.is_some()),
                                    move || {
                                        action("knowledge-base-remove", "Remove", move || {
                                            if let Some(cb) = latest.now(|p| p.on_remove.clone()) {
                                                cb.call(f.with_untracked(|f| f.id.clone()));
                                            }
                                        })
                                    },
                                )),
                        )
                },
            ))
    })
    .into_element()
}
