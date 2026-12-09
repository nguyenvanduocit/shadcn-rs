//! Every version of a generated app on one rail: a thumbnail, the prompt that made it, what changed and whether it
//! built. Preview any version, restore it (it asks first), or compare two with a wipe and the prompts in between.

use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::list::{ListState, virtual_each};
use gui::prelude::*;
use gui::style::Origin;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Calc, Callback, Computed, Div, DragPhase, Element, Interaction, NamedKey, Role, Signal, Toggled, ValueRange,
    div, text, text_bound,
};
use shadcn::ShimmerExt;

use super::glyphs;
use super::parts::{Latest, announcer, col, glyph, row, text_button};
use crate::computer_use::Screen;
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// Whether a version built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VersionStatus {
    /// Built and viewable.
    #[default]
    Ready,
    /// Still building.
    Building,
    /// The build failed.
    Failed,
}

/// What a version changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct VersionChanges {
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
    /// Files touched.
    pub files: u32,
}

/// One version of the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppVersion {
    /// Stable id.
    pub id: String,
    /// Its number (`v6`).
    pub number: u32,
    /// The prompt that made it.
    pub prompt: String,
    /// When, milliseconds since the Unix epoch.
    pub created_at: i64,
    /// Whether it built.
    pub status: VersionStatus,
    /// What it changed, in words.
    pub summary: Option<String>,
    /// Why it failed.
    pub error: Option<String>,
    /// Lines and files it changed.
    pub changes: Option<VersionChanges>,
    /// Its thumbnail: the page drawn at full width and scaled down.
    pub thumbnail: Option<Screen>,
    /// The version it restored, if it is a restore.
    pub restored_from: Option<u32>,
    /// It is the published one.
    pub published: bool,
}

impl AppVersion {
    /// Version `number` (`id`) made by `prompt` at `created_at`.
    #[must_use]
    pub fn new(id: impl Into<String>, number: u32, prompt: impl Into<String>, created_at: i64) -> Self {
        Self {
            id: id.into(),
            number,
            prompt: prompt.into(),
            created_at,
            ..Self::default()
        }
    }
}

/// `then` as time before `now` (both milliseconds): `now`, `14 min ago`, `2 h ago`, `3 d ago`.
#[must_use]
pub fn time_ago(now: i64, then: i64) -> String {
    let min = now.saturating_sub(then).max(0) / 60_000;
    match min {
        0 => "now".to_owned(),
        m if m < 60 => format!("{m} min ago"),
        m if m < 60 * 24 => format!("{} h ago", m / 60),
        m => format!("{} d ago", m / (60 * 24)),
    }
}

/// The timeline's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VersionTimelineProps {
    /// The versions, newest first.
    pub versions: Vec<AppVersion>,
    /// The version the app is on.
    pub current_id: Option<String>,
    /// The version being restored.
    pub restoring_id: Option<String>,
    /// The list is on its way.
    pub loading: bool,
    /// The list could not be read.
    pub error: Option<String>,
    /// What an empty history says.
    pub empty_state: String,
    /// The time ages are told against, milliseconds; the wall clock when none.
    pub now: Option<i64>,
    /// The width a thumbnail draws its page at before scaling. Default 1280.
    pub thumbnail_width: f32,
    /// The list's height at most before it scrolls; only the rows in view (and their thumbnails) are built.
    /// Default 480; `None` shows every row.
    pub max_height: Option<f32>,
    /// Hears Restore, once confirmed.
    pub on_restore: Option<Callback<String>>,
    /// Hears Retry.
    pub on_retry: Option<Callback<()>>,
}

impl Default for VersionTimelineProps {
    fn default() -> Self {
        Self {
            versions: Vec::new(),
            current_id: None,
            restoring_id: None,
            loading: false,
            error: None,
            empty_state: "No versions yet. Each prompt you send makes one.".to_owned(),
            now: None,
            thumbnail_width: 1280.0,
            max_height: Some(480.0),
            on_restore: None,
            on_retry: None,
        }
    }
}

impl VersionTimelineProps {
    setters!(
        versions: Vec<AppVersion>,
        current_id: Option<String>,
        restoring_id: Option<String>,
        loading: bool,
        error: Option<String>,
        empty_state: String,
        now: Option<i64>,
        thumbnail_width: f32,
        max_height: Option<f32>
    );

    /// Hear Restore.
    #[must_use]
    pub fn on_restore(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_restore = Some(Callback::new(f));
        self
    }

    /// Hear Retry.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// A builder for the timeline.
#[must_use]
pub struct VersionTimeline {
    props: Value<VersionTimelineProps>,
    value: Bind<Option<String>>,
    compare: Bind<Option<(String, String)>>,
}

/// The version timeline.
pub fn version_timeline<M>(props: impl IntoValue<VersionTimelineProps, M>) -> VersionTimeline {
    VersionTimeline {
        props: props.into_value(),
        value: Bind::default().with_default(None),
        compare: Bind::default().with_default(None),
    }
}

impl VersionTimeline {
    bind_setters!(value: Option<String>, value_model, value, default_value, on_value_change);
    bind_setters!(compare: Option<(String, String)>, compare_model, compare, default_compare, on_compare_change);
}

/// A page drawn at `full` wide and scaled to `width`, clipped to `height`; hidden from the reader.
pub(crate) fn scaled_screen(screen: &Screen, full: f32, width: impl Fn() -> f32 + Copy + 'static, height: f32) -> Div {
    let s = move || if full > 0.0 { width() / full } else { 1.0 };
    div()
        .aria_hidden(true)
        .inert(true)
        .position(Position::Relative)
        .width(width)
        .height(height)
        .overflow(Overflow::Hidden)
        .child(
            div()
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(full)
                .origin(Origin::At([Calc::px(0.0), Calc::px(0.0)]))
                .scale(s)
                .child(screen.render()),
        )
}

/// A version row's height before it is measured: the thumbnail, its padding and the gap.
const ROW_ESTIMATE: f32 = 84.0;

/// What the rows read and write, `Copy`.
#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<VersionTimelineProps>,
    latest: Latest<VersionTimelineProps>,
    value: gui::component::once::UseModel<Option<String>>,
    compare: gui::component::once::UseModel<Option<(String, String)>>,
    comparing: Signal<bool>,
    picks: Signal<Vec<String>>,
    confirming: Signal<Option<String>>,
    asked: Signal<Vec<String>>,
    said: Signal<Option<String>>,
    /// The time ages are told against: the `now` prop, else the wall clock, moved on each minute.
    now: Computed<i64>,
    /// The windowed rows: only those in view build their thumbnails.
    list: ListState,
}

impl Cx {
    fn version(self, id: &str) -> Option<AppVersion> {
        self.data.with(|p| p.versions.iter().find(|v| v.id == id).cloned())
    }

    fn pick(self, id: &str) {
        if !self.comparing.get_untracked() {
            self.value.set(Some(id.to_owned()));
            let n = gui::untrack(|| self.version(id)).map_or(0, |v| v.number);
            self.said.set(Some(format!("Showing v{n}")));
            return;
        }
        let mut p = self.picks.get_untracked();
        if p.iter().any(|x| x == id) {
            p.retain(|x| x != id);
        } else {
            p.push(id.to_owned());
        }
        if p.len() >= 2 {
            let (a, b) = (
                p.first().cloned().unwrap_or_default(),
                p.get(1).cloned().unwrap_or_default(),
            );
            let na = gui::untrack(|| self.version(&a)).map_or(0, |v| v.number);
            let nb = gui::untrack(|| self.version(&b)).map_or(0, |v| v.number);
            let pair = if na <= nb { (a, b) } else { (b, a) };
            self.compare.set(Some(pair));
            self.said
                .set(Some(format!("Comparing v{} with v{}", na.min(nb), na.max(nb))));
            p.clear();
        }
        self.picks.set(p);
    }

    fn restore(self, id: &str) {
        self.confirming.set(None);
        if self.asked.with_untracked(|a| a.iter().any(|x| x == id)) {
            return;
        }
        let (current, restoring, ok) = self.latest.now(|p| {
            (
                p.current_id.clone(),
                p.restoring_id.clone(),
                p.versions
                    .iter()
                    .any(|v| v.id == id && v.status == VersionStatus::Ready),
            )
        });
        if !ok || current.as_deref() == Some(id) || restoring.is_some() {
            return;
        }
        self.asked.update(|a| a.push(id.to_owned()));
        if let Some(cb) = self.latest.now(|p| p.on_restore.clone()) {
            cb.call(id.to_owned());
        }
    }
}

impl IntoElement for VersionTimeline {
    fn into_element(self) -> Element {
        let Self { props, value, compare } = self;
        component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || read(&props));
            let compare = use_model(compare);
            let wall_ms = || {
                gui::clock::wall_time()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
            };
            // Without a `now` prop, one owned timer moves the clock on at each minute's turn (and only then: a
            // steady list redraws nothing in between).
            let wall = Signal::new(wall_ms());
            let _tick = gui::Effect::new(move || {
                if data.with(|p| p.now.is_none()) {
                    let at = wall.get();
                    let left = 60_000_i64.saturating_sub(at.rem_euclid(60_000)).max(1);
                    let _timer = gui::clock::after(
                        std::time::Duration::from_millis(u64::try_from(left).unwrap_or(60_000)),
                        move || wall.set(wall_ms()),
                    );
                }
            });
            let now = Computed::new(move || data.with(|p| p.now).unwrap_or_else(|| wall.get()));
            let cx = Cx {
                c,
                data,
                latest,
                value: use_model(value),
                compare,
                comparing: Signal::new(gui::untrack(|| compare.get_untracked().flatten().is_some())),
                picks: Signal::new(Vec::new()),
                confirming: Signal::new(None),
                asked: Signal::new(Vec::new()),
                said: Signal::new(None),
                now,
                list: ListState::new(ROW_ESTIMATE),
            };
            // A pair the app sets turns compare mode on, whenever it comes.
            let _compared = gui::watch(
                move || compare.get().flatten().is_some(),
                move |on: &bool, _| {
                    if *on {
                        cx.comparing.set(true);
                    }
                },
            );
            // A restore is reported once until the app answers: the restoring or current version changes.
            let _answered = gui::watch(
                move || data.with(|p| (p.restoring_id.clone(), p.current_id.clone())),
                move |_: &(Option<String>, Option<String>), _| cx.asked.set(Vec::new()),
            );
            let state = Computed::new(move || {
                if data.with(|p| p.loading) {
                    0_u8
                } else if data.with(|p| p.error.is_some()) {
                    1
                } else if data.with(|p| p.versions.is_empty()) {
                    2
                } else {
                    3
                }
            });
            let toggle_compare = move || {
                let on = !cx.comparing.get_untracked();
                cx.comparing.set(on);
                cx.picks.set(Vec::new());
                if !on {
                    cx.compare.set(None);
                }
                cx.said.set(Some(
                    if on {
                        "Pick two versions to compare"
                    } else {
                        "Compare off"
                    }
                    .to_owned(),
                ));
            };
            col(0.0)
                .named("version-timeline")
                .min_width(0.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .text_size(13.0)
                .overflow(Overflow::Hidden)
                .child(
                    row(8.0)
                        .height(44.0)
                        .padding_x(12.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(glyph(glyphs::history(), 14.0).text_color(move || c.get().fg_muted))
                        .child(text("Versions").font_weight(600))
                        .child(
                            text_bound(move || data.with(|p| p.versions.len().to_string()))
                                .text_size(11.0)
                                .text_color(move || c.get().fg_subtle)
                                .flex_grow(1.0),
                        )
                        .child(
                            text_button(
                                c,
                                "version-timeline-compare",
                                || "Compare".to_owned(),
                                Some(glyphs::columns()),
                                false,
                                toggle_compare,
                            )
                            .aria_pressed(move || {
                                Some(if cx.comparing.get() {
                                    Toggled::True
                                } else {
                                    Toggled::False
                                })
                            })
                            .unavailable(move || data.with(|p| p.versions.len() < 2)),
                        ),
                )
                .child(show(
                    move || cx.comparing.get() && cx.compare.get().flatten().is_none(),
                    move || {
                        text_bound(move || match cx.picks.with(Vec::len) {
                            0 => "Pick two versions to compare.".to_owned(),
                            _ => "Pick one more version.".to_owned(),
                        })
                        .named("version-timeline-compare-hint")
                        .padding_x(12.0)
                        .padding_y(8.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(move || cx.compare.get().flatten().is_some(), move || wipe(cx)))
                .child(dynamic_view(
                    move || state.get(),
                    move |s: &u8| match s {
                        0 => col(8.0)
                            .named("version-timeline-loading")
                            .role(Role::Status)
                            .aria_label("Loading versions")
                            .padding(12.0)
                            .children((0..3).map(|_| shadcn::skeleton().height(56.0))),
                        1 => row(8.0)
                            .named("version-timeline-error")
                            .role(Role::Alert)
                            .padding(12.0)
                            .text_size(12.0)
                            .text_color(move || c.get().status.red.fg)
                            .child(glyph(gui::Icon::CircleAlert, 13.0))
                            .child(
                                text_bound(move || data.with(|p| p.error.clone()).unwrap_or_default()).flex_grow(1.0),
                            )
                            .child(text_button(
                                c,
                                "version-timeline-retry",
                                || "Retry".to_owned(),
                                None,
                                false,
                                move || {
                                    if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                        cb.call(());
                                    }
                                },
                            )),
                        2 => div()
                            .named("version-timeline-empty")
                            .padding(16.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(text_bound(move || data.with(|p| p.empty_state.clone()))),
                        _ => {
                            // Sized by its rows up to the max height; only the rows in view are built.
                            cx.list
                                .fit_rows(Some(gui::untrack(|| data.with(|p| p.max_height)).unwrap_or(f32::MAX)));
                            col(0.0)
                                .named("version-timeline-list")
                                .aria_label("Versions")
                                .padding_y(4.0)
                                .child(virtual_each(
                                    &cx.list,
                                    move || data.with(|p| u64::try_from(p.versions.len()).unwrap_or(u64::MAX)),
                                    move |i| {
                                        data.with(|p| {
                                            usize::try_from(i)
                                                .ok()
                                                .and_then(|i| p.versions.get(i))
                                                .map_or(0, |v| gui::key_of(&v.id))
                                        })
                                    },
                                    move |row| {
                                        // A row's key is its version's id, fixed for its life.
                                        let at = usize::try_from(row.index_untracked()).unwrap_or(usize::MAX);
                                        let id =
                                            gui::untrack(|| data.with(|p| p.versions.get(at).map(|v| v.id.clone())));
                                        version_row(cx, id.unwrap_or_default())
                                    },
                                ))
                        }
                    },
                ))
                .child(announcer("version-timeline-live", move || cx.said.get()))
        })
        .into_element()
    }
}

fn version_row(cx: Cx, id: String) -> Div {
    let c = cx.c;
    let me = {
        let id = id.clone();
        Computed::new(move || cx.version(&id).unwrap_or_default())
    };
    let flags = {
        let id = id.clone();
        Computed::new(move || {
            let current = cx.data.with(|p| p.current_id.as_deref() == Some(id.as_str()));
            let viewing = cx.value.get().flatten().as_deref() == Some(id.as_str());
            let picked = cx.picks.with(|p| p.contains(&id))
                || cx.compare.get().flatten().is_some_and(|(a, b)| a == id || b == id);
            let restoring = cx.data.with(|p| p.restoring_id.as_deref() == Some(id.as_str()));
            (current, viewing, picked, restoring)
        })
    };
    let i = Interaction::new();
    let id_pick = id.clone();
    let id_confirm = id;
    let words = move || {
        let v = me.get();
        let (current, _, _, restoring) = flags.get();
        let mut s = format!("v{}, {}", v.number, v.prompt);
        match v.status {
            VersionStatus::Building => s.push_str(", building"),
            VersionStatus::Failed => s.push_str(", failed"),
            VersionStatus::Ready => {}
        }
        if current {
            s.push_str(", current");
        }
        if v.published {
            s.push_str(", live");
        }
        if restoring {
            s.push_str(", restoring");
        }
        s
    };
    col(6.0)
        .named("version-timeline-row")
        .role(Role::ListItem)
        .padding_x(8.0)
        .padding_y(4.0)
        .child(
            row(10.0)
                .named("version-timeline-version")
                .interaction(i)
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(words()))
                .aria_pressed(move || {
                    let (_, viewing, picked, _) = flags.get();
                    Some(if if cx.comparing.get() { picked } else { viewing } {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                })
                .align_items(Align::Start)
                .padding(8.0)
                .radius(move || c.get().radius.md)
                .cursor(Cursor::Pointer)
                .background(move || {
                    let (_, viewing, picked, _) = flags.get();
                    if viewing || picked {
                        Some(c.get().fill_active)
                    } else {
                        i.hovered().then(|| c.get().fill_hover)
                    }
                })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| cx.pick(&id_pick))
                .child(
                    div()
                        .aria_hidden(true)
                        .size(14.0)
                        .margin_top(18.0)
                        .flex_shrink(0.0)
                        .radius(7.0)
                        .border(1.5)
                        .border_color(move || match me.with(|v| v.status) {
                            VersionStatus::Failed => c.get().status.red.fg,
                            _ if flags.get().0 => c.get().fg,
                            _ => c.get().fg_subtle,
                        })
                        .background(move || flags.get().0.then(|| c.get().fg)),
                )
                .child(dynamic_view(
                    // Keyed by whether there is a thumbnail, never by which `Screen` (its identity is a pointer, so
                    // props that make screens afresh would rebuild the thumbnail on every read, and a cold rebuild
                    // would see another key). The screen is read as the branch is built.
                    move || me.with(|v| (v.status, v.thumbnail.is_some())),
                    move |&(st, has): &(VersionStatus, bool)| {
                        let thumb: Option<Screen> = if has {
                            gui::untrack(|| me.with(|v| v.thumbnail.clone()))
                        } else {
                            None
                        };
                        let (st, thumb) = (&st, &thumb);
                        let base = div()
                            .flex_shrink(0.0)
                            .width(88.0)
                            .height(52.0)
                            .radius(6.0)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .overflow(Overflow::Hidden)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .background(move || Some(c.get().inset))
                            .text_size(11.0)
                            .text_color(move || c.get().fg_muted);
                        match (st, thumb) {
                            (VersionStatus::Building, _) => base.child(text("Building").shimmer(motion::shimmer())),
                            (_, Some(s)) => {
                                let full = gui::untrack(|| cx.data.with(|p| p.thumbnail_width));
                                base.opacity(if *st == VersionStatus::Failed { 0.5 } else { 1.0 })
                                    .child(scaled_screen(s, full, || 88.0, 52.0))
                            }
                            (_, None) => base,
                        }
                    },
                ))
                .child(
                    col(3.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(
                            row(6.0)
                                .child(text_bound(move || format!("v{}", me.with(|v| v.number))).font_weight(600))
                                .child(show(
                                    move || flags.get().0,
                                    || text("Current").text_size(11.0).font_weight(600),
                                ))
                                .child(show(
                                    move || me.with(|v| v.published),
                                    move || {
                                        row(3.0)
                                            .text_size(11.0)
                                            .text_color(move || c.get().fg_muted)
                                            .child(glyph(gui::Icon::Globe, 11.0))
                                            .child(text("Live"))
                                    },
                                ))
                                .child(div().flex_grow(1.0))
                                .child(
                                    text_bound(move || time_ago(cx.now.get(), me.with(|v| v.created_at)))
                                        .text_size(11.0)
                                        .text_color(move || c.get().fg_subtle),
                                ),
                        )
                        .child(
                            text_bound(move || me.with(|v| v.prompt.clone()))
                                .line_clamp(2)
                                .text_size(12.0),
                        )
                        .child(show(
                            move || me.with(|v| v.status == VersionStatus::Failed && v.error.is_some()),
                            move || {
                                text_bound(move || me.with(|v| v.error.clone()).unwrap_or_default())
                                    .named("version-timeline-failed")
                                    .line_clamp(2)
                                    .font_family(move || c.mono())
                                    .text_size(11.0)
                                    .text_color(move || c.get().status.red.fg)
                            },
                        ))
                        .child(
                            row(6.0)
                                .text_size(11.0)
                                .text_color(move || c.get().fg_subtle)
                                .child(text_bound(move || {
                                    let v = me.get();
                                    match (v.restored_from, v.summary) {
                                        (Some(n), _) => format!("Restored from v{n}"),
                                        (None, Some(s)) => s,
                                        (None, None) => String::new(),
                                    }
                                }))
                                .child(show(
                                    move || me.with(|v| v.changes.is_some()),
                                    move || {
                                        let ch = move || me.with(|v| v.changes).unwrap_or_default();
                                        row(4.0)
                                            .font_family(move || c.mono())
                                            .child(
                                                text_bound(move || format!("+{}", ch().added))
                                                    .text_color(move || c.get().status.green.fg),
                                            )
                                            .child(
                                                text_bound(move || format!("−{}", ch().removed))
                                                    .text_color(move || c.get().status.red.fg),
                                            )
                                            .child(text_bound(move || match ch().files {
                                                1 => "1 file".to_owned(),
                                                n => format!("{n} files"),
                                            }))
                                    },
                                )),
                        ),
                ),
        )
        .child(show(
            move || {
                let (current, _, _, restoring) = flags.get();
                me.with(|v| v.status == VersionStatus::Ready) && !current && !cx.comparing.get() || restoring
            },
            move || {
                let id_confirm = id_confirm.clone();
                let id_ask = id_confirm.clone();
                dynamic_view(
                    {
                        let id = id_confirm;
                        move || {
                            if flags.get().3 {
                                2_u8
                            } else {
                                u8::from(cx.confirming.get().as_deref() == Some(id.as_str()))
                            }
                        }
                    },
                    move |s: &u8| match s {
                        2 => row(6.0)
                            .named("version-timeline-restoring")
                            .role(Role::Status)
                            .padding_left(32.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(shadcn::spinner())
                            .child(text("Restoring…")),
                        1 => {
                            let id_yes = id_ask.clone();
                            row(8.0)
                                .named("version-timeline-confirm")
                                .role(Role::Group)
                                .aria_label("Restore this version?")
                                .margin_left(32.0)
                                .padding(8.0)
                                .radius(move || c.get().radius.md)
                                .background(move || Some(c.get().inset))
                                .text_size(12.0)
                                .child(
                                    text_bound(move || {
                                        let cur = cx.data.with(|p| {
                                            p.current_id.clone().and_then(|cid| {
                                                p.versions.iter().find(|v| v.id == cid).map(|v| v.number)
                                            })
                                        });
                                        let keep = cur.map(|n| format!(" v{n} stays in history.")).unwrap_or_default();
                                        format!("Restore v{}?{keep}", me.with(|v| v.number))
                                    })
                                    .flex_grow(1.0),
                                )
                                .child(text_button(
                                    c,
                                    "version-timeline-cancel",
                                    || "Cancel".to_owned(),
                                    None,
                                    false,
                                    move || cx.confirming.set(None),
                                ))
                                .child(text_button(
                                    c,
                                    "version-timeline-restore-confirm",
                                    || "Restore".to_owned(),
                                    None,
                                    true,
                                    move || cx.restore(&id_yes),
                                ))
                        }
                        _ => {
                            let id_open = id_ask.clone();
                            row(0.0).padding_left(32.0).child(
                                text_button(
                                    c,
                                    "version-timeline-restore",
                                    || "Restore".to_owned(),
                                    Some(gui::Icon::RotateCcw),
                                    false,
                                    move || {
                                        cx.confirming.set(Some(id_open.clone()));
                                    },
                                )
                                .aria_label(move || Some(format!("Restore v{}", me.with(|v| v.number))))
                                .unavailable(move || cx.data.with(|p| p.restoring_id.is_some())),
                            )
                        }
                    },
                )
            },
        ))
}

/// Two versions under a wipe: the older shows left of the split. A slider moved by the pointer or the arrow keys
/// (2 %, Shift 10 %).
fn wipe(cx: Cx) -> Div {
    let c = cx.c;
    let split = Signal::new(50.0_f32);
    let width = Signal::new(0.0_f32);
    let pair = Computed::new(move || {
        cx.compare
            .get()
            .flatten()
            .map(|(a, b)| (cx.version(&a).unwrap_or_default(), cx.version(&b).unwrap_or_default()))
    });
    let between = Computed::new(move || {
        let Some((a, b)) = pair.get() else { return Vec::new() };
        cx.data.with(|p| {
            let mut v: Vec<(u32, String)> = p
                .versions
                .iter()
                .filter(|v| v.number > a.number && v.number <= b.number)
                .map(|v| (v.number, v.prompt.clone()))
                .collect();
            v.sort_by_key(|x| x.0);
            v
        })
    });
    let i = Interaction::new();
    let set = move |v: f32| split.set(v.clamp(0.0, 100.0));
    let full = gui::untrack(|| cx.data.with(|p| p.thumbnail_width));
    col(8.0)
        .named("version-timeline-compare-panel")
        .padding(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            row(6.0)
                .text_size(12.0)
                .child(
                    text_bound(move || {
                        pair.get()
                            .map(|(a, b)| format!("v{} → v{}", a.number, b.number))
                            .unwrap_or_default()
                    })
                    .font_weight(600),
                )
                .child(div().flex_grow(1.0))
                .child(text_button(
                    c,
                    "version-timeline-compare-close",
                    || "Done".to_owned(),
                    None,
                    false,
                    move || {
                        cx.compare.set(None);
                        cx.comparing.set(false);
                    },
                )),
        )
        .child(
            div()
                .named("version-timeline-wipe-stage")
                .position(Position::Relative)
                .height(150.0)
                .radius(6.0)
                .overflow(Overflow::Hidden)
                .border(1.0)
                .border_color(move || c.get().border)
                .on_measured(move |gui::Placed { bounds: b, .. }| {
                    if (width.get_untracked() - b.width).abs() > 0.5 {
                        width.set(b.width);
                    }
                })
                .child(dynamic_view(
                    move || pair.get().and_then(|(_, b)| b.thumbnail),
                    move |s: &Option<Screen>| match s {
                        Some(s) => scaled_screen(s, full, move || width.get(), 150.0)
                            .position(Position::Absolute)
                            .left(0.0)
                            .top(0.0),
                        None => div(),
                    },
                ))
                .child(
                    div()
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .width(move || width.get() * split.get() / 100.0)
                        .overflow(Overflow::Hidden)
                        .child(dynamic_view(
                            move || pair.get().and_then(|(a, _)| a.thumbnail),
                            move |s: &Option<Screen>| match s {
                                Some(s) => scaled_screen(s, full, move || width.get(), 150.0),
                                None => div(),
                            },
                        )),
                )
                .child(
                    div()
                        .named("version-timeline-wipe")
                        .interaction(i)
                        .role(Role::Slider)
                        .focusable()
                        .aria_label("Older version shown")
                        .aria_value_range(move || {
                            ValueRange::default()
                                .now(Some(f64::from(split.get())))
                                .min(0.0)
                                .max(100.0)
                                .text(Some(format!("{}% of the older version", split.get().round())))
                        })
                        .position(Position::Absolute)
                        .top(0.0)
                        .bottom(0.0)
                        .left(move || width.get() * split.get() / 100.0 - 8.0)
                        .width(16.0)
                        .cursor(Cursor::ResizeEastWest)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_key_down(move |ev| {
                            let step = if ev.modifiers.shift { 10.0 } else { 2.0 };
                            if ev.is(NamedKey::ArrowLeft) {
                                set(split.get_untracked() - step);
                            } else if ev.is(NamedKey::ArrowRight) {
                                set(split.get_untracked() + step);
                            } else if ev.is(NamedKey::Home) {
                                set(0.0);
                            } else if ev.is(NamedKey::End) {
                                set(100.0);
                            } else {
                                return false;
                            }
                            true
                        })
                        .on_drag(move |e| {
                            if e.phase == DragPhase::Move {
                                let stage = e.bounds.x + 8.0 - width.get_untracked() * split.get_untracked() / 100.0;
                                let w = width.get_untracked();
                                if w > 0.0 {
                                    set((e.x - stage) / w * 100.0);
                                }
                            }
                        })
                        .child(
                            div()
                                .position(Position::Absolute)
                                .left(7.0)
                                .top(0.0)
                                .bottom(0.0)
                                .width(2.0)
                                .background(move || Some(c.get().fg)),
                        ),
                ),
        )
        .child(col(4.0).named("version-timeline-between").text_size(12.0).child(each(
            move || between.get(),
            |x| x.0,
            move |item| {
                row(6.0)
                    .child(text_bound(move || format!("v{}", item.with_item(|x| x.0))).font_weight(600))
                    .child(
                        text_bound(move || item.with_item(|x| x.1.clone()))
                            .truncate(true)
                            .text_color(move || c.get().fg_muted),
                    )
            },
        )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_read_in_the_largest_whole_unit() {
        let now = 10_000_000_000;
        assert_eq!(time_ago(now, now - 30_000), "now");
        assert_eq!(time_ago(now, now - 14 * 60_000), "14 min ago");
        assert_eq!(time_ago(now, now - 3 * 3_600_000), "3 h ago");
        assert_eq!(time_ago(now, now - 2 * 86_400_000), "2 d ago");
        assert_eq!(time_ago(now, now + 60_000), "now", "a clock ahead reads as now");
    }
}
