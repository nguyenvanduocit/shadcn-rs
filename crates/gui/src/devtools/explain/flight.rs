//! Settled observations. Intermediate reports never borrow a later frame's pixels.
use super::{Session, canvas, diff, label, matches_signal};
use crate::image::Pixels;
use crate::inspect::FrameReport;
use crate::reactive::SignalRef;
use std::collections::VecDeque;

const LIMIT: usize = 128 * 1024 * 1024;

#[derive(Default)]
pub(in crate::devtools) struct Flight {
    limit: usize,
    frames: VecDeque<Observation>,
    failure: Option<String>,
}

impl Flight {
    pub(in crate::devtools) fn note(&self, r: &FrameReport, out: &mut String) {
        if self.limit > 0 {
            out.push_str(&events(r));
        }
    }
    pub(in crate::devtools) fn fail(&mut self, why: String) {
        self.limit = 0;
        self.failure = Some(why);
    }
}

struct Observation {
    frame: u64,
    pixels: Pixels,
    damage: Vec<[i32; 4]>,
    events: String,
    tree: String,
    signals: String,
    edges: Vec<(SignalRef, String)>,
}

impl Observation {
    fn bytes(&self) -> usize {
        self.edges.iter().fold(
            self.pixels
                .data()
                .len()
                .saturating_add(self.tree.len())
                .saturating_add(self.signals.len())
                .saturating_add(self.events.len()),
            |sum, (_, line)| {
                sum.saturating_add(line.len())
                    .saturating_add(std::mem::size_of::<(SignalRef, String)>())
            },
        )
    }

    fn show(&self) -> String {
        let mut out = format!(
            "frame {} · damage {:?}\n{}{}{}\n",
            self.frame, self.damage, self.events, self.signals, self.tree
        );
        for (_, line) in &self.edges {
            out.push_str(line);
        }
        out
    }
}

fn probes() -> Result<Vec<crate::reactive::SignalValue>, String> {
    std::panic::catch_unwind(crate::reactive::probes).map_err(|_| "signal debug formatter panicked".into())
}

pub(super) fn fingerprint(s: &Session) -> Result<String, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    fn digest(data: &[u8]) -> u64 {
        let mut h = DefaultHasher::new();
        data.hash(&mut h);
        h.finish()
    }
    let pixels = canvas(s)?;
    let r = s.log.last().ok_or("missing frame")?;
    let tree = crate::devtools::tree(s.scenario.pipeline().frame(), None, None);
    let mut values = DefaultHasher::new();
    for v in probes()? {
        (v.label, v.type_name, v.value, v.subscribers).hash(&mut values);
    }
    Ok(format!(
        "observation frame={} size={}x{} rgba={:016x} tree={:016x} signals={:016x} writes={} chunks={} damage={}",
        r.number,
        pixels.width(),
        pixels.height(),
        digest(pixels.data()),
        digest(tree.as_bytes()),
        values.finish(),
        r.reactive.writes.len(),
        r.painted.len(),
        r.drawn.damage
    ))
}

pub(super) fn events(r: &FrameReport) -> String {
    let mut out = format!("frame {} input {:?}\n", r.number, r.causes);
    for (w, at) in r.reactive.writes.iter().zip(&r.reactive.write_sites) {
        out.push_str(&format!("write {w} #{} at {at}\n", w.id));
    }
    for a in &r.painted {
        out.push_str(&format!("chunk={} recorded={} {}\n", a.chunk, a.recorded, a.bounds));
    }
    out
}

pub(in crate::devtools) fn record(s: &mut Session, interval: String) -> Result<(), String> {
    if s.flight.limit == 0 {
        return Ok(());
    }
    let r = s.log.last().ok_or("no frame")?;
    let p = s.scenario.pipeline();
    let mut edges = Vec::new();
    for (i, n) in p.frame().entries() {
        let keys = crate::paint::paint_keys(n.id);
        for a in p.binding_reads(i) {
            edges.push((
                a.signal,
                format!(
                    "{} #{} via {:?} -> {} {} id={} chunks={keys:?}\n",
                    a.signal,
                    a.signal.id,
                    a.via,
                    a.phase,
                    label(p.frame(), i),
                    n.id.published()
                ),
            ));
        }
    }
    for a in p.whole_reads() {
        edges.push((
            a.signal,
            format!("{} #{} via {:?} -> whole {}\n", a.signal, a.signal.id, a.via, a.phase),
        ));
    }
    let obs = Observation {
        frame: r.number,
        pixels: canvas(s)?,
        damage: s.scenario.observed_damage().to_vec(),
        events: if interval.is_empty() { events(r) } else { interval },
        tree: crate::devtools::tree(p.frame(), None, None),
        signals: probes()?
            .into_iter()
            .map(|v| format!("#{} {}: {}\n", v.id, v.label, v.value))
            .collect(),
        edges,
    };
    let bytes = obs.bytes();
    if bytes > LIMIT {
        s.flight.limit = 0;
        s.scenario.observe_damage(false);
        return Err("flight stopped: sample over 128 MiB".into());
    }
    let frames = &mut s.flight.frames;
    let mut total = frames.iter().fold(bytes, |sum, o| sum.saturating_add(o.bytes()));
    while frames.len() >= s.flight.limit || total > LIMIT {
        let Some(old) = frames.pop_front() else { break };
        total = total.saturating_sub(old.bytes());
    }
    frames.push_back(obs);
    Ok(())
}

pub(super) fn damage(s: &mut Session) -> Result<String, String> {
    let mut it = s.flight.frames.iter().rev();
    let now = it.next().ok_or("start flight first")?;
    let old = it.next().ok_or("need two observations")?;
    if old.frame.checked_add(1) != Some(now.frame) || s.log.last().map(|r| r.number) != Some(now.frame) {
        return Err("need consecutive observations ending at the current frame".into());
    }
    let full = super::render(
        &mut s.scenario.replay_glyphs(),
        &mut super::renderer()?,
        s.scenario.projected(),
    )?;
    super::verify(&now.pixels, &full, "full redraw")?;
    coverage(&old.pixels, &full, &now.damage)
}

fn coverage(old: &Pixels, now: &Pixels, rects: &[[i32; 4]]) -> Result<String, String> {
    let delta = diff(old, now)?;
    for y in 0..now.height() {
        for x in 0..now.width() {
            if old.pixel(x, y) == now.pixel(x, y) {
                continue;
            }
            let (x, y) = (i64::from(x), i64::from(y));
            if !rects
                .iter()
                .any(|&[l, t, r, b]| i64::from(l) <= x && x < i64::from(r) && i64::from(t) <= y && y < i64::from(b))
            {
                return Err(format!("changed pixel outside damage at {x},{y}"));
            }
        }
    }
    Ok(format!("{delta} · covered by {} damage rectangles", rects.len()))
}

pub(super) fn run(s: &mut Session, verb: &str, args: &[String]) -> Result<String, String> {
    let frames = &s.flight.frames;
    let get = |n: &str| {
        let id = n.parse::<u64>().map_err(|_| "expected frame number")?;
        frames
            .iter()
            .find(|o| o.frame == id)
            .ok_or("frame outside flight history")
    };
    match (verb, args) {
        ("flight", [op, n]) if op == "start" => {
            let limit = n.parse::<usize>().map_err(|_| "invalid capacity")?;
            if !(1..=crate::devtools::LOG_FRAMES).contains(&limit) {
                return Err("capacity must be 1..120".into());
            }
            s.flight = Flight {
                limit,
                ..Flight::default()
            };
            s.scenario.observe_damage(true);
            if let Err(why) = record(s, String::new()) {
                s.flight.fail(why.clone());
                s.scenario.observe_damage(false);
                return Err(why);
            }
            Ok(format!("flight active · {limit} samples max"))
        }
        ("flight", [op]) if op == "status" => Ok(format!(
            "active={} samples={} last error={:?}",
            s.flight.limit > 0,
            frames.len(),
            s.flight.failure
        )),
        ("flight", [op]) if op == "stop" || op == "clear" => {
            s.flight.limit = 0;
            s.scenario.observe_damage(false);
            if op == "clear" {
                s.flight.frames.clear()
            }
            Ok(format!("{} samples retained", s.flight.frames.len()))
        }
        ("rewind", [n]) => Ok(get(n)?.show()),
        ("diff", [op, a, b]) if op == "frame" => {
            let (a, b) = (get(a)?, get(b)?);
            Ok(format!(
                "{} · layout tree changed={} · displayed signal values changed={}\n{}{}",
                diff(&a.pixels, &b.pixels)?,
                a.tree != b.tree,
                a.signals != b.signals,
                a.events,
                b.events
            ))
        }
        (_, _) if frames.is_empty() => Err("run flight start N first".into()),
        ("history", [op, q]) if op == "signal" => {
            let mut out = String::new();
            for o in frames {
                out.push_str(&o.events);
                for (signal, line) in &o.edges {
                    if matches_signal(*signal, q) {
                        out.push_str(line)
                    }
                }
                for line in o.signals.lines().filter(|l| {
                    l.starts_with(&format!("{q} "))
                        || l.split_once(' ').is_some_and(|(_, s)| s.starts_with(&format!("{q}:")))
                }) {
                    out.push_str(line);
                    out.push('\n');
                }
            }
            Ok(out)
        }
        ("history" | "bisect", [op, x, y]) if op == "pixel" => {
            let x = x.parse().map_err(|_| "invalid X")?;
            let y = y.parse().map_err(|_| "invalid Y")?;
            let mut first = None;
            let mut out = String::new();
            for o in frames {
                let rgba = o.pixels.pixel(x, y).ok_or("point outside a recorded canvas")?;
                if verb == "bisect" && *first.get_or_insert(rgba) != rgba {
                    return Ok(format!(
                        "first observed change at frame {} {first:?} -> {rgba:?}\n{}",
                        o.frame, o.events
                    ));
                }
                out.push_str(&format!("{rgba:?} · {}", o.events));
            }
            if verb == "bisect" {
                Ok("no observed change".into())
            } else {
                Ok(out)
            }
        }
        _ => Err("invalid history command, see help".into()),
    }
}
