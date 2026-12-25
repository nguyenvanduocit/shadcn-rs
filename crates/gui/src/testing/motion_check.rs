use std::collections::VecDeque;
use std::path::Path;

use crate::Pixels;

/// Backdrop plus tint is one compositing group: its displayed strength is
/// the declared group opacity times the fully filtered/tinted image. Blend
/// two endpoint renders on the CPU so the GPU's intermediate draw cannot
/// define its own reference.
#[cfg(debug_assertions)]
pub(crate) fn check_backdrops(
    scene: &mut crate::scene::Scene,
    mut capture: impl FnMut(&crate::scene::Scene) -> Option<Pixels>,
    mut verify: impl FnMut(&Pixels) -> Result<(), String>,
) -> Result<(), String> {
    let mut effects = std::collections::BTreeSet::new();
    for chunk in &scene.chunks {
        if chunk
            .display
            .items
            .iter()
            .any(|i| matches!(i, crate::scene::Item::Backdrop { .. }))
            && scene
                .properties
                .effect(chunk.state.effect)
                .is_some_and(|e| e.opacity > 0.0 && e.opacity < 1.0)
        {
            effects.insert(chunk.state.effect);
        }
    }
    for id in effects {
        let index = usize::try_from(id).map_err(|e| e.to_string())?;
        let effect = scene
            .properties
            .effects
            .get_mut(index)
            .ok_or("missing backdrop effect")?;
        let alpha = effect.opacity;
        effect.opacity = 0.0;
        let mut clear = capture(scene).ok_or("clear backdrop capture")?;
        scene
            .properties
            .effects
            .get_mut(index)
            .ok_or("missing backdrop effect")?
            .opacity = 1.0;
        let filtered = capture(scene).ok_or("filtered backdrop capture")?;
        scene
            .properties
            .effects
            .get_mut(index)
            .ok_or("missing backdrop effect")?
            .opacity = alpha;
        for (c, &f) in clear.data_mut().iter_mut().zip(filtered.data()) {
            let value = f32::from(*c) + (f32::from(f) - f32::from(*c)) * alpha;
            *c = crate::convert::unit_to_u8(value / 255.0);
        }
        verify(&clear)?;
    }
    Ok(())
}

#[cfg(debug_assertions)]
crate::engine::engine_local! {
    [Fork] static UI_WRITES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
#[cfg(debug_assertions)]
pub(crate) fn ui_written() {
    UI_WRITES.with(|epoch| epoch.set(epoch.get().wrapping_add(1)));
}
#[cfg(debug_assertions)]
pub(crate) fn ui_epoch() -> u64 {
    UI_WRITES.with(std::cell::Cell::get)
}

/// Sliding window over the GPU output of one uninterrupted interaction.
pub struct MotionCheck {
    page: String,
    interaction: String,
    seed: u64,
    previous: VecDeque<(u64, Pixels, Pixels, bool)>,
    start: Option<(u64, Pixels)>,
    #[cfg(debug_assertions)]
    samples: crate::hash::Map<crate::compositor::NodeKey, ([f32; 5], [f32; 5])>,
}

impl MotionCheck {
    pub(crate) fn compare(&self, at: u64, name: &str, shown: &Pixels, reference: &Pixels) -> Result<(), String> {
        if shown.width() != reference.width()
            || shown.height() != reference.height()
            || differs(shown.data(), reference.data())
        {
            return Err(self.failure(at, name, shown, Some(reference)));
        }
        Ok(())
    }
    /// Display ticks plus samples straddling a declared deadline and a
    /// repeatable point inside the interval. Times are nanosecond offsets.
    pub fn sample_times(duration: u64, deadline: u64, seed: u64) -> Vec<u64> {
        let mut times = vec![
            0,
            duration,
            deadline.saturating_sub(1),
            deadline,
            deadline.saturating_add(1),
        ];
        let mut rng = super::Rng::new(seed);
        times.push(rng.below(duration));
        for tick in 1..=duration.saturating_mul(60) / 1_000_000_000 {
            times.push(tick.saturating_mul(1_000_000_000) / 60);
        }
        times.sort_unstable();
        times.dedup();
        times
    }
    /// Begin a sequence. Start a new sequence on resize or a new input.
    #[must_use]
    pub fn new(page: &str, interaction: &str, seed: u64) -> Self {
        Self {
            page: page.to_owned(),
            interaction: interaction.to_owned(),
            seed,
            previous: VecDeque::new(),
            start: None,
            #[cfg(debug_assertions)]
            samples: crate::hash::Map::default(),
        }
    }

    /// A continuous transition starts at the pixels displayed at the
    /// instant of the input, including when that input changes layout.
    pub fn expect_start(&mut self, at: u64, pixels: Pixels) {
        self.start = Some((at, pixels));
    }

    /// Compare positions and successive changes in opacity, offset, scale and slide.
    /// The signed secant of the analytic easing over these exact timestamps
    /// gives a tighter interval than the maximum slope over the entire curve.
    #[cfg(debug_assertions)]
    pub(crate) fn properties(&mut self, expected: &crate::scene::Scene, actual: &crate::scene::Scene) -> bool {
        let mut next = crate::hash::Map::default();
        for m in expected.compositing.moving.iter() {
            let values = |s: &crate::scene::Scene| {
                let entry = s.properties.transform(m.transform.unwrap_or(0));
                [
                    m.effect
                        .and_then(|id| s.properties.effect(id))
                        .map_or(1.0, |e| e.opacity),
                    entry.offset.0,
                    entry.offset.1,
                    entry.matrix.map_or(1.0, |v| v.scale.0),
                    m.effect.and_then(|id| s.properties.effect(id)).map_or(0.0, |e| e.slide),
                ]
            };
            let (a, e) = (values(actual), values(expected));
            let previous = self.samples.get(&m.key);
            for (i, ((a, e), tolerance)) in a
                .into_iter()
                .zip(e)
                .zip([0.001, 0.004, 0.004, 0.001, 0.001])
                .enumerate()
            {
                if (a - e).abs() > tolerance {
                    return false;
                }
                if let Some((old_a, old_e)) = previous
                    && let Some((oa, oe)) = old_a.get(i).zip(old_e.get(i))
                {
                    let permissible = e - oe;
                    let change = a - oa;
                    if (permissible - change).abs() > 2.0 * tolerance {
                        return false;
                    }
                }
            }
            next.insert(m.key, (a, e));
        }
        self.samples = next;
        true
    }

    /// Compare premultiplied RGBA8 within two levels per channel. Supply
    /// an independently rendered resting state or declared pose when available.
    pub fn frame(
        &mut self,
        at: u64,
        shown: &Pixels,
        ui: &Pixels,
        cold: Option<&Pixels>,
        pose: Option<&Pixels>,
    ) -> Result<(), String> {
        if let Some((time, expected)) = self.start.take() {
            if time != at {
                return Err(format!("expected first sample at {time}ns, received {at}ns"));
            }
            self.compare(at, "pop", shown, &expected)?;
        }
        for (name, reference) in [("compositor-ui", Some(ui)), ("rest-cold", cold), ("pop", pose)] {
            if let Some(reference) = reference {
                self.compare(at, name, shown, reference)?;
            }
        }
        if let (Some((_, first, first_pose, first_moving)), Some((middle_at, middle, middle_pose, middle_moving))) =
            (self.previous.front(), self.previous.get(1))
            && first.data() != middle.data()
            && middle.data() != shown.data()
            && [first, middle]
                .iter()
                .all(|p| (p.width(), p.height()) == (shown.width(), shown.height()))
            && first
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(middle.data().as_chunks::<4>().0)
                .zip(shown.data().as_chunks::<4>().0)
                .enumerate()
                .any(|(i, ((a, b), c))| {
                    if a == b || b == c || differs(a, c) || !differs(a, b) || !differs(b, c) {
                        return false;
                    }
                    let pixel = |p: &Pixels| p.data().as_chunks::<4>().0.get(i).copied();
                    let projected_step =
                        |from: &Pixels, to: &Pixels| pixel(from).zip(pixel(to)).is_some_and(|(x, y)| differs(&x, &y));
                    // The base recording at an input/commit boundary anchors
                    // the next declared sample. Only a step adjoining a
                    // verified declaration can explain movement at this pixel.
                    !((*first_moving || *middle_moving) && projected_step(first_pose, middle_pose)
                        || (*middle_moving || pose.is_some())
                            && projected_step(middle_pose, pose.or(cold).unwrap_or(ui)))
                })
        {
            return Err(self.failure(*middle_at, "flash", shown, None));
        }
        if self.previous.len() == 2 {
            self.previous.pop_front();
        }
        self.previous
            .push_back((at, shown.clone(), pose.or(cold).unwrap_or(ui).clone(), pose.is_some()));
        Ok(())
    }

    pub(crate) fn failure(&self, at: u64, name: &str, shown: &Pixels, reference: Option<&Pixels>) -> String {
        let slug = |s: &str| {
            s.chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
        };
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/motion-check");
        let path = dir.join(format!(
            "{}-{}-{}-{at}-{name}.png",
            slug(&self.page),
            slug(&self.interaction),
            self.seed
        ));
        let frames: Vec<_> = self
            .previous
            .iter()
            .map(|(_, p, _, _)| p)
            .chain([shown])
            .chain(reference)
            .collect();
        let save = || -> Result<(), Box<dyn std::error::Error>> {
            let width = frames
                .iter()
                .try_fold(0_u32, |w, p| w.checked_add(p.width()))
                .ok_or("strip too wide")?;
            let height = frames.iter().map(|p| p.height()).max().ok_or("empty strip")?;
            let mut strip = Pixels::new(width, height).ok_or("strip allocation")?;
            let mut x = 0_u32;
            for p in frames {
                strip.draw(p, i32::try_from(x)?, 0, 1.0);
                x = x.checked_add(p.width()).ok_or("strip overflow")?;
            }
            std::fs::create_dir_all(dir)?;
            strip.save_png(&path)?;
            Ok(())
        };
        let artifact = save().map_or_else(|e| format!("strip failed: {e}"), |()| path.display().to_string());
        format!(
            "{} {} seed {} frame {at}ns {name}: {artifact}",
            self.page, self.interaction, self.seed
        )
    }
}

fn differs(a: &[u8], b: &[u8]) -> bool {
    a != b && a.iter().zip(b).any(|(&a, &b)| a.abs_diff(b) > 2)
}
