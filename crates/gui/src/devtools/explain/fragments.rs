//! Prefix replay preserves earlier contributions even under an opaque draw.
//! The separate quad shader emits diagnostic channels into an RGBA8 target.
use super::{Display, GpuRenderer, Item, Scene, Session, canvas, describe, kind, render, renderer, verify};
use std::sync::Arc;

/// A fixed point under individual draw deletion, preserving just the target pixel.
pub(super) fn reduce(s: &mut Session, x: u32, y: u32) -> Result<String, String> {
    let original = canvas(s)?;
    let target = original.pixel(x, y).ok_or("outside canvas")?;
    let mut glyphs = s.scenario.replay_glyphs();
    let mut gpu = renderer()?;
    let full = s.scenario.projected();
    verify(&original, &render(&mut glyphs, &mut gpu, full)?, "before reduction")?;
    let mut kept: Vec<_> = full
        .chunks
        .iter()
        .flat_map(|c| (0..c.display.items.len()).map(move |i| (c.id.get(), i)))
        .collect();
    let mut trials = 0_u64;
    let mut width = kept.len();
    while width > 0 {
        let mut reduced = false;
        for start in (0..kept.len()).step_by(width) {
            if trials >= 128 {
                return Err(format!(
                    "trial limit reached with {} draws; minimality unknown",
                    kept.len()
                ));
            }
            trials = trials.saturating_add(1);
            let mut candidate = kept.clone();
            candidate.drain(start..start.saturating_add(width).min(candidate.len()));
            let ids: std::collections::BTreeSet<_> = candidate.iter().copied().collect();
            let mut scene = full.clone();
            for c in &mut scene.chunks {
                let d = &c.display;
                let mut items = Vec::new();
                let mut sliding = None;
                for (i, item) in d.items.iter().enumerate() {
                    if ids.contains(&(c.id.get(), i)) {
                        if let Some(mut slide) = d.sliding.filter(|slide| slide.item == i) {
                            slide.item = items.len();
                            sliding = Some(slide);
                        }
                        items.push(item.clone());
                    }
                }
                c.display = Arc::new(Display {
                    site: d.site,
                    generation: d.generation ^ trials,
                    items,
                    sliding,
                });
            }
            if render(&mut glyphs, &mut gpu, &scene)?.pixel(x, y) == Some(target) {
                kept = candidate;
                reduced = true;
                break;
            }
        }
        width = if reduced { width.min(kept.len()) } else { width / 2 };
    }
    verify(&original, &render(&mut glyphs, &mut gpu, full)?, "after reduction")?;
    Ok(format!(
        "{} retained draws (chunk,item) {kept:?} · RGBA8 {target:?} · {trials} trials",
        kept.len()
    ))
}

fn chain<T>(mut id: u32, nodes: &[T], parent: impl Fn(&T) -> u32) -> Result<(), String> {
    for _ in 0..=nodes.len() {
        if id == 0 {
            return Ok(());
        }
        let node = usize::try_from(id)
            .ok()
            .and_then(|i| nodes.get(i))
            .ok_or_else(|| format!("missing property {id}"))?;
        id = parent(node);
    }
    Err("cyclic property chain".into())
}

pub(super) fn composite(s: &mut Session) -> Result<String, String> {
    let scene = s.scenario.projected();
    let p = &scene.properties;
    for c in &scene.chunks {
        chain(c.state.transform, &p.transforms, |n| n.parent)?;
        chain(c.state.clip, &p.clips, |n| n.parent)?;
        chain(c.state.effect, &p.effects, |n| n.parent)?;
        for (_, clip) in p.clip_chain(c.state.clip) {
            chain(clip.transform, &p.transforms, |n| n.parent)?;
        }
    }
    let mut glyphs = s.scenario.replay_glyphs();
    verify(
        &canvas(s)?,
        &render(&mut glyphs, &mut renderer()?, s.scenario.projected())?,
        "property chains valid · composed redraw",
    )
}

fn partial(scene: &Scene, ci: usize, end: usize, solo: bool) -> Result<Scene, String> {
    let mut copy = scene.clone();
    for (index, chunk) in copy.chunks.iter_mut().enumerate() {
        if index < ci && !solo {
            continue;
        }
        let d = &chunk.display;
        let stop = if index == ci { end } else { 0 };
        let start = if solo { stop.saturating_sub(1) } else { 0 };
        let items = d.items.get(start..stop).ok_or("draw range")?.to_vec();
        let sliding = d
            .sliding
            .filter(|slide| (start..stop).contains(&slide.item))
            .map(|mut slide| {
                slide.item = slide.item.saturating_sub(start);
                slide
            });
        chunk.display = Arc::new(Display {
            items,
            site: d.site,
            sliding,
            generation: d.generation ^ u64::try_from(stop.saturating_add(1)).map_err(|_| "index overflow")?,
        });
    }
    if solo {
        copy.background = Some(crate::Color::TRANSPARENT)
    }
    Ok(copy)
}

pub(super) fn history(s: &mut Session, x: &str, y: &str, page: &[String]) -> Result<String, String> {
    let x = x.parse().map_err(|_| "invalid X")?;
    let y = y.parse().map_err(|_| "invalid Y")?;
    let (start, count) = match page {
        [] => (0, 16),
        [a, b] => (
            a.parse::<usize>().map_err(|_| "invalid start")?,
            b.parse::<usize>().map_err(|_| "invalid count")?,
        ),
        _ => return Err("expected START COUNT".into()),
    };
    if !(1..=64).contains(&count) {
        return Err("count must be 1..64".into());
    }
    let mut glyphs = s.scenario.replay_glyphs();
    let mut probe_glyphs = s.scenario.replay_glyphs();
    let scene = s.scenario.projected();
    let original = canvas(s)?;
    let value = original.pixel(x, y).ok_or("pixel outside canvas")?;
    let mut gpu = renderer()?;
    verify(&original, &render(&mut glyphs, &mut gpu, scene)?, "before prefixes")?;
    let mut probe = GpuRenderer::headless_with(crate::gpu::GpuOptions {
        fragment_probe: true,
        ..Default::default()
    })
    .map_err(|e| e.to_string())?;
    let mut out =
        format!("RGBA8 {value:?} · display order · isolated quad shader channels (unorm8) · composed prefixes\n");
    let mut total = 0_usize;
    let p = s.scenario.pipeline();
    for (ci, c) in scene.chunks.iter().enumerate() {
        for (i, item) in c.display.items.iter().enumerate() {
            let ordinal = total;
            total = total.saturating_add(1);
            if ordinal < start || ordinal >= start.saturating_add(count) {
                continue;
            }
            let end = i.saturating_add(1);
            let before = render(&mut glyphs, &mut gpu, &partial(scene, ci, i, false)?)?
                .pixel(x, y)
                .ok_or("prefix size")?;
            let after = render(&mut glyphs, &mut gpu, &partial(scene, ci, end, false)?)?
                .pixel(x, y)
                .ok_or("prefix size")?;
            let st = c.state;
            let path = crate::profile::wire::site_path(c.display.site);
            out.push_str(&format!(
                "draw={ordinal} chunk={} item={i} {} {path} {st:?} {before:?} -> {after:?}",
                c.id.get(),
                kind(item)
            ));
            let channels = match item {
                Item::Image { .. } => Some("uv,source-alpha"),
                Item::Rect { .. }
                | Item::RoundedRect { .. }
                | Item::Band { .. }
                | Item::Superellipse { .. }
                | Item::Gradient { .. } => Some("source-alpha,clip,opacity"),
                _ => None,
            };
            if let Some(channels) = channels.filter(|_| st.effect == 0) {
                let rgb = render(&mut probe_glyphs, &mut probe, &partial(scene, ci, end, true)?)?
                    .pixel(x, y)
                    .ok_or("probe size")?;
                out.push_str(&format!(" probe({channels},presence)={rgb:?}"));
            } else {
                out.push_str(" probe unavailable")
            }
            out.push('\n');
            if let Some((index, _)) = p
                .frame()
                .entries()
                .find(|(_, n)| crate::paint::paint_keys(n.id).contains(&c.id.get()))
            {
                out.push_str(&describe(p, index, &s.log));
            }
        }
    }
    verify(&original, &render(&mut glyphs, &mut gpu, scene)?, "after prefixes")?;
    if start >= total {
        return Err(format!("only {total} draws"));
    }
    let end = start.saturating_add(count).min(total);
    out.push_str(&format!("tested {start}..{end} of {total} draws"));
    Ok(out)
}
