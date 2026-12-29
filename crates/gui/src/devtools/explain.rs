//! Read-only inspection of tracked bindings and GPU omission experiments.
//! A write and a repaint in one report need not have caused each other.

use super::{FrameLog, Pipeline, Session, Target, label, ms, node_of};
use crate::gpu::GpuRenderer;
use crate::image::Pixels;
use crate::reactive::SignalRef;
use crate::scene::{Display, Item, Renderer, Scene};
use crate::text::Glyphs;
use std::collections::BTreeSet;
use std::sync::Arc;

mod flight;
mod fragments;
pub(super) use flight::{Flight, record};

pub(super) fn diagnose(t: &dyn Target, log: &FrameLog, verb: &str, args: &[String]) -> Result<String, String> {
    let [op, sel] = args else {
        return Err("expected a subject and selector".into());
    };
    let f = t.frame();
    let i = node_of(f, t.presented(), sel)?;
    let n = f.node(i).ok_or("node gone")?;
    let mut out = describe(t.inspection(), i, log);
    if verb == "diagnose" && op == "click" {
        let handler = super::clicked_for(f, i).map(|a| label(f, a));
        out.push_str(&format!(
            "disabled={} enabled click handler={handler:?}\n",
            f.behaviour(i).is_some_and(|b| b.disabled)
        ));
        match super::point_of(t, sel) {
            Ok(super::Aim::At(x, y, why)) => {
                let route =
                    crate::interact::hit_presented(f, t.presented(), x, y).and_then(|h| super::clicked_for(f, h));
                out.push_str(&format!(
                    "{why} · same enabled click handler={}\n{}",
                    route.is_some() && route == super::clicked_for(f, i),
                    super::at(f, t.presented(), x, y)
                ));
            }
            Ok(super::Aim::Wait(why)) => out.push_str(&format!("unsettled: {why}")),
            Err(why) => out.push_str(&format!("blocked: {why}")),
        }
        return Ok(out);
    }
    if !matches!(
        (verb, op.as_str()),
        ("why", "layout" | "rerender") | ("why-not", "repaint")
    ) {
        return Err("unknown diagnostic, see help".into());
    }
    let r = log.last().ok_or("no frame")?;
    let keys = crate::paint::paint_keys(n.id);
    let reads = t.inspection().binding_reads(i);
    let writes = r
        .reactive
        .writes
        .iter()
        .filter(|w| reads.iter().any(|a| a.signal.id == w.id))
        .count();
    let changes: Vec<_> = r
        .diff
        .changes
        .iter()
        .filter(|c| c.id == n.id)
        .map(|c| &c.change)
        .collect();
    let painted: Vec<_> = r.painted.iter().filter(|a| keys.contains(&a.chunk)).collect();
    let status = if painted.iter().any(|a| a.recorded) {
        "re-recorded"
    } else if !painted.is_empty() {
        "property change only"
    } else if reads.is_empty() {
        "no tracked binding evidence"
    } else if writes == 0 {
        "no matching writes in this frame"
    } else {
        "write observed without a recorded paint; check computed equality and invalidation"
    };
    out.push_str(&format!(
        "frame {} {:?} · {writes} writes matching current bindings · changes={changes:?} · {status}\n{}",
        r.number,
        r.causes,
        flight::events(r)
    ));
    Ok(out)
}

fn matches_signal(s: SignalRef, query: &str) -> bool {
    if let Some(id) = query.strip_prefix('#') {
        id.parse::<u64>() == Ok(s.id)
    } else {
        s.label == Some(query)
    }
}

fn describe(p: &Pipeline, i: usize, log: &FrameLog) -> String {
    let frame = p.frame();
    let Some(n) = frame.node(i) else { return String::new() };
    let mut out = format!("{} id={}\n", label(frame, i), n.id.published());
    for edge in p.binding_reads(i) {
        let via = edge.via.map_or_else(String::new, |id| format!(" via computed #{id}"));
        out.push_str(&format!(
            "  {} reads {} #{}{via}\n",
            edge.phase, edge.signal, edge.signal.id
        ));
    }
    let keys = crate::paint::paint_keys(n.id);
    for (role, id) in ["body", "overlay", "thumb"].into_iter().zip(keys) {
        if let Some((number, r)) = log
            .reports()
            .rev()
            .find_map(|f| f.painted.iter().find(|r| r.chunk == id).map(|r| (f.number, r)))
        {
            let op = if r.recorded { "recorded" } else { "property" };
            out.push_str(&format!("  {role} chunk={id} last {op} frame={number} {}\n", r.bounds));
        }
    }
    out
}

fn readers(p: &Pipeline, q: &str) -> Vec<usize> {
    p.frame()
        .entries()
        .filter_map(|(i, _)| {
            p.binding_reads(i)
                .iter()
                .any(|edge| matches_signal(edge.signal, q))
                .then_some(i)
        })
        .collect()
}

fn signal(p: &Pipeline, log: &FrameLog, q: &str) -> String {
    let mut out = format!("signal {q} · current tracked readers and logged writes\n");
    let mut ids = BTreeSet::new();
    for f in log.reports() {
        for &s in &f.reactive.writes {
            if matches_signal(s, q) {
                ids.insert(s.id);
                out.push_str(&format!("  frame={} wrote {s} #{} · {}\n", f.number, s.id, f.drawn));
            }
        }
    }
    for edge in p.whole_reads().into_iter().filter(|e| matches_signal(e.signal, q)) {
        let s = edge.signal;
        ids.insert(s.id);
        let via = edge.via.map_or_else(String::new, |id| format!(" via computed #{id}"));
        out.push_str(&format!("  whole frame {} reads {s} #{}{via}\n", edge.phase, s.id));
    }
    let nodes = readers(p, q);
    for &i in &nodes {
        for edge in p.binding_reads(i) {
            let s = edge.signal;
            if matches_signal(s, q) {
                ids.insert(s.id);
            }
        }
        out.push_str(&describe(p, i, log));
    }
    if ids.len() > 1 {
        out.push_str("multiple identities, select #ID to narrow\n");
    }
    out.push_str(&format!(
        "{} current nodes with tracked reads (excludes mounts without trackers)",
        nodes.len()
    ));
    out
}

pub(super) fn report(t: &dyn Target, log: &FrameLog, args: &[String]) -> Result<String, String> {
    match args {
        [op, q] if op == "signal" => return Ok(signal(t.inspection(), log, q)),
        [op, q] if op == "node" => return Ok(describe(t.inspection(), node_of(t.frame(), t.presented(), q)?, log)),
        _ => {}
    }
    let (op, r) = match args {
        [op] => (op, log.last()),
        [op, n] => {
            let number = n.parse::<u64>().map_err(|_| "expected a frame number")?;
            (op, log.reports().rev().find(|f| f.number == number))
        }
        _ => return Err("explain needs a subject, see help".into()),
    };
    let r = r.ok_or("frame outside the retained log")?;
    match op.as_str() {
        "frame" | "redraw" => {
            let mut out = if op == "frame" {
                r.to_string()
            } else {
                format!("frame {} · {} · {}", r.number, r.paint, r.drawn)
            };
            for entry in &r.record.entries {
                let k = entry.key;
                let why = if k.why.kind() == crate::profile::CauseKind::Signal {
                    match crate::profile::wire::name_of(k.why) {
                        Some(crate::profile::site::Name::Label(label)) => format!("signal {label}"),
                        Some(crate::profile::site::Name::At(at)) => format!("signal at {at}"),
                        None => "signal (unresolved)".to_owned(),
                    }
                } else {
                    format!("{:?} #{}", k.why.kind(), k.why.id())
                };
                out.push_str(&format!(
                    "\n  site={} {:?} {:?} count={} unchanged={} root={why}",
                    k.site.raw(),
                    k.phase,
                    k.op,
                    entry.count,
                    entry.unchanged
                ));
            }
            for a in &r.painted {
                out.push_str(&format!(
                    "\n  chunk={} {} {}",
                    a.chunk,
                    if a.recorded { "recorded" } else { "property" },
                    a.bounds
                ));
            }
            Ok(out)
        }
        "latency" => Ok(format!(
            "frame {} · UI {} · build {} layout {} paint {} · display time unobserved",
            r.number,
            ms(r.timings.total()),
            ms(r.timings.build),
            ms(r.timings.layout),
            ms(r.timings.paint)
        )),
        "allocation" => Ok(format!(
            "frame {} · allocations on thread {:?} in process {:?} · build {:?} record {:?} commit {:?} · buffer upload {} bytes",
            r.number,
            r.footprint.thread.map(|a| a.allocations),
            r.footprint.heap.map(|a| a.allocations),
            r.footprint.built.map(|a| a.allocations),
            r.footprint.recorded.map(|a| a.allocations),
            r.footprint.committed.map(|a| a.allocations),
            r.drawn.uploaded
        )),
        _ => Err("unknown explain subject, see help".into()),
    }
}

pub(super) struct Checkpoint {
    glyphs: Glyphs,
    frame: u64,
    scene: Scene,
    pixels: Pixels,
}

fn diff(a: &Pixels, b: &Pixels) -> Result<String, String> {
    if (a.width(), a.height()) != (b.width(), b.height()) {
        return Err(format!(
            "incomparable canvas sizes {}x{} and {}x{}",
            a.width(),
            a.height(),
            b.width(),
            b.height()
        ));
    }
    let mut count = 0_u64;
    let mut first = None;
    let (mut left, mut top, mut right, mut bottom) = (a.width(), a.height(), 0, 0);
    let width = usize::try_from(a.width()).map_err(|_| "invalid width")?;
    let (old, _) = a.data().as_chunks::<4>();
    let (new, _) = b.data().as_chunks::<4>();
    for (i, (before, after)) in old.iter().zip(new).enumerate() {
        if before == after {
            continue;
        }
        let x = u32::try_from(i.checked_rem(width).ok_or("zero width")?).map_err(|_| "pixel x overflow")?;
        let y = u32::try_from(i.checked_div(width).ok_or("zero width")?).map_err(|_| "pixel y overflow")?;
        first.get_or_insert_with(|| format!("({x},{y}) {before:?} -> {after:?}"));
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
        count = count.saturating_add(1);
    }
    Ok(first.map_or_else(
        || "0 changed pixels".to_owned(),
        |first| format!("{count} changed pixels · inclusive bounds ({left},{top})..({right},{bottom}) · first {first}"),
    ))
}

fn verify(a: &Pixels, b: &Pixels, what: &str) -> Result<String, String> {
    if a.width() == b.width() && a.height() == b.height() && a.data() == b.data() {
        Ok(format!("{what} · {}x{} identical RGBA8", a.width(), a.height()))
    } else {
        Err(format!("{what} mismatch · {}", diff(a, b)?))
    }
}

fn renderer() -> Result<GpuRenderer, String> {
    GpuRenderer::headless().map_err(|e| e.to_string())
}

fn render(glyphs: &mut Glyphs, gpu: &mut GpuRenderer, scene: &Scene) -> Result<Pixels, String> {
    // A diagnostic must never deliver an extra answer to application code.
    if scene
        .items()
        .any(|i| matches!(i, Item::Data(data) if data.readback.is_some()))
    {
        return Err("cannot replay a scene with application readback callbacks".into());
    }
    gpu.capture(scene, None, glyphs)
        .ok_or_else(|| "GPU scene replay failed".to_owned())
}

fn canvas(s: &Session) -> Result<Pixels, String> {
    s.scenario
        .retained_pixels()
        .ok_or_else(|| "no retained GPU canvas".to_owned())
}

fn kind(item: &Item) -> &'static str {
    match item {
        Item::Rect { .. } => "rect",
        Item::RoundedRect { .. } => "rounded rect",
        Item::Band { .. } => "band",
        Item::Superellipse { .. } => "superellipse",
        Item::Shadow { .. } => "shadow",
        Item::Gradient { .. } => "gradient",
        Item::Glyph { .. } => "glyph",
        Item::Icon { .. } => "icon",
        Item::Image { .. } => "image",
        Item::Backdrop { .. } => "backdrop",
        Item::Blended { .. } => "blend",
        Item::Path { .. } => "path",
        Item::TextThrough { .. } => "text through",
        Item::Data(_) => "data",
        Item::World(_) => "world",
    }
}

fn pixel(s: &mut Session, x: u32, y: u32, start: usize, count: usize) -> Result<String, String> {
    let mut scene = s.scenario.projected().clone();
    let original = canvas(s)?;
    let value = original.pixel(x, y).ok_or("outside the physical canvas")?;
    let mut gpu = renderer()?;
    let mut glyphs = s.scenario.replay_glyphs();
    let baseline = render(&mut glyphs, &mut gpu, &scene)?;
    verify(&original, &baseline, "retained vs replay")?;
    let mut out = format!(
        "pixel ({x},{y}) RGBA8 {value:?} · scale {} · single draw omissions, front first\n",
        scene.scale
    );
    let mut draws = Vec::new();
    let mut total = 0_usize;
    for (ci, c) in scene.chunks.iter().enumerate().rev() {
        for i in (0..c.display.items.len()).rev() {
            if total >= start && draws.len() < count {
                draws.push((ci, i));
            }
            total = total.saturating_add(1);
        }
    }
    if start > total {
        return Err(format!("only {total} draws"));
    }
    let mut changed = 0_usize;
    let encodings: std::collections::BTreeMap<_, _> = draws
        .iter()
        .filter_map(|(ci, _)| scene.chunks.get(*ci))
        .map(|c| (c.id, gpu.describe_encoding(c.id, c.display.generation)))
        .collect();
    for &(ci, i) in &draws {
        let c = scene.chunks.get_mut(ci).ok_or("missing chunk")?;
        let id = c.id.get();
        let encoding = encodings.get(&c.id).map_or("unavailable", String::as_str);
        let state = c.state;
        let saved = Arc::clone(&c.display);
        let item = saved.items.get(i).ok_or("missing draw")?;
        // The isolated device keys its cache by chunk and generation. Give
        // each omission a distinct generation without consuming a live ID.
        let mut removed = Display {
            generation: saved.generation ^ u64::try_from(i.saturating_add(1)).map_err(|_| "draw index overflow")?,
            site: saved.site,
            sliding: None,
            items: saved
                .items
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, d)| d.clone())
                .collect(),
        };
        removed.sliding = saved.sliding.filter(|slide| slide.item != i).map(|mut slide| {
            if slide.item > i {
                slide.item = slide.item.saturating_sub(1);
            }
            slide
        });
        c.display = Arc::new(removed);
        let without = render(&mut glyphs, &mut gpu, &scene)?
            .pixel(x, y)
            .ok_or("replay size changed")?;
        scene.chunks.get_mut(ci).ok_or("missing chunk")?.display = saved.clone();
        if without == value {
            continue;
        }
        changed = changed.saturating_add(1);
        out.push_str(&format!(
            "  chunk={id} item={i} {} generation={} {state:?} without={without:?}\n  {encoding}\n",
            kind(item),
            saved.generation
        ));
        let p = s.scenario.pipeline();
        if let Some((index, _)) = p
            .frame()
            .entries()
            .find(|(_, n)| crate::paint::paint_keys(n.id).contains(&id))
        {
            out.push_str(&describe(p, index, &s.log));
            if let Some(r) = s.log.last() {
                out.push_str(&flight::events(r));
            }
        } else {
            out.push_str("  owner unavailable\n");
        }
    }
    verify(
        &baseline,
        &render(&mut glyphs, &mut gpu, &scene)?,
        "replay after omissions",
    )?;
    let end = start.saturating_add(draws.len());
    out.push_str(&format!(
        "tested {start}..{end} of {total} draws · {changed} changed this pixel"
    ));
    if end < total {
        out.push_str(&format!(" · next: explain pixel {x} {y} {end} {count}"));
    }
    Ok(out)
}

fn impact(s: &mut Session, q: &str, subtree: bool) -> Result<String, String> {
    let p = s.scenario.pipeline();
    let nodes = if subtree {
        let root = node_of(p.frame(), None, q)?;
        p.frame()
            .entries()
            .filter_map(|(i, _)| p.frame().ancestors(i).any(|a| a == root).then_some(i))
            .collect()
    } else {
        readers(p, q)
    };
    let keys: BTreeSet<_> = nodes
        .iter()
        .filter_map(|&i| p.frame().node(i))
        .flat_map(|n| crate::paint::paint_keys(n.id))
        .collect();
    let mut scene = s.scenario.projected().clone();
    let before = canvas(s)?;
    let mut gpu = renderer()?;
    let mut glyphs = s.scenario.replay_glyphs();
    verify(&before, &render(&mut glyphs, &mut gpu, &scene)?, "retained vs replay")?;
    let mut omitted = 0_usize;
    for c in &mut scene.chunks {
        if keys.contains(&c.id.get()) {
            c.display = Arc::new(Display {
                site: c.display.site,
                generation: !c.display.generation,
                items: Vec::new(),
                sliding: None,
            });
            omitted = omitted.saturating_add(1);
        }
    }
    if omitted == 0 {
        return Err("no matching chunks to omit".into());
    }
    let after = render(&mut glyphs, &mut gpu, &scene)?;
    let full = s.scenario.projected().clone();
    verify(
        &before,
        &render(&mut glyphs, &mut gpu, &full)?,
        "replay after omissions",
    )?;
    if subtree {
        return Ok(format!(
            "without {omitted} subtree chunks (fixed layout) · {}",
            diff(&before, &after)?
        ));
    }
    Ok(format!(
        "{}\nwithout {omitted} tracked reader chunks · {}",
        signal(s.scenario.pipeline(), &s.log, q),
        diff(&before, &after)?
    ))
}

fn trial(s: &mut Session, args: &[String]) -> Result<String, String> {
    use crate::layout::TrialStyle;
    let f = s.scenario.pipeline().frame();
    let path = |q: &str| node_of(f, None, q).map(|i| f.path_of(i));
    let amount = |n: &str, max: f32| {
        n.parse::<f32>()
            .ok()
            .filter(|v| *v > 0.0 && *v <= max)
            .ok_or("invalid trial value")
    };
    let style = match args {
        [op, q, v] if op == "width" => TrialStyle::Width(path(q)?, amount(v, 65536.0)?),
        [op, q] if op == "hide" => TrialStyle::Hide(path(q)?),
        [op, v] if op == "font-scale" => TrialStyle::FontScale(amount(v, 8.0)?),
        _ => return Err("expected width SEL PX, hide SEL or font-scale K".into()),
    };
    let before = canvas(s)?;
    let run = |s: &mut Session, style| -> Result<_, String> {
        let (scene, mut glyphs, layout) = s.scenario.style_trial(style)?;
        Ok((render(&mut glyphs, &mut renderer()?, &scene)?, layout))
    };
    verify(&before, &run(s, None)?.0, "cold control before intervention")?;
    let (after, layout) = run(s, Some(style))?;
    verify(&before, &run(s, None)?.0, "cold control after intervention")?;
    Ok(format!("{layout}\n{}", diff(&before, &after)?))
}

pub(super) fn investigate(s: &mut Session, verb: &str, args: &[String]) -> Result<String, String> {
    match (verb, args) {
        ("minimize", [op, x, y]) if op == "pixel" => fragments::reduce(
            s,
            x.parse().map_err(|_| "invalid X")?,
            y.parse().map_err(|_| "invalid Y")?,
        ),
        ("observe", []) => flight::fingerprint(s),
        ("observe", [x, y]) => {
            let rgba = canvas(s)?
                .pixel(x.parse().map_err(|_| "invalid X")?, y.parse().map_err(|_| "invalid Y")?)
                .ok_or("outside canvas")?;
            Ok(format!("RGBA8 {rgba:?}"))
        }
        ("flight" | "history" | "rewind" | "bisect" | "diff", _) => flight::run(s, verb, args),
        ("verify", [op]) if op == "damage" => flight::damage(s),
        ("verify", [op]) if op == "dependencies" => crate::reactive::audit_edges(),
        ("verify", [op]) if op == "layout" => s.scenario.verify_layout(),
        ("verify", [op]) if op == "replay" => investigate(s, "replay", &[]),
        ("verify", [op]) if op == "cache" => investigate(s, "verify", &["incrementality".into()]),
        ("verify", [op]) if op == "compositing" => fragments::composite(s),
        ("inspect", [op, x, y, flag, more @ ..]) if op == "pixel" && flag == "--gpu" => {
            fragments::history(s, x, y, more)
        }
        ("why", [op, ..]) if op == "pixel" => investigate(s, "explain", args),
        ("what-if", [op, q]) if op == "remove" => impact(s, q, true),
        ("what-if", _) => trial(s, args),
        ("checkpoint", []) => {
            let frame = s.log.last().ok_or("no logged frame")?.number;
            let pixels = canvas(s)?;
            let scene = s.scenario.projected().clone();
            s.checkpoint = Some(Checkpoint {
                frame,
                scene,
                pixels,
                glyphs: s.scenario.replay_glyphs(),
            });
            Ok(format!("saved frame {frame}"))
        }
        ("replay", []) => {
            let saved = s.checkpoint.as_ref().ok_or("run checkpoint first")?;
            let result = render(&mut saved.glyphs.for_replay(), &mut renderer()?, &saved.scene)?;
            verify(&saved.pixels, &result, &format!("checkpoint {}", saved.frame))
        }
        ("verify", [op]) if op == "determinism" || op == "incrementality" => {
            let scene = s.scenario.projected().clone();
            let a = if op == "determinism" {
                render(&mut s.scenario.replay_glyphs(), &mut renderer()?, &scene)?
            } else {
                canvas(s)?
            };
            let scope = if op == "determinism" {
                "two fresh GPU redraws of the same scene"
            } else {
                "retained GPU canvas vs full redraw of the same scene"
            };
            verify(
                &a,
                &render(&mut s.scenario.replay_glyphs(), &mut renderer()?, &scene)?,
                scope,
            )
        }
        ("explain", [op]) if op == "change" => {
            let saved = s.checkpoint.as_ref().ok_or("run checkpoint first")?;
            let now = s.scenario.projected();
            let old: BTreeSet<_> = saved
                .scene
                .chunks
                .iter()
                .map(|c| (c.id, c.display.generation))
                .collect();
            let new: BTreeSet<_> = now.chunks.iter().map(|c| (c.id, c.display.generation)).collect();
            let mut out = format!(
                "since frame {} · {}\n{} recordings removed or replaced · {} new recordings",
                saved.frame,
                diff(&saved.pixels, &canvas(s)?)?,
                old.difference(&new).count(),
                new.difference(&old).count()
            );
            for f in s.log.reports().filter(|f| f.number > saved.frame) {
                for signal in &f.reactive.writes {
                    out.push_str(&format!("\n  frame {} wrote {signal} #{}", f.number, signal.id));
                }
            }
            Ok(out)
        }
        ("explain", [op, q]) if op == "impact" => impact(s, q, false),
        ("explain", [op, x, y, more @ ..]) if op == "pixel" && more.len() <= 2 => {
            let start = more
                .first()
                .map(|v| v.parse())
                .transpose()
                .map_err(|_| "invalid start")?
                .unwrap_or(0);
            let count = more
                .get(1)
                .map(|v| v.parse())
                .transpose()
                .map_err(|_| "invalid count")?
                .unwrap_or(32);
            if !(1..=256).contains(&count) {
                return Err("count must be 1..256".into());
            }
            pixel(
                s,
                x.parse().map_err(|_| "invalid X")?,
                y.parse().map_err(|_| "invalid Y")?,
                start,
                count,
            )
        }
        _ => Err(format!("invalid {verb} arguments, see help")),
    }
}
