//! Matrix code interaction.

use super::run_check::{column, note, row};
use super::swipe_reply::MicrointeractionContent;
use gui::component::once;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Key, NamedKey, Role, Signal, TextField, div, text_input};
use std::time::Duration;

use crate::generative_ui::parts::{ActionReply, Pending};
/// One submitted code. The host can answer after an asynchronous check.
#[derive(Clone)]
pub struct MatrixCodeRequest {
    code: String,
    answer: ActionReply,
}
impl MatrixCodeRequest {
    /// The value to send to the verifier.
    pub fn code(&self) -> &str {
        &self.code
    }
    /// Resolve this attempt. Replaced or unmounted attempts are ignored.
    pub fn finish(self, valid: bool) {
        if valid {
            self.answer.done(None);
        } else {
            self.answer.failed("Invalid code");
        }
    }
}
/// Provide digits handling for matrix code request.
pub(super) fn digits(value: &str, max: usize) -> String {
    value.chars().filter(char::is_ascii_digit).take(max).collect()
}
fn matrix_panel(digit: Option<u8>, level: f32, color: gui::Color) -> Vec<gui::Figure> {
    const DIGITS: [[u8; 5]; 10] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 2, 2, 2],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
    ];
    let bitmap = digit
        .and_then(|d| d.checked_sub(b'0'))
        .and_then(|i| DIGITS.get(usize::from(i)));
    let mut out = Vec::new();
    for y in 0_u8..5 {
        for x in 0_u8..3 {
            let lit = bitmap
                .and_then(|mask| mask.get(usize::from(y)))
                .is_some_and(|v| v & (4_u8 >> x) != 0)
                && f32::from(y) < level * 5.0;
            out.push(
                gui::Path::circle(8.0 + 7.0 * f32::from(x), 7.0 + 7.0 * f32::from(y), 2.0)
                    .fill(color.opacity(if lit { 1.0 } else { 0.13 })),
            );
        }
    }
    out
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, PartialEq)]
pub struct MatrixCodeProps {
    /// verify setting.
    pub verify: Option<gui::Callback<MatrixCodeRequest>>,
    /// length setting.
    pub length: usize,
    /// value setting.
    pub value: Option<String>,
    /// default value setting.
    pub default_value: String,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<String>>,
    /// hint setting.
    pub hint: Option<MicrointeractionContent>,
    /// invalid message setting.
    pub invalid_message: String,
    /// verified label setting.
    pub verified_label: String,
}
impl Default for MatrixCodeProps {
    fn default() -> Self {
        Self {
            verify: None,
            length: 6,
            value: Default::default(),
            default_value: "".into(),
            on_value_change: None,
            hint: Default::default(),
            invalid_message: "Incorrect code".into(),
            verified_label: "Verified".into(),
        }
    }
}
impl MatrixCodeProps {
    setters!(length: usize, value: Option<String>, default_value: String, hint: Option<MicrointeractionContent>, invalid_message: String, verified_label: String);
    /// Install the verify callback.
    #[must_use]
    pub fn verify(mut self, f: impl Fn(MatrixCodeRequest) + 'static) -> Self {
        self.verify = Some(gui::Callback::new(f));
        self
    }
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the matrix code.
pub fn matrix_code<M>(props: impl IntoValue<MatrixCodeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let length = move || p.with(|x| x.length.clamp(1, 64));
        let clean = move |text: &str| digits(text, length());
        let field = TextField::new(gui::untrack(move || {
            p.with(|x| clean(x.value.as_deref().unwrap_or(&x.default_value)))
        }));
        let peer = move || p.with(|x| x.value.as_deref().map(clean));
        let edit_source = source;
        super::password_decrypt::observe_field(field, peer, clean, move |value| {
            if let Some(f) = edit_source.now(|p| p.on_value_change.clone()) {
                let _ = f.call(value);
            }
        });
        let state = Signal::new(Pending::Idle);
        let tries = Signal::new(0_u64);
        let last = Signal::new(None::<String>);
        let text = move || field.with_value(clean);
        let result = move || state.get();
        let ok = move || matches!(result(), Pending::Done(_));
        let check = move || {
            let code = text();
            if code.len() != length() {
                if !matches!(state.get_untracked(), Pending::Failed(_)) || !code.is_empty() {
                    last.set(None);
                    state.set(Pending::Idle);
                }
                return;
            }
            if last.with_untracked(|x| x.as_ref() == Some(&code)) {
                return;
            }
            let Some(verify) = source.now(|p| p.verify.clone()) else {
                return;
            };
            last.set(Some(code.clone()));
            let answer = ActionReply::start(state, tries);
            let _ = verify.call(MatrixCodeRequest { code, answer });
        };
        gui::component::on_mounted(check);
        let _check = gui::watch(move || (text(), length()), move |_, _| check());
        let status = move || match result() {
            Pending::Idle => String::new(),
            Pending::Busy(_) => "Checking code".to_owned(),
            Pending::Done(_) => p.with(|p| p.verified_label.clone()),
            Pending::Failed(_) => p.with(|p| p.invalid_message.clone()),
        };
        let _clear = gui::watch(result, move |value, _| {
            if matches!(value, Pending::Failed(_)) {
                field.set_text("");
            }
        });
        let (at, tick) = super::run_check::phase(ok, Duration::from_millis(640), |_, next| *next);
        let progress = move || {
            at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |start| {
                (tick.get().saturating_sub(start).as_secs_f32() / 0.64).clamp(0.0, 1.0)
            })
        };
        let focus = move || field.focus.is_focused();
        column()
            .named("matrix-code")
            .child(
                row()
                    .position(Position::Relative)
                    .flex_wrap(true)
                    .child(each(
                        move || (0..length()).collect::<Vec<_>>(),
                        |i| *i,
                        move |item| {
                            let i = item.key();
                            let glyph = move || text().bytes().nth(i);
                            let (scan, scan_tick) =
                                super::run_check::phase(glyph, Duration::from_millis(110), |_, next| next.is_some());
                            let reveal = move || {
                                scan.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |t| {
                                    (scan_tick.get().saturating_sub(t).as_secs_f32() / 0.11).clamp(0.0, 1.0)
                                })
                            };
                            div()
                                .position(Position::Relative)
                                .aria_hidden(true)
                                .inert(true)
                                .width(30.0)
                                .height(42.0)
                                .margin_left(move || if i > 0 && i == length().div_ceil(2) { 8.0 } else { 0.0 })
                                .radius(move || c.get().radius.sm)
                                .background(move || c.get().inset)
                                .border(1.0)
                                .border_color(move || {
                                    if focus() && text().len() == i {
                                        c.get().accent
                                    } else {
                                        c.get().border
                                    }
                                })
                                .child(
                                    crate::data::parts::canvas(move || {
                                        let t = c.get();
                                        if ok() {
                                            let a = progress();
                                            return matrix_panel(glyph(), 1.0 - a, t.status.green.fg);
                                        }
                                        let color = if matches!(result(), Pending::Failed(_)) {
                                            t.status.red.fg
                                        } else {
                                            t.accent
                                        };
                                        let mut dots = matrix_panel(glyph(), reveal(), color);
                                        if focus() && text().len() == i {
                                            for x in [8.0, 15.0, 22.0] {
                                                dots.push(gui::Path::circle(x, 37.0, 1.5).fill(t.accent));
                                            }
                                        }
                                        dots
                                    })
                                    .width(30.0)
                                    .height(42.0),
                                )
                        },
                    ))
                    .child(
                        text_input(&field)
                            .named("matrix-code-input")
                            .aria_label("Verification code")
                            .read_only(ok)
                            .aria_description("Enter digits. Paste a code or use Backspace to edit.")
                            .font_family(c.mono())
                            .position(Position::Absolute)
                            .left(0.0)
                            .right(0.0)
                            .top(0.0)
                            .bottom(0.0)
                            .text_color(move || c.get().fg.opacity(0.0))
                            .on_key_down(move |e| {
                                if e.key == Key::Named(NamedKey::Escape) && ok() {
                                    state.set(Pending::Idle);
                                    field.set_text("");

                                    true
                                } else {
                                    false
                                }
                            }),
                    ),
            )
            .child(
                row()
                    .child(show(ok, move || {
                        div().child(
                            super::run_check::icon_mark(Icon::Check, 24.0).text_color(move || c.get().status.green.fg),
                        )
                    }))
                    .child(
                        note(status)
                            .named("matrix-code-status")
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite),
                    ),
            )
            .child(dynamic_view(
                move || p.with(|p| p.hint.clone()),
                |part| div().child(part.map(|x| x.render())),
            ))
            .into_element()
    })
    .into_element()
}
