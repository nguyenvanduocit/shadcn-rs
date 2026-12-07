use std::time::{Duration, SystemTime};

use gui::prelude::*;
use gui::{Computed, Div, Signal, Text};
use shadcn::{ButtonSize, ButtonVariant, button};

pub(super) use crate::commerce::parts::windowed;
pub(super) use crate::observability::parts::{col, quiet, row};
use crate::theme::use_chatcn;

pub(super) fn card(name: &'static str) -> Div {
    let c = use_chatcn();
    col(10.0)
        .named(name)
        .width(pct(100.0))
        .padding(14.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
}

pub(super) fn heading(label: impl Fn() -> String + 'static) -> Text {
    let c = use_chatcn();
    gui::text_bound(label)
        .text_size(14.0)
        .font_weight(600)
        .text_color(move || c.get().fg)
}

pub(super) fn button_label(name: &'static str, label: impl Fn() -> String + 'static) -> Div {
    button(ButtonVariant::Outline, ButtonSize::Sm)
        .named(name)
        .child(gui::text_bound(label))
        .into_div()
}

pub(super) fn action(name: &'static str, label: &'static str, run: impl Fn() + 'static) -> Div {
    button_label(name, move || label.to_owned()).on_click(move |_| run())
}

pub(super) fn fraction(used: f64, limit: f64) -> Option<f64> {
    (used.is_finite() && limit.is_finite() && limit > 0.0).then(|| (used / limit).max(0.0))
}

pub(super) fn meter(label: impl Fn() -> String + 'static, value: impl Fn() -> Option<f64> + 'static) -> Div {
    progress(label, value).role(gui::Role::Meter)
}

pub(super) fn progress(label: impl Fn() -> String + 'static, value: impl Fn() -> Option<f64> + 'static) -> Div {
    shadcn::progress(move || value().map_or(f32::NAN, |v| crate::generative_ui::parts::narrow(v.min(1.0) * 100.0)))
        .aria_label(move || Some(label()))
}

pub(super) fn remaining<E: Fn() + Clone + 'static>(
    deadline: Computed<Option<SystemTime>>,
    expire: E,
) -> Signal<Option<u64>> {
    use crate::generative_ui::parts::Timer;
    fn tick(at: SystemTime, timer: Timer, seconds: Signal<Option<u64>>, expire: impl Fn() + Clone + 'static) {
        let left = at.duration_since(gui::clock::wall_time()).unwrap_or_default();
        let rounded = left.as_secs().saturating_add(u64::from(left.subsec_nanos() > 0));
        seconds.set(Some(rounded));
        if left.is_zero() {
            expire();
        } else {
            let delay = if left > Duration::from_secs(3600) {
                Duration::from_secs(60).min(left.saturating_sub(Duration::from_secs(3600)))
            } else {
                Duration::from_secs(1).min(left)
            };
            let again = timer.clone();
            timer.start(delay, move || tick(at, again.clone(), seconds, expire.clone()));
        }
    }

    let timer = Timer::scoped();
    let seconds = Signal::new(deadline.get_untracked().map(|at| {
        at.duration_since(gui::clock::wall_time())
            .map_or(0, |d| d.as_secs().saturating_add(u64::from(d.subsec_nanos() > 0)))
    }));
    let arm = move |at: Option<SystemTime>, timer: &Timer, expire: &E| {
        timer.stop();
        if let Some(at) = at {
            let retry = timer.clone();
            let expire = E::clone(expire);
            timer.start(Duration::ZERO, move || tick(at, retry.clone(), seconds, expire.clone()));
        } else {
            seconds.set(None);
        }
    };
    let first = deadline.get_untracked();
    if first.is_some() {
        arm(first, &timer, &expire);
    }
    let _watch = gui::watch(move || deadline.get(), move |at, _| arm(*at, &timer, &expire));
    seconds
}

pub(super) fn countdown(seconds: u64) -> String {
    if seconds >= 3600 {
        format!("{} h {} m", seconds / 3600, seconds / 60 % 60)
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}
