//! The field/input log (ADR-0040, `gui::compositor::input_log`): a log
//! written and parsed back is the same log. "Correct" is
//! `InputLog::write`'s doc: "The log as text, which `Self::parse` reads
//! back the same", and the replay that rests on it (record -> replay equals
//! live needs the text to carry every event exactly).
//!
//! Times are written in milliseconds with six decimals (nanoseconds), so
//! times are generated on whole nanoseconds and compared at that grain; the
//! rest must be equal. Text (key text, commits, preedits, titles, the
//! source) is drawn from any Unicode scalar values, quotes, backslashes and
//! control characters included.

#![expect(
    clippy::as_conversions,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "a test harness: small numbers, a failure is a failed test"
)]

mod common;

use ephyra::{BoxGen, Config, GenExt, check, gens};
use gui::Preedit;
use gui::compositor::WheelPhase;
use gui::compositor::input_log::{
    Event, FieldFacts, Header, InputLog, Observation, Observed, Phase, Platform, Stamped, WheelDelta,
};
use gui::events::{Key, Modifiers, NamedKey};
use gui::layer::PointerButton;

fn text() -> BoxGen<String> {
    gens::frequency(vec![
        (3, gens::string_len(gens::alphanumeric(), 0..=6).boxed()),
        (2, gens::string_len(gens::char(), 0..=6).boxed()),
        (
            1,
            gens::string_len(
                gens::pick_from(vec![
                    ' ', '"', '\\', '\n', '\r', '\t', '#', '\u{0}', '\u{2028}', '\u{a0}', '-',
                ]),
                0..=4,
            )
            .boxed(),
        ),
    ])
    .boxed()
}

fn coord() -> BoxGen<f32> {
    gens::frequency(vec![
        (4, gens::int(-50i32..=900).map(|v| v as f32 / 4.0).boxed()),
        (1, gens::f32_bits().filter("finite", |v: &f32| v.is_finite()).boxed()),
    ])
    .boxed()
}

/// Whole nanoseconds, as seconds.
fn time() -> BoxGen<f64> {
    gens::int(0u64..=10_000_000_000).map(|ns| ns as f64 / 1e9).boxed()
}

#[derive(Clone, Debug, ephyra::Arbitrary)]
enum EvG {
    Left,
    Blur,
    Primary(bool),
    Moved(#[ephyra(gen = coord())] f32, #[ephyra(gen = coord())] f32),
    Button(#[ephyra(gen = gens::int(0u16..=9))] u16),
    Wheel(
        bool,
        #[ephyra(gen = coord())] f32,
        #[ephyra(gen = coord())] f32,
        #[ephyra(gen = gens::int(0usize..=8))] usize,
    ),
    Mods(bool, bool, bool, bool),
    KeyChar(
        #[ephyra(gen = text())] String,
        #[ephyra(gen = gens::option(text()))] Option<String>,
        bool,
    ),
    KeyNamed(#[ephyra(gen = gens::int(0usize..=5))] usize, bool),
    Dead(#[ephyra(gen = gens::option(gens::char()))] Option<char>),
    Preedit(
        #[ephyra(gen = text())] String,
        #[ephyra(gen = gens::option((gens::int(0usize..=9), gens::int(0usize..=9))))] Option<(usize, usize)>,
    ),
    Commit(#[ephyra(gen = text())] String),
    Touch(
        #[ephyra(gen = gens::int(0u64..=u64::MAX))] u64,
        bool,
        #[ephyra(gen = gens::int(0usize..=3))] usize,
        #[ephyra(gen = coord())] f32,
        #[ephyra(gen = coord())] f32,
    ),
}

const PHASES: [WheelPhase; 9] = [
    WheelPhase::None,
    WheelPhase::Touched,
    WheelPhase::Began,
    WheelPhase::Changed,
    WheelPhase::Ended,
    WheelPhase::Cancelled,
    WheelPhase::MomentumBegan,
    WheelPhase::Momentum,
    WheelPhase::MomentumEnded,
];

const NAMED: [NamedKey; 6] = [
    NamedKey::Enter,
    NamedKey::Tab,
    NamedKey::Space,
    NamedKey::Backspace,
    NamedKey::ArrowLeft,
    NamedKey::Escape,
];

fn event(e: &EvG) -> Event {
    match e.clone() {
        EvG::Left => Event::Left,
        EvG::Blur => Event::Blur,
        EvG::Primary(d) => Event::Primary(d),
        EvG::Moved(x, y) => Event::Moved(x, y),
        EvG::Button(n) => Event::ButtonDown(match n {
            0 => PointerButton::Secondary,
            1 => PointerButton::Middle,
            n => PointerButton::Other(n),
        }),
        EvG::Wheel(lines, x, y, p) => Event::Wheel {
            delta: if lines {
                WheelDelta::Lines(x, y)
            } else {
                WheelDelta::Pixels(x, y)
            },
            phase: PHASES[p],
        },
        EvG::Mods(shift, control, alt, command) => Event::Modifiers(
            Modifiers::default()
                .shift(shift)
                .control(control)
                .alt(alt)
                .command(command),
        ),
        EvG::KeyChar(c, text, repeat) => Event::Key {
            key: Key::Character(c.as_str().into()),
            text,
            repeat,
        },
        EvG::KeyNamed(k, repeat) => Event::Key {
            key: Key::Named(NAMED[k]),
            text: None,
            repeat,
        },
        EvG::Dead(c) => Event::Key {
            key: Key::Dead(c),
            text: None,
            repeat: false,
        },
        EvG::Preedit(text, cursor) => Event::Preedit(Preedit::default().text(text).cursor(cursor)),
        EvG::Commit(t) => Event::Commit(t),
        EvG::Touch(id, pen, p, x, y) => Event::Touch {
            id,
            pen,
            phase: [Phase::Started, Phase::Moved, Phase::Ended, Phase::Cancelled][p],
            x,
            y,
        },
    }
}

#[derive(Clone, Debug, ephyra::Arbitrary)]
enum ObsG {
    Committed,
    Aborted,
    Diverted,
    Restored,
    Uncommitted,
    Settled,
    Grant(#[ephyra(gen = gens::option(time()))] Option<f64>),
    Drawn(
        #[ephyra(gen = gens::int(0u64..=u64::MAX))] u64,
        #[ephyra(gen = gens::option(time()))] Option<f64>,
    ),
    Submitted(#[ephyra(gen = gens::int(0u64..=u64::MAX))] u64),
    PresentPending(#[ephyra(gen = gens::int(0u64..=99))] u64),
    Offscreen(#[ephyra(gen = gens::int(0u64..=u64::MAX))] u64),
    Mail(
        #[ephyra(gen = gens::int(0u64..=u64::MAX))] u64,
        #[ephyra(gen = gens::int(0u64..=99))] u64,
    ),
    Seen(#[ephyra(gen = gens::option(gens::int(0u64..=99)))] Option<u64>),
    Frame(
        #[ephyra(gen = gens::int(0u64..=99))] u64,
        #[ephyra(gen = gens::int(0u64..=u64::MAX))] u64,
    ),
}

fn observation(o: &ObsG) -> Observation {
    match *o {
        ObsG::Committed => Observation::Committed,
        ObsG::Aborted => Observation::Aborted,
        ObsG::Diverted => Observation::Diverted,
        ObsG::Restored => Observation::Restored,
        ObsG::Uncommitted => Observation::Uncommitted,
        ObsG::Settled => Observation::Settled,
        ObsG::Grant(t) => Observation::Grant(t),
        ObsG::Drawn(n, t) => Observation::Drawn(n, t),
        ObsG::Submitted(n) => Observation::Submitted(n),
        ObsG::PresentPending(n) => Observation::PresentPending(n),
        ObsG::Offscreen(n) => Observation::Offscreen(n),
        ObsG::Mail(a, b) => Observation::Mail(a, b),
        ObsG::Seen(n) => Observation::Seen(n),
        ObsG::Frame(n, d) => Observation::Frame(n, d),
    }
}

#[derive(Clone, Debug, ephyra::Arbitrary)]
struct LogG {
    #[ephyra(gen = gens::int(0usize..=4))]
    platform: usize,
    #[ephyra(gen = gens::int(0u32..=5000))]
    width: u32,
    #[ephyra(gen = gens::int(0u32..=5000))]
    height: u32,
    #[ephyra(gen = gens::pick_from(vec![1.0f32, 1.25, 1.5, 2.0, 3.0, 0.1]))]
    scale: f32,
    /// One line of provenance, as a recorder writes it.
    #[ephyra(gen = gens::string_len(gens::alphanumeric(), 0..=8))]
    source: String,
    #[ephyra(gen = gens::vec((time(), ephyra::any::<EvG>())).len(0..=12))]
    events: Vec<(f64, EvG)>,
    /// (after which event, time, what), sorted by `after` before use.
    #[ephyra(gen = gens::vec((gens::int(0usize..=12), time(), ephyra::any::<ObsG>())).len(0..=6))]
    observed: Vec<(usize, f64, ObsG)>,
    /// A version 3 log: its flags.
    #[ephyra(gen = gens::option((gens::bool(), gens::bool(), gens::bool(), gens::bool())))]
    field: Option<(bool, bool, bool, bool)>,
}

fn build(g: &LogG) -> InputLog {
    let events: Vec<Stamped> = g
        .events
        .iter()
        .map(|(at, e)| Stamped {
            at: *at,
            event: event(e),
        })
        .collect();
    let mut observed: Vec<Observed> = g
        .observed
        .iter()
        .map(|(after, at, o)| Observed {
            after: (*after).min(events.len()),
            at: *at,
            what: observation(o),
        })
        .collect();
    observed.sort_by_key(|o| o.after);
    InputLog {
        header: Header {
            platform: [
                Platform::MacOs,
                Platform::Windows,
                Platform::Wayland,
                Platform::X11,
                Platform::Other,
            ][g.platform],
            size: (g.width, g.height),
            scale: g.scale,
            source: g.source.clone(),
        },
        events,
        observed,
        field: g.field.map(|(lossy, truncated, cut, clean)| FieldFacts {
            lossy,
            truncated,
            cut,
            clean,
            ..FieldFacts::default()
        }),
    }
}

/// The log with every time rounded to whole nanoseconds.
fn grained(mut log: InputLog) -> InputLog {
    let ns = |t: f64| (t * 1e9).round() / 1e9;
    for e in &mut log.events {
        e.at = ns(e.at);
    }
    for o in &mut log.observed {
        o.at = ns(o.at);
        o.what = match o.what {
            Observation::Grant(Some(t)) => Observation::Grant(Some(ns(t))),
            Observation::Drawn(n, Some(t)) => Observation::Drawn(n, Some(ns(t))),
            w => w,
        };
    }
    log
}

fn round_trip(g: &LogG) {
    let log = build(g);
    let text = log.write();
    let back = InputLog::parse(&text).unwrap_or_else(|e| panic!("its own text does not parse: {e}\n{text}"));
    // Debug compares floats by their rendering, so a NaN equals itself.
    assert_eq!(
        format!("{:?}", grained(back.clone())),
        format!("{:?}", grained(log)),
        "read back differently from:\n{text}"
    );
    assert_eq!(back.write(), text, "the text is not a fixed point");
}

#[test]
fn an_input_log_written_reads_back_the_same() {
    let config = Config::default().name("input_log_round_trip").tests(5_000);
    common::done(&check(&config, ephyra::any::<LogG>(), |g: LogG| round_trip(&g)));
}
