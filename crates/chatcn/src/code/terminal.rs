//! Terminal: streaming command output with ANSI colours in the kit palette (the content category's
//! [`ansi_output`](crate::content::ansi_output), so a progress bar collapses to its latest frame and finished
//! lines never redraw), under a header with the command, the working directory, the running time or the exit
//! code and duration, and wrap, follow, copy and clear. With [`Terminal::on_command`] an input line runs
//! commands: Enter runs (never while an input method composes), Up and Down walk the history, Ctrl+C clears the
//! line or interrupts a running command, Ctrl+L clears.
//!
//! The output is a labelled region ("Output of pnpm test"); the end is said once, politely ("Command failed
//! with exit code 1"); wrap and follow are toggle buttons; a failure is a cross beside `exit 1`, never colour
//! alone. The header glyph swaps with the 150 ms crossfade; lines append with no effect.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, Key, Model, NamedKey, Role, Signal, TextField, div, icon, text_bound,
};

use crate::code::glyphs;
use crate::code::parts::{announcer, card, copy_button, format_ms, icon_action, pressed};
use crate::content::{AnsiOutputProps, ansi_output, strip_ansi};
use crate::hooks::{use_copy, use_elapsed};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a terminal shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TerminalProps {
    /// The raw output so far, escape codes and all. A text that does not extend the last starts afresh.
    pub text: String,
    /// The command, after a `$`.
    pub command: Option<String>,
    /// A title instead of a single command (`zsh`).
    pub title: Option<String>,
    /// The working directory.
    pub cwd: Option<String>,
    /// Still running: a spinner and the time so far.
    pub running: bool,
    /// How it exited; non-zero is a failure.
    pub exit_code: Option<i32>,
    /// How long it ran; measured while it runs when left out.
    pub duration_ms: Option<u64>,
    /// The input line's prompt. `$` by default.
    pub prompt: String,
    /// The input line's placeholder.
    pub placeholder: String,
    /// A fixed height for the output.
    pub height: Option<f32>,
    /// The output's largest height. 360 by default.
    pub max_height: f32,
    /// Lines before the earlier ones fold. 1000 by default.
    pub max_lines: usize,
    /// No header: inside another panel.
    pub hide_header: bool,
}

impl Default for TerminalProps {
    fn default() -> Self {
        Self {
            text: String::new(),
            command: None,
            title: None,
            cwd: None,
            running: false,
            exit_code: None,
            duration_ms: None,
            prompt: "$".to_owned(),
            placeholder: "Type a command".to_owned(),
            height: None,
            max_height: 360.0,
            max_lines: 1000,
            hide_header: false,
        }
    }
}

impl TerminalProps {
    setters!(
        text: String,
        command: Option<String>,
        title: Option<String>,
        cwd: Option<String>,
        running: bool,
        exit_code: Option<i32>,
        duration_ms: Option<u64>,
        prompt: String,
        placeholder: String,
        height: Option<f32>,
        max_height: f32,
        max_lines: usize,
        hide_header: bool,
    );

    /// A terminal of `command` showing `text`.
    #[must_use]
    pub fn new(command: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            command: Some(command.into()),
            text: text.into(),
            ..Self::default()
        }
    }

    fn failed(&self) -> bool {
        !self.running && self.exit_code.is_some_and(|e| e != 0)
    }

    /// What the end says.
    fn end_words(&self) -> String {
        if self.running {
            return String::new();
        }
        match self.exit_code {
            Some(0) => "Command finished".to_owned(),
            Some(e) => format!("Command failed with exit code {e}"),
            None => String::new(),
        }
    }
}

/// A terminal being built.
#[must_use]
pub struct Terminal {
    props: Value<TerminalProps>,
    wrap: Bind<bool>,
    follow: Bind<bool>,
    on_clear: Option<Callback<()>>,
    on_command: Option<Callback<String>>,
    on_interrupt: Option<Callback<()>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// A terminal showing `props` (a value, or a closure that reads the output as it streams).
pub fn terminal<M>(props: impl IntoValue<TerminalProps, M>) -> Terminal {
    Terminal {
        props: props.into_value(),
        wrap: Bind::default_value(false),
        follow: Bind::default_value(true),
        on_clear: None,
        on_command: None,
        on_interrupt: None,
        actions: None,
    }
}

impl Terminal {
    /// Wrap is the caller's, both ways.
    pub fn wrap(mut self, model: impl Into<Model<bool>>) -> Self {
        self.wrap = self.wrap.with_model(model);
        self
    }

    /// Wrap at first; off by default, as a terminal.
    pub fn default_wrap(mut self, on: bool) -> Self {
        self.wrap = self.wrap.with_default(on);
        self
    }

    /// Hears wrap toggled.
    pub fn on_wrap_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.wrap = self.wrap.on_change(f);
        self
    }

    /// Follow is the caller's, both ways.
    pub fn follow(mut self, model: impl Into<Model<bool>>) -> Self {
        self.follow = self.follow.with_model(model);
        self
    }

    /// Follow at first; on by default.
    pub fn default_follow(mut self, on: bool) -> Self {
        self.follow = self.follow.with_default(on);
        self
    }

    /// Hears follow toggled.
    pub fn on_follow_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.follow = self.follow.on_change(f);
        self
    }

    /// Clear calls this; without it, Clear hides the lines on screen here.
    pub fn on_clear(mut self, f: impl Fn() + 'static) -> Self {
        self.on_clear = Some(Callback::new(move |()| f()));
        self
    }

    /// Adds the input line; Enter sends its command. Echo it into the text yourself, as a shell does.
    pub fn on_command(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_command = Some(Callback::new(f));
        self
    }

    /// Ctrl+C while running.
    pub fn on_interrupt(mut self, f: impl Fn() + 'static) -> Self {
        self.on_interrupt = Some(Callback::new(move |()| f()));
        self
    }

    /// Extra header buttons.
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// The header glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glyph {
    Idle,
    Running,
    Passed,
    Failed,
}

/// Where a local clear cuts `text`: at the end of what was on screen when Clear was pressed, an unfinished last
/// line included (none when `text` no longer extends what was cleared: a new command).
fn clear_cut(text: &str, cleared: &str) -> usize {
    if cleared.is_empty() || !text.starts_with(cleared) {
        return 0;
    }
    cleared.len()
}

impl IntoElement for Terminal {
    fn into_element(self) -> Element {
        let Self {
            props,
            wrap,
            follow,
            on_clear,
            on_command,
            on_interrupt,
            actions,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let wrap = once::use_model(wrap);
            let follow = once::use_model(follow);
            // The output as of a local clear; a text that does not extend it clears nothing.
            let cleared = Signal::new(String::new());
            let shown = Computed::new(move || {
                data.with(|p| {
                    let cut = cleared.with(|cl| clear_cut(&p.text, cl));
                    p.text.get(cut..).unwrap_or_default().to_owned()
                })
            });
            // A new command (text that does not extend the last) turns follow back on.
            let _fresh = gui::watch(
                move || data.with(|p| p.text.clone()),
                move |now, before| {
                    if !now.starts_with(before.as_str()) && follow.get_untracked() == Some(false) {
                        follow.set(true);
                    }
                },
            );
            let running = move || data.with(|p| p.running);
            let elapsed = use_elapsed(running);
            let glyph = move || {
                let (run, code) = data.with(|p| (p.running, p.exit_code));
                match (run, code) {
                    (true, _) => Glyph::Running,
                    (false, Some(0)) => Glyph::Passed,
                    (false, Some(_)) => Glyph::Failed,
                    _ => Glyph::Idle,
                }
            };
            let clear = {
                let on_clear = on_clear.clone();
                move || match &on_clear {
                    Some(f) => {
                        let _ = f.call(());
                    }
                    None => cleared.set(data.with_untracked(|p| p.text.clone())),
                }
            };
            let clear2 = clear.clone();
            let label = move || {
                data.with(|p| {
                    let what = p
                        .command
                        .clone()
                        .or_else(|| p.title.clone())
                        .unwrap_or_else(|| "the terminal".to_owned());
                    format!("Output of {what}")
                })
            };
            card(c, "terminal")
                .child(announcer("terminal-status", move || {
                    data.with(TerminalProps::end_words)
                }))
                .child(show(
                    move || !data.with(|p| p.hide_header),
                    move || {
                        header(
                            c,
                            data,
                            glyph,
                            elapsed,
                            wrap,
                            follow,
                            shown,
                            clear.clone(),
                            actions.clone(),
                        )
                    },
                ))
                .child(
                    div()
                        .named("terminal-output")
                        .role(Role::Region)
                        .aria_label(move || Some(label()))
                        .focusable()
                        .background(move || c.get().inset)
                        .child(ansi_output(
                            AnsiOutputProps::default()
                                .text(move || shown.get())
                                .hide_header(true)
                                .streaming(move || running() && follow.get().unwrap_or(true))
                                .exit_code(move || data.with(|p| p.exit_code))
                                .wrap(move || wrap.get().unwrap_or(false))
                                .max_height(move || data.with(|p| p.height.unwrap_or(p.max_height)))
                                .max_lines(move || data.with(|p| p.max_lines)),
                        )),
                )
                .child(show(
                    {
                        let has = on_command.is_some();
                        move || has
                    },
                    move || input_line(c, data, on_command.clone(), on_interrupt.clone(), clear2.clone()),
                ))
        })
        .into_element()
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "the header shows every part of the terminal's state"
)]
fn header(
    c: ChatcnHandle,
    data: Computed<TerminalProps>,
    glyph: impl Fn() -> Glyph + 'static,
    elapsed: crate::hooks::Elapsed,
    wrap: once::UseModel<bool>,
    follow: once::UseModel<bool>,
    shown: Computed<String>,
    clear: impl Fn() + 'static,
    actions: Option<Rc<dyn Fn() -> Element>>,
) -> Div {
    let copier = use_copy();
    let toggle = move |name: &'static str, label: &'static str, glyph: Icon, model: once::UseModel<bool>| {
        let on = move || model.get().unwrap_or(false);
        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
            .named(name)
            .into_div()
            .aria_label(label)
            .aria_pressed(move || pressed(on()))
            .background(move || on().then(|| c.get().fill_active))
            .text_color(move || if on() { c.get().fg } else { c.get().fg_subtle })
            .on_click(move |_| model.set(!on()))
            .child(icon(glyph).size(14.0))
    };
    div()
        .named("terminal-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(40.0)
        .padding_left(12.0)
        .padding_right(6.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .child(
            div()
                .position(Position::Relative)
                .size(14.0)
                .flex_shrink(0.0)
                .aria_hidden(true)
                .child(dynamic_view(glyph, move |g| {
                    let layer = div()
                        .position(Position::Absolute)
                        .inset(0.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .icon_size(14.0)
                        .animation(motion::swap_in(0.9));
                    match g {
                        Glyph::Running => layer
                            .named("terminal-spinner")
                            .text_color(move || c.get().fg_muted)
                            .child(shadcn::spinner().size(14.0)),
                        Glyph::Passed => layer
                            .text_color(move || c.get().status.green.fg)
                            .child(icon(Icon::Check)),
                        Glyph::Failed => layer
                            .named("terminal-failed")
                            .text_color(move || c.get().status.red.fg)
                            .child(icon(Icon::X)),
                        Glyph::Idle => layer.text_color(move || c.get().fg_subtle).child(icon(Icon::Terminal)),
                    }
                    .into_element()
                })),
        )
        .child(
            text_bound(move || {
                data.with(|p| match (&p.command, &p.title) {
                    (Some(cmd), _) => format!("$ {cmd}"),
                    (None, Some(t)) => t.clone(),
                    _ => "Terminal".to_owned(),
                })
            })
            .named("terminal-command")
            .font_family(move || c.mono())
            .font_weight(500)
            .nowrap(true)
            .truncate(true)
            .min_width(0.0),
        )
        .child(show(
            move || data.with(|p| p.cwd.is_some()),
            move || {
                text_bound(move || data.with(|p| p.cwd.clone().unwrap_or_default()))
                    .named("terminal-cwd")
                    .font_family(move || c.mono())
                    .nowrap(true)
                    .truncate(true)
                    .min_width(0.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(div().flex_grow(1.0))
        .child(show(
            move || data.with(|p| p.running) && elapsed.seconds() >= 1,
            move || {
                text_bound(move || format!("{}s", elapsed.seconds()))
                    .named("terminal-elapsed")
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || data.with(|p| !p.running && p.exit_code.is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(show(
                        move || data.with(|p| p.duration_ms.is_some()) || elapsed.took().is_some(),
                        move || {
                            text_bound(move || {
                                let ms = data.with(|p| p.duration_ms).or_else(|| {
                                    elapsed.took().map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
                                });
                                ms.map(format_ms).unwrap_or_default()
                            })
                            .named("terminal-duration")
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_muted)
                        },
                    ))
                    .child(
                        text_bound(move || format!("exit {}", data.with(|p| p.exit_code.unwrap_or(0))))
                            .named("terminal-exit")
                            .font_family(move || c.mono())
                            .padding_x(6.0)
                            .padding_y(1.0)
                            .radius(move || c.get().radius.sm)
                            .background(move || {
                                if data.with(TerminalProps::failed) {
                                    c.get().status.red.bg
                                } else {
                                    c.get().fill
                                }
                            })
                            .text_color(move || {
                                if data.with(TerminalProps::failed) {
                                    c.get().status.red.fg
                                } else {
                                    c.get().fg_muted
                                }
                            }),
                    )
            },
        ))
        .child(toggle("terminal-wrap", "Wrap lines", Icon::WrapText, wrap))
        .child(toggle("terminal-follow", "Follow output", Icon::ArrowDown, follow))
        .child(copy_button(
            c,
            "terminal-copy",
            copier,
            || "Copy output".to_owned(),
            move || strip_ansi(&shown.get_untracked()),
        ))
        .child(icon_action(c, "terminal-clear", glyphs::eraser(), "Clear").on_click(move |_| clear()))
        .children(actions.map(|f| f()))
}

/// The input line: the prompt and a field; Enter runs, Up and Down walk the history, Ctrl+C and Ctrl+L.
fn input_line(
    c: ChatcnHandle,
    data: Computed<TerminalProps>,
    on_command: Option<Callback<String>>,
    on_interrupt: Option<Callback<()>>,
    clear: impl Fn() + 'static,
) -> Div {
    let field = TextField::new("");
    let history: Signal<Vec<String>> = Signal::new(Vec::new());
    // Where Up has walked to: none while editing the newest line.
    let walk: Signal<Option<usize>> = Signal::new(None);
    let draft = Signal::new(String::new());
    let on_key = move |ev: &gui::KeyEvent| -> bool {
        let composing = field.edit.with_untracked(|e| e.preedit().is_some());
        let ctrl = ev.modifiers.control;
        let ch = |l: &str| matches!(&ev.key, Key::Character(k) if k.eq_ignore_ascii_case(l));
        if ev.is(NamedKey::Enter) && !ev.modifiers.shift {
            if composing {
                return false;
            }
            let line = field.text();
            if let Some(f) = &on_command {
                let _ = f.call(line.clone());
            }
            if !line.trim().is_empty() {
                history.update(|h| {
                    if h.last() != Some(&line) {
                        h.push(line);
                    }
                });
            }
            walk.set(None);
            field.set_text("");
            return true;
        }
        if ctrl && ch("c") {
            if data.with_untracked(|p| p.running)
                && let Some(f) = &on_interrupt
            {
                let _ = f.call(());
            } else {
                field.set_text("");
            }
            return true;
        }
        if ctrl && ch("l") {
            clear();
            return true;
        }
        if composing {
            return false;
        }
        let n = history.with_untracked(Vec::len);
        if ev.is(NamedKey::ArrowUp) && n > 0 {
            let at = match walk.get_untracked() {
                None => {
                    draft.set(field.text());
                    n.saturating_sub(1)
                }
                Some(i) => i.saturating_sub(1),
            };
            walk.set(Some(at));
            field.set_text(history.with_untracked(|h| h.get(at).cloned().unwrap_or_default()));
            return true;
        }
        if ev.is(NamedKey::ArrowDown)
            && let Some(i) = walk.get_untracked()
        {
            let next = i.saturating_add(1);
            if next >= n {
                walk.set(None);
                field.set_text(draft.get_untracked());
            } else {
                walk.set(Some(next));
                field.set_text(history.with_untracked(|h| h.get(next).cloned().unwrap_or_default()));
            }
            return true;
        }
        false
    };
    let on_key: Rc<dyn Fn(&gui::KeyEvent) -> bool> = Rc::new(on_key);
    div()
        .named("terminal-input")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_x(12.0)
        .height(40.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().inset)
        .font_family(move || c.mono())
        .text_size(12.0)
        .on_click(move |_| field.focus.focus())
        .child(
            text_bound(move || data.with(|p| p.prompt.clone()))
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            div().flex_grow(1.0).child(
                shadcn::input()
                    .named("terminal-field")
                    .field(field)
                    .placeholder(move || data.with(|p| p.placeholder.clone()))
                    .map(move |el| {
                        let on_key = on_key.clone();
                        el.aria_label("Command")
                            .border(0.0)
                            .background(gui::Color::TRANSPARENT)
                            .padding_x(0.0)
                            .on_key_down(move |ev| on_key(ev))
                    }),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_clear_cuts_at_the_end_of_the_output_and_a_new_command_starts_over() {
        assert_eq!(clear_cut("a\nb\nc", "a\nb\n"), 4);
        assert_eq!(clear_cut("a\nb\nc", "a\nb"), 3, "an unfinished line is cleared too");
        assert_eq!(clear_cut("only", "only"), 4);
        assert_eq!(clear_cut("x\n", "a\nb\n"), 0);
    }
}
