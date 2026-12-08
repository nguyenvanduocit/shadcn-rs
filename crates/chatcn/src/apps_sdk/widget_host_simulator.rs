//! A deterministic native host for inspecting widget data and calls.
use super::b31_parts::{AppWidgetSlot, list, range};
use super::widget_display_modes::{WidgetDisplayMode, WidgetDisplayModesProps, WidgetStrategy, widget_display_modes};
use super::widget_skeletons::{action, card, column, heading, line, row, status};
use crate::Json;
use gui::prelude::*;
use gui::{Callback, Computed, Element, NamedKey, Signal, TextField};

/// A simulated tool handler and its synchronous result.
pub type WidgetHostTool = Callback<(String, Json), Result<Json, String>>;

/// A simulated device width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidgetDevice {
    /// 390 logical pixels.
    Phone,
    /// 768 logical pixels.
    Tablet,
    /// Parent width.
    #[default]
    Desktop,
}
/// An event emitted to the widget's host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetHostEvent {
    /// Stable log sequence.
    pub id: u64,
    /// Action name.
    pub name: String,
    /// Action arguments.
    pub arguments: Json,
    /// A settled response. None denotes an in-flight call.
    pub result: Option<Result<Json, String>>,
}
/// The simulated bridge available to a widget built in this host.
#[derive(Clone)]
pub struct WidgetHostContext {
    scheme: Signal<shadcn::Scheme>,
    locale: Signal<String>,
    mode: Signal<WidgetDisplayMode>,
    max_height: Signal<f32>,
    input: Signal<Json>,
    output: Signal<Json>,
    widget: Signal<Json>,
    events: Signal<Vec<WidgetHostEvent>>,
    next: Signal<u64>,
    call: Option<WidgetHostTool>,
    report: Option<Callback<WidgetHostEvent>>,
}
impl WidgetHostContext {
    /// The active palette scheme.
    #[must_use]
    pub fn scheme(&self) -> shadcn::Scheme {
        self.scheme.get()
    }
    /// The selected locale.
    #[must_use]
    pub fn locale(&self) -> String {
        self.locale.get()
    }
    /// Display mode reported by the host.
    #[must_use]
    pub fn display_mode(&self) -> WidgetDisplayMode {
        self.mode.get()
    }
    /// Inline height budget.
    #[must_use]
    pub fn max_height(&self) -> f32 {
        self.max_height.get()
    }
    /// Latest valid input.
    #[must_use]
    pub fn tool_input(&self) -> Json {
        self.input.get()
    }
    /// Latest valid output.
    #[must_use]
    pub fn tool_output(&self) -> Json {
        self.output.get()
    }
    /// Latest valid widget state.
    #[must_use]
    pub fn widget_state(&self) -> Json {
        self.widget.get()
    }
    /// Request a tool and record its result.
    pub fn call_tool(&self, name: impl Into<String>, arguments: Json) -> Result<Json, String> {
        if !self.events.is_alive() {
            return Err("The simulated host is closed.".to_owned());
        }
        let name = name.into();
        let id = self.begin(format!("Tool: {name}"), arguments.clone());
        let result = self.call.as_ref().map_or_else(
            || Ok(serde_json::json!({"ok":true})),
            |call| {
                call.call((name, arguments))
                    .unwrap_or_else(|| Err("The simulated host is closed.".to_owned()))
            },
        );
        self.finish(id, result.clone());
        result
    }
    /// Replace the host widget state through the same logged channel as a tool.
    pub fn set_widget_state(&self, value: Json) {
        if !self.events.is_alive() {
            return;
        }
        let id = self.begin("Set widget state".to_owned(), value.clone());
        self.widget.set(value);
        self.finish(id, Ok(Json::Null));
    }
    /// Request a display mode and record the request.
    pub fn request_display_mode(&self, mode: WidgetDisplayMode) {
        if !self.events.is_alive() {
            return;
        }
        let id = self.begin("Request display mode".to_owned(), Json::String(mode.title().to_owned()));
        self.mode.set(mode);
        self.finish(id, Ok(Json::Null));
    }
    /// Send a simulated follow-up, with no network side effects.
    pub fn send_follow_up(&self, prompt: String) {
        if !self.events.is_alive() {
            return;
        }
        let id = self.begin("Send follow-up".to_owned(), Json::String(prompt));
        self.finish(id, Ok(Json::Null));
    }
    fn begin(&self, name: String, arguments: Json) -> u64 {
        let id = self.next.get_untracked().wrapping_add(1);
        self.next.set(id);
        self.events.update(|events| {
            events.push(WidgetHostEvent {
                id,
                name,
                arguments,
                result: None,
            })
        });
        id
    }
    fn finish(&self, id: u64, result: Result<Json, String>) {
        if !self.events.is_alive() {
            return;
        }
        let mut delivered = None;
        self.events.update(|events| {
            if let Some(event) = events.iter_mut().find(|event| event.id == id && event.result.is_none()) {
                event.result = Some(result);
                delivered = Some(event.clone());
            }
        });
        if let Some(report) = &self.report
            && let Some(event) = delivered
        {
            report.call(event);
        }
    }
}

/// Use the nearest simulator's bridge from a widget's setup.
#[must_use]
pub fn use_widget_host() -> Option<WidgetHostContext> {
    gui::use_context::<WidgetHostContext>()
}

/// Host controls and starting fixture data.
#[derive(Clone)]
#[non_exhaustive]
pub struct WidgetHostSimulatorProps {
    /// Content.
    pub content: Option<AppWidgetSlot>,
    /// Title.
    pub title: String,
    /// Icon.
    pub icon: Option<AppWidgetSlot>,
    /// Prompt.
    pub prompt: String,
    /// Reply.
    pub reply: String,
    /// Default theme.
    pub default_theme: Option<shadcn::Scheme>,
    /// Default locale.
    pub default_locale: String,
    /// Locales.
    pub locales: Vec<(String, String)>,
    /// Default display mode.
    pub default_display_mode: WidgetDisplayMode,
    /// Modes.
    pub modes: Vec<WidgetDisplayMode>,
    /// Default max height.
    pub default_max_height: f32,
    /// Default device.
    pub default_device: WidgetDevice,
    /// Viewport height.
    pub viewport_height: f32,
    /// Default tool input.
    pub default_tool_input: Json,
    /// Default tool output.
    pub default_tool_output: Json,
    /// Default widget state.
    pub default_widget_state: Json,
    /// On call tool.
    pub on_call_tool: Option<WidgetHostTool>,
    /// On event.
    pub on_event: Option<gui::Callback<WidgetHostEvent>>,
}
impl Default for WidgetHostSimulatorProps {
    fn default() -> Self {
        Self {
            content: Default::default(),
            title: "Widget host".to_owned(),
            icon: Default::default(),
            prompt: "Show the widget.".to_owned(),
            reply: "Here is the result.".to_owned(),
            default_theme: Default::default(),
            default_locale: "en-GB".to_owned(),
            locales: vec![
                ("en-GB".to_owned(), "English".to_owned()),
                ("fr-FR".to_owned(), "Français".to_owned()),
                ("de-DE".to_owned(), "Deutsch".to_owned()),
                ("ja-JP".to_owned(), "日本語".to_owned()),
                ("es-ES".to_owned(), "Español".to_owned()),
                ("ar".to_owned(), "العربية".to_owned()),
            ],
            default_display_mode: Default::default(),
            modes: vec![
                WidgetDisplayMode::Inline,
                WidgetDisplayMode::Carousel,
                WidgetDisplayMode::Fullscreen,
                WidgetDisplayMode::Pip,
            ],
            default_max_height: 480.0,
            default_device: Default::default(),
            viewport_height: 680.0,
            default_tool_input: Default::default(),
            default_tool_output: Default::default(),
            default_widget_state: Default::default(),
            on_call_tool: Default::default(),
            on_event: None,
        }
    }
}
impl WidgetHostSimulatorProps {
    setters!(content: Option<AppWidgetSlot>, title: String, icon: Option<AppWidgetSlot>, prompt: String, reply: String, default_theme: Option<shadcn::Scheme>, default_locale: String, locales: Vec<(String,String)>, default_display_mode: WidgetDisplayMode, modes: Vec<WidgetDisplayMode>, default_max_height: f32, default_device: WidgetDevice, viewport_height: f32, default_tool_input: Json, default_tool_output: Json, default_widget_state: Json, on_call_tool: Option<WidgetHostTool>);
    /// Set the on event callback.
    pub fn on_event(mut self, f: impl Fn(WidgetHostEvent) + 'static) -> Self {
        self.on_event = Some(gui::Callback::new(f));
        self
    }
}

fn editor(name: &'static str, label: &'static str, model: Signal<Json>) -> gui::Div {
    let value = model.get_untracked();
    let field = TextField::new(serde_json::to_string_pretty(&value).unwrap_or_else(|_| "null".to_owned()));
    let error = Signal::new(None::<String>);
    let escape = Signal::new(false);
    let _sync = gui::watch(
        move || model.get(),
        move |value, _| {
            if serde_json::from_str::<Json>(&field.text()).ok().as_ref() != Some(value) {
                field.set_text(serde_json::to_string_pretty(value).unwrap_or_else(|_| "null".to_owned()));
            }
        },
    );
    column()
        .child(heading(move || label.to_owned()))
        .child(
            shadcn::textarea()
                .named(name)
                .field(field)
                .on_change(move |text: String| match serde_json::from_str::<Json>(&text) {
                    Ok(value) => {
                        error.set(None);
                        model.set(value);
                    }
                    Err(failure) => error.set(Some(format!(
                        "Line {}, column {}: {failure}",
                        failure.line(),
                        failure.column()
                    ))),
                }),
        )
        .on_key_down(move |event| {
            if !field.focus.is_focused() || field.edit.with(|e| e.preedit().is_some()) {
                return false;
            }
            if event.is(NamedKey::Escape) {
                escape.set(true);
                return true;
            }
            if event.is(NamedKey::Tab) && !event.modifiers.shift {
                if escape.get_untracked() {
                    escape.set(false);
                    return false;
                }
                field.edit.update(|edit| edit.insert("  "));
                match serde_json::from_str::<Json>(&field.text()) {
                    Ok(value) => {
                        error.set(None);
                        model.set(value);
                    }
                    Err(failure) => error.set(Some(format!(
                        "Line {}, column {}: {failure}",
                        failure.line(),
                        failure.column()
                    ))),
                }
                return true;
            }
            escape.set(false);
            false
        })
        .child(status("widget-host-json-status", move || error.get()))
}
/// Mount the simulator and pass a live context to the widget inside it.
pub fn widget_host_simulator(props: WidgetHostSimulatorProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let theme = shadcn::use_theme();
        let host = WidgetHostContext {
            scheme: Signal::new(p.default_theme.unwrap_or_else(|| gui::untrack(|| theme.scheme()))),
            locale: Signal::new(p.default_locale),
            mode: Signal::new(p.default_display_mode),
            max_height: Signal::new(p.default_max_height.clamp(200.0, 800.0)),
            input: Signal::new(p.default_tool_input),
            output: Signal::new(p.default_tool_output),
            widget: Signal::new(p.default_widget_state),
            events: Signal::new(Vec::new()),
            next: Signal::new(0),
            call: p.on_call_tool,
            report: p.on_event,
        };
        let device = Signal::new(p.default_device);
        let scheme = host.scheme;
        let locale = host.locale;
        let mode = host.mode;
        let max = host.max_height;
        let mut options = column().child(
            row()
                .child(action(
                    "widget-host-theme",
                    move || format!("{:?} theme", scheme.get()),
                    move || {
                        scheme.set(if scheme.get_untracked() == shadcn::Scheme::Dark {
                            shadcn::Scheme::Light
                        } else {
                            shadcn::Scheme::Dark
                        });
                    },
                ))
                .children(
                    [WidgetDevice::Phone, WidgetDevice::Tablet, WidgetDevice::Desktop].map(|choice| {
                        action(
                            "widget-host-device",
                            move || format!("{choice:?}"),
                            move || device.set(choice),
                        )
                        .aria_selected(move || Some(device.get() == choice))
                    }),
                ),
        );
        options = options
            .child(row().children(p.locales.into_iter().map(|(code, label)| {
                let read = code.clone();
                action(
                    "widget-host-locale",
                    move || label.clone(),
                    move || locale.set(code.clone()),
                )
                .aria_selected(move || Some(locale.with(|locale| locale == &read)))
            })))
            .child(range(
                "widget-host-height",
                "Maximum widget height".to_owned(),
                (200.0, 800.0, 10.0),
                move || f64::from(max.get()),
                || false,
                |height| format!("{height:.0} pixels"),
                move |height| max.set(crate::generative_ui::parts::narrow(height)),
            ));
        let input = editor("widget-host-input", "Tool input", host.input);
        let output = editor("widget-host-output", "Tool output", host.output);
        let widget = editor("widget-host-state", "Widget state", host.widget);
        let events = host.events;
        let log = list(
            Computed::new(move || events.get()),
            |event| event.id.to_string(),
            45.0,
            220.0,
            move |event| {
                let opened = Signal::new(false);
                column()
                    .child(
                        action(
                            "widget-host-event",
                            move || {
                                event.with(|event| {
                                    event.as_ref().map_or_else(String::new, |event| {
                                        format!(
                                            "{} · {}",
                                            event.name,
                                            match &event.result {
                                                None => "Pending",
                                                Some(Ok(_)) => "Done",
                                                Some(Err(_)) => "Failed",
                                            }
                                        )
                                    })
                                })
                            },
                            move || opened.set(!opened.get_untracked()),
                        )
                        .aria_expanded(move || Some(opened.get())),
                    )
                    .child(gui::component::show(
                        move || opened.get(),
                        move || {
                            line(move || {
                                event.with(|event| {
                                    event.as_ref().map_or_else(String::new, |event| {
                                        format!("{} → {:?}", event.arguments, event.result)
                                    })
                                })
                            })
                        },
                    ))
            },
        )
        .role(gui::Role::Log)
        .aria_label("Widget host calls");
        let title = p.title;
        let composer = p.content;
        let modes = p.modes;
        let preview = shadcn::with_theme(
            move |theme| theme.scheme = scheme.get(),
            move || {
                let host = host.clone();
                let direction = Signal::new(gui::untrack(|| {
                    if host.locale().starts_with("ar") {
                        Direction::Rtl
                    } else {
                        Direction::Ltr
                    }
                }));
                let _locale = gui::watch(
                    move || locale.get(),
                    move |locale, _| {
                        direction.set(if locale.starts_with("ar") {
                            Direction::Rtl
                        } else {
                            Direction::Ltr
                        })
                    },
                );
                let direction = primitives::provide_direction(direction);
                gui::provide(host);
                let mut frame = WidgetDisplayModesProps::default()
                    .title(title.clone())
                    .mode(mode)
                    .modes(modes.clone())
                    .max_height(move || max.get())
                    .strategy(WidgetStrategy::Absolute)
                    .coerce_pip(false);
                if let Some(build) = &composer {
                    frame = frame.content(Some(build.clone()));
                }
                direction.root(column().child(widget_display_modes(frame)))
            },
        );
        let mut body = card("widget-host-simulator")
            .child(heading(|| "Host simulator".to_owned()))
            .child(options);
        if let Some(icon) = p.icon {
            body = body.child(icon());
        }
        body.child(
            column()
                .named("widget-host-preview")
                .position(Position::Relative)
                .width(move || match device.get() {
                    WidgetDevice::Phone => px(390.0),
                    WidgetDevice::Tablet => px(768.0),
                    WidgetDevice::Desktop => pct(100.0),
                })
                .max_width(pct(100.0))
                .height(p.viewport_height.max(200.0))
                .overflow_y(Overflow::Scroll)
                .child(gui::text(p.prompt))
                .child(gui::text(p.reply))
                .child(preview),
        )
        .child(input)
        .child(output)
        .child(widget)
        .child(log)
    })
    .into_element()
}
