//! Sandbox: the machine an agent works in. Its status, its uptime, CPU and memory as meters, the ports it opened
//! with links, a logs drawer (a headerless [`terminal`](crate::code::terminal), so ANSI from the boot script reads
//! as it did on the machine) and a files shortcut. Each of Start, Stop and Restart shows only when it applies.
//!
//! The status word is a polite live region, and Ready pairs its green dot with the word. The meters are `meter`
//! nodes with their values and read Not running instead of zero when there is nothing to measure. A failure is
//! an alert that says what went wrong. gui has no wall clock, so the uptime counts from `uptime_s` (how long it
//! had been up when these props were made) while the status stays Ready.

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Model, Role, ValueRange, div, icon, text, text_bound};

use crate::code::glyphs;
use crate::code::parts::{announcer, card, format_bytes, ghost, outline, pressed, share};
use crate::code::{TerminalProps, terminal};
use crate::hooks::use_elapsed;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a sandbox is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SandboxStatus {
    /// Booting.
    #[default]
    Starting,
    /// Up.
    Ready,
    /// Stopped.
    Stopped,
    /// It failed to start or crashed.
    Error,
}

impl SandboxStatus {
    /// Its word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Starting => "Starting",
            Self::Ready => "Ready",
            Self::Stopped => "Stopped",
            Self::Error => "Failed",
        }
    }
}

/// Whether a port is listening.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PortState {
    /// Listening.
    #[default]
    Open,
    /// Not yet.
    Opening,
    /// Closed.
    Closed,
}

/// A port the sandbox opened.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SandboxPort {
    /// Its number.
    pub port: u16,
    /// What listens on it (`next dev`).
    pub label: Option<String>,
    /// Its public address; the link shows when there is one and the port is open.
    pub url: Option<String>,
    /// Listening or not.
    pub state: PortState,
}

impl SandboxPort {
    setters!(port: u16, label: Option<String>, url: Option<String>, state: PortState);

    /// Port `port`, open.
    #[must_use]
    pub fn new(port: u16) -> Self {
        Self {
            port,
            ..Self::default()
        }
    }
}

/// What a sandbox shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SandboxProps {
    /// Its id, in mono.
    pub name: String,
    /// Where it is.
    pub status: SandboxStatus,
    /// Words that replace the status word (Installing dependencies).
    pub status_text: Option<String>,
    /// Runtime, region or image.
    pub meta: Option<String>,
    /// How long it had been up, in seconds, when these props were made.
    pub uptime_s: u64,
    /// CPU use, 0 to 1.
    pub cpu: Option<f32>,
    /// Memory used and the total, in bytes.
    pub memory: Option<(u64, u64)>,
    /// The ports it opened.
    pub ports: Vec<SandboxPort>,
    /// Raw output for the logs drawer.
    pub logs: String,
    /// How many files it holds, beside the Files shortcut.
    pub file_count: Option<usize>,
    /// What failed and how to fix it.
    pub error: Option<String>,
}

impl SandboxProps {
    setters!(
        name: String,
        status: SandboxStatus,
        status_text: Option<String>,
        meta: Option<String>,
        uptime_s: u64,
        cpu: Option<f32>,
        memory: Option<(u64, u64)>,
        ports: Vec<SandboxPort>,
        logs: String,
        file_count: Option<usize>,
        error: Option<String>,
    );

    /// Sandbox `name` in `status`.
    #[must_use]
    pub fn new(name: impl Into<String>, status: SandboxStatus) -> Self {
        Self {
            name: name.into(),
            status,
            ..Self::default()
        }
    }

    /// The status as the live region says it.
    #[must_use]
    pub fn said(&self) -> String {
        self.status_text
            .clone()
            .unwrap_or_else(|| self.status.word().to_owned())
    }
}

/// A sandbox being built.
#[must_use]
pub struct Sandbox {
    props: Value<SandboxProps>,
    logs_open: Bind<bool>,
    on_start: Option<Callback<()>>,
    on_stop: Option<Callback<()>>,
    on_restart: Option<Callback<()>>,
    on_open_files: Option<Callback<()>>,
    on_open_link: Option<Callback<String>>,
}

/// A sandbox showing `props` (a value, or a closure that reads its readings).
pub fn sandbox<M>(props: impl IntoValue<SandboxProps, M>) -> Sandbox {
    Sandbox {
        props: props.into_value(),
        logs_open: Bind::default_value(false),
        on_start: None,
        on_stop: None,
        on_restart: None,
        on_open_files: None,
        on_open_link: None,
    }
}

impl Sandbox {
    /// The logs drawer is the caller's, both ways.
    pub fn logs_open(mut self, model: impl Into<Model<bool>>) -> Self {
        self.logs_open = self.logs_open.with_model(model);
        self
    }

    /// The drawer starts open.
    pub fn default_logs_open(mut self, on: bool) -> Self {
        self.logs_open = self.logs_open.with_default(on);
        self
    }

    /// Hears the drawer open and close.
    pub fn on_logs_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.logs_open = self.logs_open.on_change(f);
        self
    }

    /// Shows Start while stopped or failed.
    pub fn on_start(mut self, f: impl Fn() + 'static) -> Self {
        self.on_start = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Stop while starting or ready.
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Restart while ready.
    pub fn on_restart(mut self, f: impl Fn() + 'static) -> Self {
        self.on_restart = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows the Files shortcut.
    pub fn on_open_files(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open_files = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears a port link pressed, with its address.
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(Callback::new(f));
        self
    }
}

/// An uptime as people read it: `42s`, `3m 05s`, `2h 14m`.
#[must_use]
pub fn format_uptime(s: u64) -> String {
    if s < 60 {
        format!("{s}s")
    } else if s < 3_600 {
        format!("{}m {:02}s", s / 60, s.checked_rem(60).unwrap_or(0))
    } else {
        format!("{}h {:02}m", s / 3_600, (s / 60).checked_rem(60).unwrap_or(0))
    }
}

/// The status mark: a green dot, a spinner, a hollow circle or a red cross.
fn mark(c: ChatcnHandle, status: impl Fn() -> SandboxStatus + 'static) -> Div {
    div()
        .named("sandbox-mark")
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .size(14.0)
        .flex_shrink(0.0)
        .child(dynamic_view(status, move |s| {
            let el = match s {
                SandboxStatus::Starting => shadcn::spinner().size(14.0).into_element(),
                SandboxStatus::Ready => div()
                    .size(8.0)
                    .radius(999.0)
                    .background(move || c.get().status.green.fg)
                    .into_element(),
                SandboxStatus::Stopped => icon(Icon::Circle)
                    .size(12.0)
                    .text_color(move || c.get().fg_subtle)
                    .into_element(),
                SandboxStatus::Error => icon(Icon::CircleX)
                    .size(14.0)
                    .text_color(move || c.get().status.red.fg)
                    .into_element(),
            };
            div().animation(motion::swap_in(0.9)).child(el)
        }))
}

/// A meter named `name`: its label, a 4 px track whose fill scales over 300 ms, and `reading` (or Not running).
fn meter(
    c: ChatcnHandle,
    name: &'static str,
    label: &'static str,
    share: impl Fn() -> Option<f32> + Copy + 'static,
    reading: impl Fn() -> String + Copy + 'static,
) -> Div {
    let words = move || {
        if share().is_some() {
            reading()
        } else {
            "Not running".to_owned()
        }
    };
    div()
        .named(name)
        .role(Role::Meter)
        .aria_label(label)
        .aria_value_range(move || {
            let now = share().map(|v| f64::from(v.clamp(0.0, 1.0)) * 100.0);
            ValueRange::default().min(0.0).max(100.0).now(now).text(Some(words()))
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(0.0)
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .gap(8.0)
                .text_size(12.0)
                .child(text(label).text_color(move || c.get().fg_muted))
                .child(
                    text_bound(words)
                        .named("sandbox-meter-reading")
                        .tabular_nums(true)
                        .font_family(move || c.mono())
                        .text_color(move || {
                            if share().is_some() {
                                c.get().fg
                            } else {
                                c.get().fg_subtle
                            }
                        }),
                ),
        )
        .child(
            div()
                .height(4.0)
                .radius(999.0)
                .background(move || c.get().fill)
                .overflow(Overflow::Hidden)
                .child(
                    div()
                        .height(4.0)
                        .width(move || pct(share().unwrap_or(0.0).clamp(0.0, 1.0) * 100.0))
                        .radius(999.0)
                        .transition(Properties::ALL)
                        .duration_ms(300.0)
                        .ease(motion::EASE_OUT)
                        .background(move || {
                            let t = c.get();
                            match share().unwrap_or(0.0) {
                                v if v >= 0.9 => t.status.red.fg,
                                v if v >= 0.7 => t.status.amber.fg,
                                _ => t.fg_muted,
                            }
                        }),
                ),
        )
}

impl IntoElement for Sandbox {
    fn into_element(self) -> Element {
        let Self {
            props,
            logs_open,
            on_start,
            on_stop,
            on_restart,
            on_open_files,
            on_open_link,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let status = Computed::new(move || data.with(|p| p.status));
            let open = once::use_model(logs_open);
            let up = use_elapsed(move || status.get() == SandboxStatus::Ready);
            let ready = move || status.get() == SandboxStatus::Ready;
            let cpu = move || data.with(|p| p.cpu).filter(|_| ready());
            let memory = move || data.with(|p| p.memory).filter(|_| ready());
            let actions = {
                let (start, stop, restart) = (on_start.clone(), on_stop.clone(), on_restart.clone());
                div()
                    .display(Display::Flex)
                    .gap(4.0)
                    .child(show(
                        move || ready() && restart.is_some(),
                        move || {
                            let f = on_restart.clone();
                            ghost("sandbox-restart")
                                .on_click(move |_| {
                                    if let Some(f) = &f {
                                        f.call(());
                                    }
                                })
                                .child(icon(Icon::RotateCw).size(14.0))
                                .child(text("Restart"))
                        },
                    ))
                    .child(show(
                        move || {
                            matches!(status.get(), SandboxStatus::Starting | SandboxStatus::Ready) && stop.is_some()
                        },
                        move || {
                            let f = on_stop.clone();
                            ghost("sandbox-stop")
                                .on_click(move |_| {
                                    if let Some(f) = &f {
                                        f.call(());
                                    }
                                })
                                .child(icon(Icon::Square).size(14.0))
                                .child(text("Stop"))
                        },
                    ))
                    .child(show(
                        move || {
                            matches!(status.get(), SandboxStatus::Stopped | SandboxStatus::Error) && start.is_some()
                        },
                        move || {
                            let f = on_start.clone();
                            let failed = move || status.get() == SandboxStatus::Error;
                            outline("sandbox-start")
                                .on_click(move |_| {
                                    if let Some(f) = &f {
                                        f.call(());
                                    }
                                })
                                .child(icon(glyphs::play()).size(14.0))
                                .child(text_bound(move || {
                                    if failed() { "Start again" } else { "Start" }.to_owned()
                                }))
                        },
                    ))
            };
            let link = on_open_link.clone();
            let port_row = move |row: Row<SandboxPort, u16>| {
                let link = link.clone();
                let p = move || row.with_item(Clone::clone);
                let live = move || row.with_item(|p| p.state == PortState::Open);
                div()
                    .named("sandbox-port")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .height(28.0)
                    .text_size(12.0)
                    .child(
                        div()
                            .aria_hidden(true)
                            .size(6.0)
                            .radius(999.0)
                            .flex_shrink(0.0)
                            .background(move || {
                                let t = c.get();
                                match row.with_item(|p| p.state) {
                                    PortState::Open => t.status.green.fg,
                                    PortState::Opening => t.status.amber.fg,
                                    PortState::Closed => t.fg_subtle,
                                }
                            }),
                    )
                    .child(
                        text_bound(move || format!(":{}", row.with_item(|p| p.port)))
                            .font_family(move || c.mono())
                            .tabular_nums(true),
                    )
                    .child(
                        text_bound(move || row.with_item(|p| p.label.clone().unwrap_or_default()))
                            .text_color(move || c.get().fg_muted)
                            .truncate(true)
                            .nowrap(true)
                            .min_width(0.0)
                            .flex_grow(1.0),
                    )
                    .child(show(
                        move || live() && row.with_item(|p| p.url.is_some()),
                        move || {
                            let link = link.clone();
                            ghost("sandbox-port-link")
                                .role(Role::Link)
                                .aria_label(move || Some(format!("Open port {} in a new tab", p().port)))
                                .on_click(move |_| {
                                    if let (Some(f), Some(url)) = (&link, p().url) {
                                        f.call(url);
                                    }
                                })
                                .child(text("Open"))
                                .child(icon(Icon::ArrowUpRight).size(12.0))
                        },
                    ))
            };
            let files = on_open_files.clone();
            card(c, "sandbox")
                .child(announcer("sandbox-status", move || data.with(SandboxProps::said)))
                .child(
                    div()
                        .named("sandbox-header")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .min_height(44.0)
                        .padding_x(12.0)
                        .child(
                            icon(glyphs::server())
                                .size(14.0)
                                .aria_hidden(true)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.name.clone()))
                                .named("sandbox-name")
                                .font_family(move || c.mono())
                                .text_size(13.0)
                                .font_weight(500)
                                .truncate(true)
                                .nowrap(true)
                                .min_width(0.0),
                        )
                        .child(show(
                            move || data.with(|p| p.meta.is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.meta.clone().unwrap_or_default()))
                                    .text_size(12.0)
                                    .nowrap(true)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        ))
                        .child(div().flex_grow(1.0))
                        .child(actions),
                )
                .child(
                    div()
                        .named("sandbox-state")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .padding_x(12.0)
                        .padding_bottom(10.0)
                        .text_size(12.0)
                        .child(mark(c, move || status.get()))
                        .child(
                            text_bound(move || data.with(SandboxProps::said))
                                .named("sandbox-word")
                                .text_color(move || {
                                    let t = c.get();
                                    match status.get() {
                                        SandboxStatus::Ready => t.status.green.fg,
                                        SandboxStatus::Error => t.status.red.fg,
                                        _ => t.fg_muted,
                                    }
                                }),
                        )
                        .child(show(ready, move || {
                            text_bound(move || {
                                let s = data.with(|p| p.uptime_s).saturating_add(up.seconds());
                                format!("Up {}", format_uptime(s))
                            })
                            .named("sandbox-uptime")
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_subtle)
                        })),
                )
                .child(show(
                    move || status.get() == SandboxStatus::Error && data.with(|p| p.error.is_some()),
                    move || {
                        div()
                            .named("sandbox-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .gap(8.0)
                            .margin_x(12.0)
                            .margin_bottom(10.0)
                            .padding(10.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || c.get().status.red.border)
                            .background(move || c.get().status.red.bg)
                            .text_size(12.0)
                            .child(
                                icon(Icon::CircleAlert)
                                    .size(14.0)
                                    .flex_shrink(0.0)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                    },
                ))
                .child(
                    div()
                        .named("sandbox-meters")
                        .display(Display::Flex)
                        .gap(16.0)
                        .padding_x(12.0)
                        .padding_y(10.0)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .child(meter(c, "sandbox-cpu", "CPU", cpu, move || {
                            format!("{}%", (cpu().unwrap_or(0.0).clamp(0.0, 1.0) * 100.0).round())
                        }))
                        .child(meter(
                            c,
                            "sandbox-memory",
                            "Memory",
                            move || memory().map(|(u, t)| if t == 0 { 0.0 } else { share(u, t) }),
                            move || {
                                let (u, t) = memory().unwrap_or((0, 0));
                                format!("{} / {}", format_bytes(u), format_bytes(t))
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| !p.ports.is_empty()),
                    move || {
                        div()
                            .named("sandbox-ports")
                            .aria_label("Ports")
                            .role(Role::List)
                            .padding_x(12.0)
                            .padding_y(4.0)
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .child(each(
                                move || data.with(|p| p.ports.clone()),
                                |p| p.port,
                                port_row.clone(),
                            ))
                    },
                ))
                .child(
                    div()
                        .named("sandbox-footer")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .padding_x(8.0)
                        .height(36.0)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .child(
                            ghost("sandbox-logs")
                                .aria_expanded(move || Some(open.get().unwrap_or(false)))
                                .aria_pressed(move || pressed(open.get().unwrap_or(false)))
                                .on_click(move |_| open.set(!open.get_untracked().unwrap_or(false)))
                                .child(crate::code::parts::chevron(c, move || open.get().unwrap_or(false)))
                                .child(text("Logs")),
                        )
                        .child(show(
                            move || files.is_some(),
                            move || {
                                let f = on_open_files.clone();
                                ghost("sandbox-files")
                                    .on_click(move |_| {
                                        if let Some(f) = &f {
                                            f.call(());
                                        }
                                    })
                                    .child(icon(Icon::Folder).size(14.0))
                                    .child(text_bound(move || match data.with(|p| p.file_count) {
                                        Some(n) => format!("Files {n}"),
                                        None => "Files".to_owned(),
                                    }))
                            },
                        )),
                )
                .child(show(
                    move || open.get().unwrap_or(false),
                    move || {
                        div()
                            .named("sandbox-drawer")
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .animation(motion::enter(motion::DISCLOSE))
                            .child(terminal(move || {
                                data.with(|p| {
                                    TerminalProps::new("", p.logs.clone())
                                        .hide_header(true)
                                        .running(p.status == SandboxStatus::Starting)
                                        .max_height(200.0)
                                })
                            }))
                    },
                ))
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_and_share_read_as_people_say_them() {
        assert_eq!(format_uptime(42), "42s");
        assert_eq!(format_uptime(185), "3m 05s");
        assert_eq!(format_uptime(8_040), "2h 14m");
        assert!((share(1_200, 2_100) - 0.571).abs() < 0.001);
        assert!((share(5, 0)).abs() < f32::EPSILON);
    }
}
