//! SMPTE frame labels and frame-accurate time entry.
use super::parts::{clamp, col, key_step, local, row};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{DragPhase, Interaction, NamedKey, Role, Signal, ValueRange};
/// Supported media frame rates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FrameRate {
    /// The f24 case.
    #[default]
    F24,
    /// The f23976 case.
    F23976,
    /// The f25 case.
    F25,
    /// The f2997 case.
    F2997,
    /// The f30 case.
    F30,
    /// The f50 case.
    F50,
    /// The f5994 case.
    F5994,
    /// The f60 case.
    F60,
}
/// Readout chrome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimecodeVariant {
    /// The field case.
    #[default]
    Field,
    /// The plain case.
    Plain,
}
/// Readout size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimecodeSize {
    /// The md case.
    #[default]
    Md,
    /// The sm case.
    Sm,
    /// The lg case.
    Lg,
}
/// Inputs for [`timecode`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TimecodeProps {
    /// The value for this configuration.
    pub value: Option<f64>,
    /// Initial value when uncontrolled.
    pub default_value: f64,
    /// Callback invoked for value change.
    pub on_value_change: Option<gui::Callback<f64>>,
    /// Callback invoked for value commit.
    pub on_value_commit: Option<gui::Callback<f64>>,
    /// Frame rate used for time conversion.
    pub fps: FrameRate,
    /// The drop frame for this configuration.
    pub drop_frame: bool,
    /// The max for this configuration.
    pub max: Option<f64>,
    /// The editable for this configuration.
    pub editable: bool,
    /// The variant for this configuration.
    pub variant: TimecodeVariant,
    /// The size for this configuration.
    pub size: TimecodeSize,
    /// Whether to show the rate.
    pub show_rate: bool,
    /// Whether input is disabled.
    pub disabled: bool,
}
impl Default for TimecodeProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: Default::default(),
            on_value_commit: Default::default(),
            fps: Default::default(),
            drop_frame: Default::default(),
            max: Default::default(),
            editable: true,
            variant: Default::default(),
            size: Default::default(),
            show_rate: Default::default(),
            disabled: Default::default(),
        }
    }
}
impl TimecodeProps {
    setters!(value: Option<f64>, default_value: f64, fps: FrameRate, drop_frame: bool, max: Option<f64>, editable: bool, variant: TimecodeVariant, size: TimecodeSize, show_rate: bool, disabled: bool);
    /// Set the handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_value_commit(mut self, handler: impl Fn(f64) + 'static) -> Self {
        self.on_value_commit = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the timecode.
pub fn timecode<M>(props: impl IntoValue<TimecodeProps, M>) -> Element {
    let props: Value<TimecodeProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (value, set) = local(data.with_untracked(|p| p.default_value), move || data.with(|p| p.value));
        let fps = move || data.with(|p| p.fps);
        let df = move || data.with(|p| p.drop_frame);
        let max = move || data.with(|p| p.max).unwrap_or(359_999.0);
        let current = move || clamp(value(), 0.0, max());
        let draft = Signal::new(String::new());
        let interaction = Interaction::new();
        let allowed = move || data.with(|p| p.editable && !p.disabled && p.variant == TimecodeVariant::Field);
        let label = move || to_timecode(seconds_to_frame(current(), fps()), fps(), df());
        let write = move |seconds: f64, commit: bool| {
            if !gui::untrack(allowed) {
                return;
            }
            let fps = gui::untrack(fps);
            let max = gui::untrack(max);
            let frame = seconds_to_frame(clamp(seconds, 0.0, max), fps).min(seconds_to_frame(max, fps));
            let next = clamp(frame_to_seconds(frame, fps), 0.0, max);
            set(next, latest.now(|p| p.on_value_change.clone()));
            if commit && let Some(f) = latest.now(|p| p.on_value_commit.clone()) {
                f.call(next);
            }
        };
        let anchor = Signal::new(None::<(f32, f64)>);
        let on_key = move |e: &gui::KeyEvent| {
            if !gui::untrack(allowed) {
                return false;
            }
            if e.is(NamedKey::Escape) {
                draft.set(String::new());
                return true;
            }
            if e.is(NamedKey::Backspace) && !draft.with_untracked(String::is_empty) {
                draft.update(|s| {
                    s.pop();
                });
                return true;
            }
            if e.is(NamedKey::Enter) {
                let typed = draft.get_untracked();
                let fps = gui::untrack(fps);
                if let Some(seconds) = parse_entry(&typed, gui::untrack(current), fps, gui::untrack(df)) {
                    write(seconds, true);
                    draft.set(String::new());
                    return true;
                }
            }
            if let Some(ch) = e.text.as_deref().filter(|ch| ch.len() == 1)
                && (ch.bytes().all(|b| b.is_ascii_digit())
                    || ((ch == "+" || ch == "-") && draft.with_untracked(String::is_empty)))
            {
                draft.update(|s| {
                    if s.len() < 10 {
                        s.push_str(ch);
                    }
                });
                return true;
            }
            let at = gui::untrack(current);
            let step = frame_to_seconds(1, gui::untrack(fps));
            if let Some(next) = key_step(e, at, 0.0, gui::untrack(max), step, 1.0, 10.0) {
                draft.set(String::new());
                write(next, true);
                true
            } else {
                false
            }
        };
        let fields = move || {
            row(2.0)
                .named("timecode-field")
                .role(Role::SpinButton)
                .aria_label("Timecode")
                .focusable()
                .interaction(interaction)
                .ring(move || interaction.focus_visible().then(|| Ring::new(1.0, c.get().accent)))
                .aria_value_range(move || {
                    ValueRange::default()
                        .min(0.0)
                        .max(frame_count(seconds_to_frame(max(), fps())))
                        .now(Some(frame_count(seconds_to_frame(current(), fps()))))
                        .text(Some(if draft.with(String::is_empty) {
                            spoken(seconds_to_frame(current(), fps()), fps(), df())
                        } else {
                            format!("Entered {}", draft.get())
                        }))
                })
                .on_key_down(on_key)
                .children([0_u8, 1, 2, 3].map(|field| {
                    gui::div()
                        .padding(3.0)
                        .child(gui::text_bound(move || {
                            if field == 0 && !draft.with(String::is_empty) {
                                return draft.get();
                            }
                            if !draft.with(String::is_empty) {
                                return String::new();
                            }
                            let text = label();
                            let part = text.split([':', ';']).nth(usize::from(field)).unwrap_or_default();
                            if field == 0 {
                                part.to_owned()
                            } else {
                                format!(
                                    "{}{part}",
                                    if field == 3 && df() && fps().dropped() > 0 {
                                        ';'
                                    } else {
                                        ':'
                                    }
                                )
                            }
                        }))
                        .on_drag(move |e| match e.phase {
                            DragPhase::Start => anchor.set(Some((e.x, gui::untrack(current)))),
                            DragPhase::Cancel => anchor.set(None),
                            DragPhase::Move | DragPhase::End => {
                                let Some((x, at)) = anchor.get_untracked() else { return };
                                let dx = e.x - x;
                                if dx.abs() >= 3.0 {
                                    if e.phase == DragPhase::Move {
                                        gui::interact::claim_press();
                                    }
                                    let unit = match field {
                                        0 => 3600.0,
                                        1 => 60.0,
                                        2 => 1.0,
                                        _ => frame_to_seconds(1, gui::untrack(fps)),
                                    };
                                    write(at + (f64::from(dx) / 4.0).trunc() * unit, e.phase == DragPhase::End);
                                }
                                if e.phase == DragPhase::End {
                                    anchor.set(None);
                                }
                            }
                        })
                }))
        };
        col(2.0)
            .named("timecode")
            .font_family(c.mono())
            .text_size(move || match data.with(|p| p.size) {
                TimecodeSize::Sm => 12.0,
                TimecodeSize::Md => 15.0,
                TimecodeSize::Lg => 22.0,
            })
            .child(show(allowed, fields))
            .child(show(move || !allowed(), move || gui::text_bound(label)))
            .child(show(
                move || data.with(|p| p.show_rate),
                move || {
                    gui::text_bound(move || {
                        format!(
                            "{}{}",
                            fps().label(),
                            if df() && fps().dropped() > 0 { " DF" } else { "" }
                        )
                    })
                },
            ))
    })
    .into_element()
}

impl FrameRate {
    /// Exact numerator and denominator.
    #[must_use]
    pub const fn rational(self) -> (u32, u32) {
        match self {
            Self::F23976 => (24_000, 1001),
            Self::F2997 => (30_000, 1001),
            Self::F5994 => (60_000, 1001),
            Self::F24 => (24, 1),
            Self::F25 => (25, 1),
            Self::F30 => (30, 1),
            Self::F50 => (50, 1),
            Self::F60 => (60, 1),
        }
    }
    /// Provide nominal handling for timecode props.
    pub(super) const fn nominal(self) -> u64 {
        match self {
            Self::F23976 | Self::F24 => 24,
            Self::F2997 | Self::F30 => 30,
            Self::F5994 | Self::F60 => 60,
            Self::F25 => 25,
            Self::F50 => 50,
        }
    }
    const fn dropped(self) -> u64 {
        match self {
            Self::F2997 => 2,
            Self::F5994 => 4,
            _ => 0,
        }
    }
    /// Provide label handling for timecode props.
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::F23976 => "23.976",
            Self::F24 => "24",
            Self::F25 => "25",
            Self::F2997 => "29.97",
            Self::F30 => "30",
            Self::F50 => "50",
            Self::F5994 => "59.94",
            Self::F60 => "60",
        }
    }
}
fn frame_count(frame: u64) -> f64 {
    crate::observability::parts::fd64(frame)
}
/// Nearest frame to a point in seconds.
#[must_use]
pub fn seconds_to_frame(seconds: f64, rate: FrameRate) -> u64 {
    let (n, d) = rate.rational();
    crate::observability::parts::round_count(super::parts::positive(seconds) * f64::from(n) / f64::from(d))
}
/// Presentation time of a frame.
#[must_use]
pub fn frame_to_seconds(frame: u64, rate: FrameRate) -> f64 {
    let (n, d) = rate.rational();
    frame_count(frame) * f64::from(d) / f64::from(n)
}
fn components(frame: u64, rate: FrameRate, drop: bool) -> (u64, u64, u64, u64) {
    let nominal = rate.nominal();
    let skipped = if drop { rate.dropped() } else { 0 };
    let per_min = nominal.saturating_mul(60).saturating_sub(skipped);
    let per_ten = nominal.saturating_mul(600).saturating_sub(skipped.saturating_mul(9));
    let remainder = frame % per_ten;
    let extra = (frame / per_ten)
        .saturating_mul(9)
        .saturating_add(remainder.saturating_sub(skipped) / per_min);
    let label = frame.saturating_add(extra.saturating_mul(skipped));
    (
        label / nominal / 3600,
        label / nominal / 60 % 60,
        label / nominal % 60,
        label % nominal,
    )
}
/// Format a frame as a SMPTE label, without wrapping hours at 24.
#[must_use]
pub fn to_timecode(frame: u64, rate: FrameRate, drop: bool) -> String {
    let (h, m, s, f) = components(frame, rate, drop);
    let sep = if drop && rate.dropped() > 0 { ';' } else { ':' };
    format!("{h:02}:{m:02}:{s:02}{sep}{f:02}")
}
/// Decode a label. Reject skipped labels and out-of-range components.
#[must_use]
pub fn from_timecode(label: &str, rate: FrameRate, drop: bool) -> Option<u64> {
    let mut split = label.split([':', ';']);
    let h = split.next()?.parse::<u64>().ok()?;
    let m = split.next()?.parse::<u64>().ok()?;
    let s = split.next()?.parse::<u64>().ok()?;
    let f = split.next()?.parse::<u64>().ok()?;
    if split.next().is_some() || m >= 60 || s >= 60 || f >= rate.nominal() {
        return None;
    }
    let skipped = if drop { rate.dropped() } else { 0 };
    let minutes = h.checked_mul(60)?.checked_add(m)?;
    if minutes % 10 != 0 && s == 0 && f < skipped {
        return None;
    }
    let label = minutes
        .checked_mul(60)?
        .checked_add(s)?
        .checked_mul(rate.nominal())?
        .checked_add(f)?;
    label.checked_sub(minutes.checked_sub(minutes / 10)?.checked_mul(skipped)?)
}
fn parse_entry(text: &str, at: f64, fps: FrameRate, drop: bool) -> Option<f64> {
    let digits = text.trim_start_matches(['+', '-']);
    let n = digits.parse::<u64>().ok()?;
    let label = format!(
        "{:02}:{:02}:{:02}:{:02}",
        n / 1_000_000,
        n / 10_000 % 100,
        n / 100 % 100,
        n % 100
    );
    let time = frame_to_seconds(from_timecode(&label, fps, drop)?, fps);
    Some(if text.starts_with('-') {
        at - time
    } else if text.starts_with('+') {
        at + time
    } else {
        time
    })
}
fn spoken(frame: u64, fps: FrameRate, drop: bool) -> String {
    let (h, m, s, f) = components(frame, fps, drop);
    format!("{h} hours, {m} minutes, {s} seconds, {f} frames")
}
