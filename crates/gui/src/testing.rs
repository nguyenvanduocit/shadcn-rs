//! Seeded runs for tests and benches (ADR-0023), as GPUI's test scheduler
//! has them (`references/zed/crates/gpui/src/seeds.rs`,
//! `platform/test/dispatcher.rs`, `randomized_element_tree.rs`):
//!
//! - [`seeds`] and [`run_seeded`]: a randomized test runs `0..ITERATIONS`,
//!   or `SEED..SEED + ITERATIONS` when `SEED` is set, and a failure names the
//!   seed that repeats it;
//! - [`Rng`]: the one seeded generator (devtools' `monkey` walks it too);
//! - [`Scheduler`]: tasks (another thread's message, a click, a frame) run
//!   in a random order the seed fixes, on a fake clock that also drives
//!   `gui`'s timers, until nothing is ready ([`Scheduler::run_until_parked`]);
//! - [`RandomTree`]: a seeded element tree in four shapes, and seeded edits
//!   to it, for tests (incremental equals cold) and benches.

use std::panic::{self, AssertUnwindSafe};
#[cfg(feature = "testing")]
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Re-evaluate a layout binding that reads `probe` without recording a signal
/// write. A field acceptance demo uses this after a frame to simulate an
/// engine invalidation for which no input, timer or write scheduled layout.
#[cfg(feature = "testing")]
pub fn invalidate_layout(probe: crate::Signal<()>) {
    crate::reactive::trigger(|| probe.get());
    crate::clock::request_frame();
}

/// The node's border box with the frame's committed scroll translations.
#[must_use]
pub fn window_bounds(frame: &crate::layout::Frame, node: &crate::layout::FrameNode) -> crate::Bounds {
    let bounds = node.bounds(crate::inspect::OUTSIDE);
    frame.index_of(node.id).map_or(bounds, |i| frame.window_rect(i, bounds))
}

use crate::clock;
use crate::color::Color;
use crate::element::{Element, IntoElement, div, text};
use crate::prelude::*;

/// A present observed by a scripted window, with dimensions supplied
/// independently by the display and by the texture.
#[cfg(feature = "testing")]
#[derive(Clone, Copy, Debug)]
pub struct VirtualPresent {
    /// Size the platform had applied at present time.
    pub window: (u32, u32),
    /// Dimensions reported by the texture itself.
    pub texture: (u32, u32),
    /// The platform thread made the present in its transaction.
    pub platform: bool,
    /// The renderer designated this a fallback blit.
    pub fallback: bool,
    /// Frame clock at the present.
    pub at: Duration,
}

/// Bytes written by the two chart upload paths.
#[cfg(feature = "testing")]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ChartUploads {
    /// Resident sample pages, including their reduction pyramids.
    pub resident: u64,
    /// Per-width M4 parameters, page runs and column boundaries.
    pub m4: u64,
}

#[cfg(feature = "testing")]
#[derive(Clone)]
pub(crate) struct VirtualDisplay(Arc<(Mutex<VirtualOutput>, Condvar)>);

#[cfg(feature = "testing")]
struct VirtualOutput {
    window: (u32, u32),
    open: bool,
    staged: Option<wgpu::Texture>,
    visible: Option<(wgpu::Texture, bool)>,
    later: Option<(wgpu::Texture, bool)>,
    presents: Vec<VirtualPresent>,
    chart_uploaded: ChartUploads,
    variant: ResizeVariant,
}

#[cfg(feature = "testing")]
impl VirtualDisplay {
    pub(crate) fn new(window: (u32, u32)) -> Self {
        Self(Arc::new((
            Mutex::new(VirtualOutput {
                window,
                open: false,
                staged: None,
                visible: None,
                later: None,
                presents: Vec::new(),
                chart_uploaded: ChartUploads::default(),
                variant: ResizeVariant::Normal,
            }),
            Condvar::new(),
        )))
    }

    fn output(&self) -> MutexGuard<'_, VirtualOutput> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn window_size(&self) -> (u32, u32) {
        self.output().window
    }

    pub(crate) fn variant(&self) -> ResizeVariant {
        self.output().variant
    }

    pub(crate) fn note_chart_upload(&self, resident: u64, m4: u64) {
        let mut output = self.output();
        output.chart_uploaded.resident = output.chart_uploaded.resident.saturating_add(resident);
        output.chart_uploaded.m4 = output.chart_uploaded.m4.saturating_add(m4);
    }

    pub(crate) fn resize(&self, size: (u32, u32)) {
        let mut output = self.output();
        output.window = size;
        output.open = true;
        if let Some((_, pinned)) = &mut output.visible {
            *pinned = true;
        }
    }

    pub(crate) fn composite(&self) -> Option<wgpu::Texture> {
        let mut output = self.output();
        output.open = false;
        if let Some(texture) = output.staged.take() {
            output.visible = Some((texture, false));
        }
        let composite = output.visible.as_ref().map(|(t, _)| t.clone());
        if let Some(later) = output.later.take() {
            output.visible = Some(later);
        }
        self.0.1.notify_all();
        composite
    }

    pub(crate) fn visible(&self) -> Option<wgpu::Texture> {
        self.output().visible.as_ref().map(|(t, _)| t.clone())
    }

    fn wait_texture(&self, size: (u32, u32), fallback: bool, timeout: Duration) -> Option<wgpu::Texture> {
        let matches = |out: &VirtualOutput| {
            out.visible
                .as_ref()
                .is_some_and(|(t, late)| *late == fallback && (t.width(), t.height()) == size)
        };
        let (out, _) = self
            .0
            .1
            .wait_timeout_while(self.output(), timeout, |out| !matches(out))
            .unwrap_or_else(PoisonError::into_inner);
        if matches(&out) {
            out.visible.as_ref().map(|(t, _)| t.clone())
        } else {
            None
        }
    }

    pub(crate) fn drawable(&self, texture: wgpu::Texture, fallback: bool) -> VirtualDrawable {
        VirtualDrawable {
            display: self.clone(),
            texture,
            fallback,
        }
    }
}

#[cfg(feature = "testing")]
pub(crate) struct VirtualDrawable {
    display: VirtualDisplay,
    texture: wgpu::Texture,
    fallback: bool,
}

#[cfg(feature = "testing")]
impl VirtualDrawable {
    pub(crate) fn present(self, platform: bool) -> (u32, u32) {
        let mut output = self.display.output();
        let window = output.window;
        let texture_size = (self.texture.width(), self.texture.height());
        output.presents.push(VirtualPresent {
            window,
            texture: texture_size,
            platform,
            fallback: self.fallback,
            at: clock::current_time(),
        });
        if !output.open {
            output.visible = Some((self.texture, self.fallback));
        } else if platform {
            output.staged = Some(self.texture);
        } else {
            output.later = Some((self.texture, self.fallback));
        }
        self.display.0.1.notify_all();
        texture_size
    }
}

/// A real UI and render thread driven by a scripted platform. The platform
/// owns the virtual window dimensions and the display's transaction.
#[cfg(feature = "testing")]
pub struct VirtualWindow {
    script: crate::window::ResizeScript,
    display: VirtualDisplay,
    composite: Option<wgpu::Texture>,
    reports: std::sync::mpsc::Receiver<VirtualFrameReport>,
    frame_actions: std::sync::mpsc::Sender<FrameAction>,
}

/// GPU acquisition and render fault injection for a scripted window.
#[cfg(feature = "testing")]
#[derive(Clone, Copy, Debug)]
pub enum VirtualFault {
    /// The swapchain configuration must be renewed.
    Outdated,
    /// The surface must be remade.
    LostSurface,
    /// Acquisition timed out.
    Timeout,
    /// The surface cannot be shown.
    Occluded,
    /// The device was reset.
    LostDevice,
    /// The render loop panics and recovers.
    RenderPanic,
}

/// Test mutations of the resize presentation path.
#[cfg(feature = "testing")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeVariant {
    /// Run the normal path.
    Normal,
    /// Allow a fallback before the hold expires.
    NoHold,
    /// Scale unpinned content in the scripted compositor.
    ScaledBlit,
    /// Commit the OS transaction immediately.
    NoTransaction,
    /// Present the exact drawable on the render thread while main waits.
    RenderPresents,
}
#[cfg(feature = "testing")]
impl VirtualWindow {
    /// Mount a test window. `setup` constructs the app on its UI thread.
    ///
    /// # Errors
    ///
    /// No headless GPU device or a worker thread could be started.
    pub fn start(
        setup: fn() -> Box<dyn Fn() -> Element>,
        size: (u32, u32),
        scale: f32,
        interval: Duration,
    ) -> Result<Self, String> {
        let display = VirtualDisplay::new(size);
        let (send, reports) = std::sync::mpsc::channel();
        let (frame_actions, actions) = std::sync::mpsc::channel();
        let script = crate::window::ResizeScript::start(
            Box::new(move || {
                let root: std::rc::Rc<dyn Fn() -> Element> = std::rc::Rc::from(setup());
                Box::new(ResizeFixture {
                    pipeline: crate::app::Pipeline::new(move || (*root)(), false),
                    report: crate::inspect::FrameReport::default(),
                    send,
                    actions,
                })
            }),
            &display,
            size,
            scale,
            interval,
        )?;
        Ok(Self {
            script,
            display,
            composite: None,
            reports,
            frame_actions,
        })
    }

    /// Pause the next UI layout until the sender is used or dropped, up to
    /// the scripted duration. The real resize deadline keeps running.
    pub fn hold_next_layout(&self, duration: Duration) -> Option<std::sync::mpsc::Sender<()>> {
        let (release, held) = std::sync::mpsc::channel();
        self.frame_actions.send(FrameAction::Hold(held, duration)).ok()?;
        Some(release)
    }

    /// Simulate an app-code panic on the next UI frame.
    pub fn panic_next_layout(&self) {
        self.frame_actions.send(FrameAction::Panic).ok();
    }

    /// Resize and commit an OS transaction. The return value is the
    /// dimensions handed to main, if main presented a texture.
    pub fn resize(&mut self, size: (u32, u32), scale: f32) -> Option<(u32, u32)> {
        self.display.resize(size);
        let sync = self.display.variant() != ResizeVariant::NoTransaction;
        let presented = self.script.resize(size, scale, sync);
        self.composite = self.display.composite();
        self.script.present_late_resize();
        presented
    }

    /// Read the texture the OS showed at its most recent transaction commit.
    #[must_use]
    pub fn composite_pixels(&self) -> Option<crate::image::Pixels> {
        let image = self.script.read(self.composite.as_ref()?.clone())?;
        let (width, height) = self.display.window_size();
        if self.display.variant() == ResizeVariant::ScaledBlit {
            let mut scaled = crate::image::Pixels::new(width, height)?;
            for (index, pixel) in scaled.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let index = u32::try_from(index).ok()?;
                let x = index
                    .checked_rem(width)?
                    .saturating_mul(image.width())
                    .checked_div(width)?;
                let y = index
                    .checked_div(width)?
                    .saturating_mul(image.height())
                    .checked_div(height)?;
                *pixel = image.pixel(x, y)?;
            }
            Some(scaled)
        } else {
            Some(image)
        }
    }

    /// Select a broken path for proving the referee's sensitivity.
    pub fn break_resize(&self, variant: ResizeVariant) {
        self.display.output().variant = variant;
    }

    /// Read the currently visible texture. An asynchronous present can
    /// advance it after the transaction snapshot.
    #[must_use]
    pub fn visible_pixels(&self) -> Option<crate::image::Pixels> {
        self.script.read(self.display.visible()?)
    }

    /// Wait for a matching non-fallback texture, without requiring it to
    /// have met the native transaction deadline on a loaded test machine.
    pub fn wait_exact(&self, size: (u32, u32), timeout: Duration) -> Option<crate::image::Pixels> {
        self.script.read(self.display.wait_texture(size, false, timeout)?)
    }

    /// Wait for a pinned blit at the fallback deadline.
    pub fn wait_fallback(&self, size: (u32, u32), timeout: Duration) -> Option<crate::image::Pixels> {
        self.script.read(self.display.wait_texture(size, true, timeout)?)
    }

    /// Drain the display's actual presents.
    pub fn take_presents(&self) -> Vec<VirtualPresent> {
        std::mem::take(&mut self.display.output().presents)
    }

    /// Drain chart upload bytes since the last call.
    pub fn take_chart_uploads(&self) -> ChartUploads {
        std::mem::take(&mut self.display.output().chart_uploaded)
    }

    /// Drain reports produced by the UI pipeline.
    pub fn take_reports(&self) -> Vec<VirtualFrameReport> {
        self.reports.try_iter().collect()
    }

    /// Forward wheel input in the current presented frame.
    pub fn wheel(&self, point: (f32, f32), delta: (f32, f32), phase: crate::compositor::WheelPhase) {
        self.script.wheel(point, delta, phase);
    }

    /// Request a repaint from the scripted OS.
    pub fn expose(&self) {
        self.script.send(crate::compositor::thread::ToRender::Expose);
    }

    /// Change whether the render thread can see the window.
    pub fn visible(&self, visible: bool) {
        self.script.send(crate::compositor::thread::ToRender::Visible(visible));
    }

    /// Inject a failure into the render thread or its virtual surface.
    pub fn fault(&self, fault: VirtualFault) {
        use crate::compositor::thread::ToRender;
        use crate::gpu::Fault;
        self.script.send(match fault {
            VirtualFault::Outdated => ToRender::VirtualFault(Fault::Outdated),
            VirtualFault::LostSurface => ToRender::VirtualFault(Fault::Lost),
            VirtualFault::Timeout => ToRender::VirtualFault(Fault::Timeout),
            VirtualFault::Occluded => ToRender::VirtualFault(Fault::Occluded),
            VirtualFault::LostDevice => ToRender::LoseDevice,
            VirtualFault::RenderPanic => ToRender::Panic,
        });
    }
}

#[cfg(feature = "testing")]
struct ResizeFixture {
    pipeline: crate::app::Pipeline,
    report: crate::inspect::FrameReport,
    send: std::sync::mpsc::Sender<VirtualFrameReport>,
    actions: std::sync::mpsc::Receiver<FrameAction>,
}

#[cfg(feature = "testing")]
enum FrameAction {
    Hold(std::sync::mpsc::Receiver<()>, Duration),
    Panic,
}

#[cfg(feature = "testing")]
#[expect(clippy::panic, reason = "fault injection in the test UI thread")]
fn injected_layout_panic() -> ! {
    panic!("scripted UI layout panic");
}

/// UI layout and structure counts for one scripted resize frame.
#[cfg(feature = "testing")]
pub struct VirtualFrameReport {
    /// The pipeline's report for the frame.
    pub frame: crate::inspect::FrameReport,
    /// Structural changes made during the frame.
    pub structure: crate::component::StructureStats,
    /// The number of row layouts reported by the list window itself.
    pub list_rows: u64,
}

#[cfg(feature = "testing")]
crate::engine_local! {
    [Shared("a resize fixture measures only the live list's reported row layouts")]
    static RESIZE_ROWS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(feature = "testing")]
pub(crate) fn note_resize_rows(rows: u64) {
    if !crate::engine::is_cold() {
        RESIZE_ROWS.try_initialized(|count| count.set(count.get().saturating_add(rows)));
    }
}

#[cfg(feature = "testing")]
impl crate::window::WindowHandler for ResizeFixture {
    fn frame(
        &mut self,
        target: &mut dyn crate::compositor::Compose,
        begin: crate::compositor::MainFrame,
        size: (u32, u32),
        scale: f32,
    ) {
        match self.actions.try_recv() {
            Ok(FrameAction::Hold(release, duration)) => {
                release.recv_timeout(duration).ok();
            }
            Ok(FrameAction::Panic) => injected_layout_panic(),
            Err(_) => {}
        }
        let before = crate::component::structure_stats();
        RESIZE_ROWS.with(|count| count.set(0));
        self.pipeline.draw_with(target, begin, size, scale, &mut self.report);
        self.send
            .send(VirtualFrameReport {
                frame: self.report.clone(),
                structure: crate::component::structure_stats().since(before),
                list_rows: RESIZE_ROWS.with(std::cell::Cell::get),
            })
            .ok();
    }

    fn take_scroll(&mut self, pulled: crate::compositor::Pulled) -> bool {
        self.pipeline.take_pulled(&pulled)
    }

    fn take_gesture(&mut self, gesture: crate::compositor::HandedGesture) {
        self.pipeline.take_gesture(gesture);
    }

    fn hand_gesture(&mut self) -> Option<crate::compositor::HandedGesture> {
        self.pipeline.hand_gesture()
    }

    fn input(&mut self, input: crate::window::Input, shown: &crate::compositor::Shown) -> bool {
        self.pipeline.input_shown(input, shown).redraw
    }

    fn cursor(&self) -> Cursor {
        self.pipeline.cursor()
    }

    fn ime_target(&mut self) -> Option<crate::interact::ImeTarget> {
        self.pipeline.ime_target()
    }

    fn access_update(&mut self, scale: f32, title: &str) -> accesskit::TreeUpdate {
        self.pipeline.access_update(scale, title)
    }

    fn access_reset(&mut self) {
        self.pipeline.access_reset();
    }

    fn idle(&mut self, _: &mut dyn crate::compositor::Compose) -> crate::window::Wake {
        crate::window::Wake::default()
    }

    fn focused(&mut self) -> bool {
        self.pipeline.reload_text_settings()
    }

    fn resized(&mut self, size: (f32, f32)) {
        self.pipeline.told_size(size);
    }

    fn visible(&mut self, visible: bool) {
        self.pipeline.told_visible(visible);
    }

    fn renderer_lost(&mut self) {
        self.pipeline.recommit();
    }

    fn chrome(&mut self, _: crate::window::Chrome) -> bool {
        false
    }

    fn window_actions(&mut self) -> Vec<crate::window::WindowAction> {
        Vec::new()
    }
}

/// A retained million-row list next to a plot with a million samples.
#[cfg(feature = "testing")]
pub fn resize_workload() -> Box<dyn Fn() -> Element> {
    resize_workload_with(1_000_000, 1_000_000)
}

/// The same resize workload with independent list and chart sizes.
#[cfg(feature = "testing")]
pub fn resize_workload_with(row_count: u64, sample_count: i64) -> Box<dyn Fn() -> Element> {
    use crate::chunk::plot::{line, plot, series};
    use crate::list::{ListState, virtual_each};

    let points = series();
    for start in (0..sample_count).step_by(250_000) {
        let xs: Vec<_> = (start..start.saturating_add(250_000).min(sample_count)).collect();
        let ys: Vec<_> = xs
            .iter()
            .map(|i| f64::from(u32::try_from(i.rem_euclid(97)).unwrap_or(0)) / 96.0)
            .collect();
        points.append(&xs, &ys);
    }
    let list = ListState::new(20.0);
    Box::new(move || {
        let rows = virtual_each(
            &list,
            move || row_count,
            |i| i,
            |row| {
                let color = if row.key().is_multiple_of(2) {
                    Color::hex(0xdce7f2)
                } else {
                    Color::WHITE
                };
                div().width(pct(100.0)).height(20.0).background(color)
            },
        );
        let graph = plot()
            .x(100_000, 900_000)
            .y(0.0, 1.0)
            .mark(line(points).color(Color::hex(0x065b9b)))
            .build();
        div()
            .size(pct(100.0))
            .display(Display::Flex)
            .background(Color::WHITE)
            .child(rows.width(pct(40.0)).height(pct(100.0)))
            .child(graph.width(pct(60.0)).height(pct(100.0)))
            .into_element()
    })
}

mod motion_check;
pub use motion_check::MotionCheck;

#[cfg(feature = "testing")]
pub mod phase;

crate::engine_local! {
    [Shared("tests vary hash table construction across entire checks")] static HASH_SEED: std::cell::Cell<u64> =
        const { std::cell::Cell::new(crate::hash::SEED) };
}

pub(crate) fn hash_seed() -> u64 {
    // Test configuration is set before any of the tables are built.
    // Looking it up never initializes TLS, enters a piece, or records
    // an engine-state read in a piece's initializer (ADR-0034, S8).
    HASH_SEED
        .try_initialized(std::cell::Cell::get)
        .unwrap_or(crate::hash::SEED)
}

/// Run `f` with the given seed for newly constructed `gui::hash`
/// hashers, including those constructed by a check. Existing hashers
/// keep their seed. Restores the previous seed even if `f` panics.
pub fn with_hash_seed<R>(seed: u64, f: impl FnOnce() -> R) -> R {
    struct Restore(u64);

    impl Drop for Restore {
        fn drop(&mut self) {
            HASH_SEED.set(self.0);
        }
    }

    let _restore = Restore(HASH_SEED.replace(seed));
    f()
}

#[cfg(test)]
pub(crate) const DRAIN_HASH_SEEDS: [u64; 2] = [0x51ed, 0xd280_0000_ffff];

#[cfg(test)]
pub(crate) fn drain_order_keys() -> Vec<u8> {
    let mut keys: Vec<_> = (0..64).collect();
    let mut rng = Rng::new(0xd280);
    for i in (1..64).rev() {
        keys.swap(i, rng.index(i.saturating_add(1)));
    }
    keys
}
#[cfg(debug_assertions)]
pub(crate) use motion_check::{check_backdrops, ui_epoch, ui_written};

// ── Checks ───────────────────────────────────────────────────────────────────

/// Run `f` in a check of this thread's engine, as a frame's check runs its
/// build: for a test of another crate's per-thread state (ADR-0034, S10).
/// The production operation is the pipeline's check of a frame, with a
/// closed report ([`crate::engine::CheckReport`]); this hook is the only
/// raw closure entry outside `gui`, is for tests, and is not in a release
/// build.
///
/// `f` and what it gives back are `'static`, as every body the engine runs
/// in a check is (a render, an effect): no borrow of live state, so no
/// value lent to the caller, can be carried into a check, however the
/// caller was reached (a closure, a trait method, a drop, another thread;
/// ADR-0035 D4). What `f` can reach it reaches by handle, through the
/// world checks.
///
/// ```compile_fail,E0521
/// // Codex F1b r2: a check opened from a payload's `Debug`, its body
/// // borrowing the payload a world cell lends.
/// struct Probe(std::cell::Cell<u8>);
/// impl std::fmt::Debug for Probe {
///     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
///         write!(f, "{:?}", gui::testing::check(|| self.0.set(9)))
///     }
/// }
/// ```
///
/// ```compile_fail,E0521
/// // Codex F1b r2: a scoped thread carrying a lent `&mut` into a check.
/// let live = gui::engine::WorldRefCell::new("counter", 7);
/// live.with_mut(|slot| {
///     std::thread::scope(|scope| {
///         scope.spawn(move || gui::testing::in_check(move || *slot = 9));
///     });
/// });
/// ```
///
/// # Panics
/// `f` panicked (its panic goes on, as a string); the check faulted, was
/// dropped at a site that cannot answer in one, or the thread is poisoned.
#[doc(hidden)]
#[cfg(debug_assertions)]
pub fn in_check<R: 'static>(f: impl FnOnce() -> R + 'static) -> R {
    crate::engine::in_cold_frame(f)
}

/// [`in_check`], its end said in the closed report, as a frame's check
/// says it: its result if it stands, else why not. `f` is `'static`, as
/// [`in_check`]'s is. A check opened while user code runs (inside a lend
/// of world state, a render, an effect) is refused, its body never run:
/// `Skipped` naming `InUserCode` (ADR-0035 D4's run-time rule).
///
/// ```compile_fail,E0597
/// // Codex F1b r2: a check writing a collection row it borrows.
/// let rows = gui::reactive::Collection::new([std::cell::Cell::new(7)]);
/// let snapshot = rows.snapshot();
/// let row = snapshot.get(0).unwrap();
/// let _ = gui::testing::check(|| row.set(9));
/// ```
///
/// # Errors
/// The check did not stand: why.
#[doc(hidden)]
#[cfg(debug_assertions)]
pub fn check<R: 'static>(f: impl FnOnce() -> R + 'static) -> Result<R, crate::engine::CheckReport> {
    use crate::engine::{CheckReport, Ended, Mismatch};
    match crate::engine::fork(f) {
        Ended::Kept(out) => Ok(out),
        Ended::Dropped(site) => Err(CheckReport::Skipped(site.to_owned())),
        Ended::Cancelled => Err(CheckReport::Cancelled),
        Ended::Poisoned => Err(CheckReport::Skipped(String::from("poisoned"))),
        Ended::Panicked(said) => Err(CheckReport::Mismatch(Mismatch::Panicked(said))),
        Ended::Faulted(fault) => Err(CheckReport::Faulted(fault.to_string())),
    }
}

// ── Seeds ────────────────────────────────────────────────────────────────────

/// The seeds a randomized test or bench runs, in order: `0..iterations`
/// then `explicit` (the default single iteration dropped when there are
/// explicit seeds); with `$SEED` set, `SEED..SEED + iterations` alone.
/// `$ITERATIONS` replaces `iterations`. One `SEED` repeats either.
#[must_use]
pub fn seeds(iterations: u64, explicit: &[u64]) -> Vec<u64> {
    let iterations = env_number("ITERATIONS").unwrap_or(iterations);
    seeds_from(iterations, explicit, env_number("SEED"))
}

fn env_number(name: &str) -> Option<u64> {
    let value = std::env::var(name).ok()?;
    match value.trim().parse() {
        Ok(n) => Some(n),
        Err(_) => {
            eprintln!("{name}={value:?} is not a number; ignored");
            None
        }
    }
}

fn seeds_from(iterations: u64, explicit: &[u64], env_seed: Option<u64>) -> Vec<u64> {
    match env_seed {
        Some(seed) => (seed..seed.saturating_add(iterations)).collect(),
        None if iterations == 1 && !explicit.is_empty() => explicit.to_vec(),
        None => (0..iterations).chain(explicit.iter().copied()).collect(),
    }
}

/// Run `test` once per seed of [`seeds`]`(iterations, explicit)`; a seed
/// that fails is printed with how to run it alone, and its panic goes on.
pub fn run_seeded(iterations: u64, explicit: &[u64], mut test: impl FnMut(u64)) {
    let all = seeds(iterations, explicit);
    let many = all.len() > 1;
    for seed in all {
        if let Err(panic) = panic::catch_unwind(AssertUnwindSafe(|| test(seed))) {
            if many {
                eprintln!("failing seed: {seed}; run it alone with SEED={seed} ITERATIONS=1");
            }
            panic::resume_unwind(panic);
        }
    }
}

// ── Measured and cold passes ─────────────────────────────────────────────────

/// Which of a measuring test's two runs this is. A test that counts what a
/// frame allocates or visits cannot run with the cold check on (the check
/// allocates and visits too), so [`both_passes`] runs its body twice: the
/// [`Pass::Measured`] run with the check off, asserting the measurements,
/// then the [`Pass::Cold`] run with every frame checked against one built
/// cold (ADR-0013), the measurement asserts skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// Collect counts for the live frame with the cold referee disabled.
    Measured,
    /// Check frame output against a cold rebuild and skip measurement assertions.
    Cold,
}

impl Pass {
    /// Set `s` up for this pass: cold check off for the measured one, on for
    /// the cold one (nothing in a release build, which has no check).
    pub fn scenario(self, s: &mut crate::Scenario) {
        s.check_cold(self == Self::Cold);
    }

    /// Run `assert` (a measurement's assertions) in the measured pass only.
    pub fn measured(self, assert: impl FnOnce()) {
        if self == Self::Measured {
            assert();
        }
    }
}

/// Run `body` as the measured pass, then, in a build with the cold check,
/// as the cold one.
pub fn both_passes(body: impl Fn(Pass)) {
    body(Pass::Measured);
    if cfg!(debug_assertions) {
        body(Pass::Cold);
    }
}

// ── Rng ──────────────────────────────────────────────────────────────────────

pub use crate::random::seeded::Rng;

// ── Scheduler ────────────────────────────────────────────────────────────────

/// A task: what one step of a thread, an input or a frame does.
type Run = Box<dyn FnOnce(&mut Scheduler)>;

struct Task {
    name: String,
    run: Run,
}

/// Tasks run one at a time in an order the seed decides, on a fake clock.
///
/// A ready task is picked at random from all that are ready; a task made
/// with a delay is ready once the clock reaches it. The clock is `gui`'s
/// scripted clock ([`clock::script`]): moving it runs `gui`'s timers that
/// fall due on the way, at their own times. Tasks run on the calling thread,
/// so another thread's sends are tasks that call a mailbox's `Sender`; the
/// mail arrives where the test (or a `Scenario`'s frame) delivers it.
pub struct Scheduler {
    seed: u64,
    rng: Rng,
    ready: Vec<Task>,
    /// Tasks waiting for the clock: when due, in the order made.
    later: Vec<(Duration, u64, Task)>,
    now: Duration,
    made: u64,
    log: Vec<String>,
    /// How many tasks one [`Self::run_until_parked`] may run.
    limit: usize,
    /// The script it drives the clock with while it lives ([`clock::ScriptHold`]).
    _script: clock::ScriptHold,
}

impl Scheduler {
    /// A scheduler walking `seed`'s order, taking over `gui`'s clock at zero.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        clock::cancel_all();
        let script = clock::script_held(Duration::ZERO);
        Self {
            _script: script,
            seed,
            rng: Rng::new(seed),
            ready: Vec::new(),
            later: Vec::new(),
            now: Duration::ZERO,
            made: 0,
            log: Vec::new(),
            limit: 100_000,
        }
    }

    /// Return the original seed so a failing scheduling order can be replayed.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// The generator tasks draw from: what they choose is part of the seed's run.
    pub fn rng(&mut self) -> &mut Rng {
        &mut self.rng
    }

    /// The clock's time since the scheduler started.
    #[must_use]
    pub fn now(&self) -> Duration {
        self.now
    }

    /// Run at most `limit` tasks in one [`Self::run_until_parked`].
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
    }

    /// Make `run` ready now.
    pub fn spawn(&mut self, name: impl Into<String>, run: impl FnOnce(&mut Self) + 'static) {
        self.ready.push(Task {
            name: name.into(),
            run: Box::new(run),
        });
    }

    /// Make `run` ready once the clock has moved `delay` on.
    pub fn spawn_after(&mut self, delay: Duration, name: impl Into<String>, run: impl FnOnce(&mut Self) + 'static) {
        if delay.is_zero() {
            return self.spawn(name, run);
        }
        self.made = self.made.saturating_add(1);
        let task = Task {
            name: name.into(),
            run: Box::new(run),
        };
        self.later.push((self.now.saturating_add(delay), self.made, task));
    }

    /// A delay below `max`, drawn from the seed (a thread's random latency).
    pub fn random_delay(&mut self, max: Duration) -> Duration {
        let micros = u64::try_from(max.as_micros()).unwrap_or(u64::MAX);
        Duration::from_micros(self.rng.below(micros.max(1)))
    }

    /// Run one ready task, picked at random; whether there was one.
    pub fn tick(&mut self) -> bool {
        if self.ready.is_empty() {
            return false;
        }
        let i = self.rng.index(self.ready.len());
        let task = self.ready.swap_remove(i);
        self.log
            .push(format!("{:>9.3}ms {}", self.now.as_secs_f64() * 1000.0, task.name));
        (task.run)(self);
        true
    }

    /// Run ready tasks (and those they make ready) until none is left; the
    /// clock does not move. Panics past the task limit, naming the seed: a
    /// run that never parks is a livelock.
    pub fn run_until_parked(&mut self) {
        let mut ran = 0_usize;
        while self.tick() {
            ran = ran.saturating_add(1);
            assert!(
                ran <= self.limit,
                "seed {}: did not park after {} tasks; the last ran:\n{}",
                self.seed,
                self.limit,
                self.log
                    .get(self.log.len().saturating_sub(12)..)
                    .unwrap_or_default()
                    .join("\n")
            );
        }
    }

    /// Move the clock `by` on: at each time a task falls due on the way,
    /// `gui`'s timers due by then run, the task becomes ready, and everything
    /// ready runs until parked.
    pub fn advance_clock(&mut self, by: Duration) {
        let to = self.now.saturating_add(by);
        while let Some(due) = self.next_due().filter(|&d| d <= to) {
            self.move_to(due);
            self.run_until_parked();
        }
        self.move_to(to);
        self.run_until_parked();
    }

    /// Move the clock to the next task that waits for it, and run until
    /// parked; whether one waited.
    pub fn advance_to_next(&mut self) -> bool {
        let Some(due) = self.next_due() else {
            return false;
        };
        self.move_to(due);
        self.run_until_parked();
        true
    }

    /// Run until parked, then follow the clock until no task waits for it.
    pub fn run_to_end(&mut self) {
        self.run_until_parked();
        while self.advance_to_next() {}
    }

    fn next_due(&self) -> Option<Duration> {
        self.later.iter().map(|(due, _, _)| *due).min()
    }

    fn move_to(&mut self, to: Duration) {
        self.now = self.now.max(to);
        clock::advance_to(self.now);
        let now = self.now;
        let mut due: Vec<(Duration, u64, Task)> = Vec::new();
        let mut i = 0;
        while i < self.later.len() {
            if self.later.get(i).is_some_and(|(d, _, _)| *d <= now) {
                due.push(self.later.swap_remove(i));
            } else {
                i = i.saturating_add(1);
            }
        }
        due.sort_by_key(|(d, n, _)| (*d, *n));
        self.ready.extend(due.into_iter().map(|(_, _, t)| t));
    }

    /// Whether nothing is ready and nothing waits for the clock.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.ready.is_empty() && self.later.is_empty()
    }

    /// The tasks run so far, each with the clock's time: the same seed
    /// gives the same log.
    #[must_use]
    pub fn log(&self) -> &[String] {
        &self.log
    }
}

// ── Random element trees ─────────────────────────────────────────────────────

/// How a [`RandomTree`] grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topology {
    /// Every node a child of the root.
    Wide,
    /// Every node a child of the one before it (a chain, capped at [`MAX_DEPTH`]).
    Deep,
    /// Each node under a node picked anywhere in the tree.
    Mixed,
    /// Mostly one deep branch, now and then a child of the root.
    Narrow,
}

impl Topology {
    /// All generator shapes in the order selected by successive seeds from zero.
    pub const ALL: [Self; 4] = [Self::Wide, Self::Deep, Self::Mixed, Self::Narrow];

    /// The topology a seed picks.
    #[must_use]
    pub fn of_seed(seed: u64) -> Self {
        match seed.checked_rem(4).unwrap_or(0) {
            0 => Self::Wide,
            1 => Self::Deep,
            2 => Self::Mixed,
            _ => Self::Narrow,
        }
    }
}

/// How deep a [`RandomTree`] nests: deeper would be a recursion test, not a
/// layout one (building and laying out a node recurses into its children).
pub const MAX_DEPTH: usize = 48;

/// What a generated node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Column,
    Row,
    Wrap,
    Grid,
    Text,
    Fixed,
}

#[derive(Clone, Debug, PartialEq)]
struct Node {
    key: u64,
    parent: Option<usize>,
    depth: usize,
    kind: Kind,
    /// A size in px when fixed (a box), else sized by content.
    size: Option<(f32, f32)>,
    pad: f32,
    gap: f32,
    grow: bool,
    color: u32,
    words: usize,
}

const PALETTE: [u32; 6] = [
    0x00e2_e8f0,
    0x00c7_d2fe,
    0x00fd_e68a,
    0x00bb_f7d0,
    0x00fe_cdd3,
    0x00e9_d5ff,
];
const WORDS: [&str; 12] = [
    "alpha", "layout", "frame", "signal", "paint", "chunk", "glyph", "scroll", "list", "row", "text", "node",
];

/// A seeded element tree of a given size and shape, and seeded edits to it.
///
/// The tree is a model (a list of nodes with parents); [`Self::element`]
/// builds `gui` elements from it, each keyed, so an edit reads to the
/// pipeline as the same edit a real app makes.
#[derive(Clone, Debug, PartialEq)]
pub struct RandomTree {
    nodes: Vec<Node>,
    next_key: u64,
    topology: Topology,
    parent_override: crate::Signal<bool>,
}

impl RandomTree {
    /// `count` nodes under a root, shaped by `topology`, drawn from `seed`.
    #[must_use]
    pub fn new(seed: u64, count: usize, topology: Topology) -> Self {
        let mut rng = Rng::new(seed);
        let mut tree = Self {
            nodes: vec![Node {
                key: 0,
                parent: None,
                depth: 0,
                kind: Kind::Column,
                size: None,
                pad: 4.0,
                gap: 2.0,
                grow: false,
                color: 0x00ff_ffff,
                words: 0,
            }],
            next_key: 1,
            topology,
            parent_override: crate::Signal::new(seed & 1 != 0),
        };
        for _ in 0..count {
            let parent = tree.parent_for_new(&mut rng);
            tree.add(&mut rng, parent);
        }
        tree
    }

    /// Nodes, the root included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the tree contains no nodes. A newly generated tree includes its root.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn container(&self, i: usize) -> bool {
        self.nodes
            .get(i)
            .is_some_and(|n| !matches!(n.kind, Kind::Text | Kind::Fixed) && n.depth < MAX_DEPTH)
    }

    fn parent_for_new(&self, rng: &mut Rng) -> usize {
        let last = self.nodes.len().saturating_sub(1);
        let wanted = match self.topology {
            Topology::Wide => 0,
            Topology::Deep => last,
            Topology::Mixed => rng.index(self.nodes.len()),
            Topology::Narrow => {
                if rng.chance(0.8) {
                    last
                } else {
                    0
                }
            }
        };
        // Up to the nearest node that takes children.
        let mut at = Some(wanted);
        while let Some(i) = at {
            if self.container(i) {
                return i;
            }
            at = self.nodes.get(i).and_then(|n| n.parent);
        }
        0
    }

    fn add(&mut self, rng: &mut Rng, parent: usize) {
        let depth = self.nodes.get(parent).map_or(0, |p| p.depth.saturating_add(1));
        let kind = *rng
            .pick(&[
                Kind::Column,
                Kind::Row,
                Kind::Wrap,
                Kind::Grid,
                Kind::Text,
                Kind::Text,
                Kind::Fixed,
            ])
            .unwrap_or(&Kind::Text);
        let size = (kind == Kind::Fixed).then(|| {
            let w = crate::convert::u32_to_f32(u32::try_from(rng.below(120)).unwrap_or(0).saturating_add(8));
            let h = crate::convert::u32_to_f32(u32::try_from(rng.below(48)).unwrap_or(0).saturating_add(8));
            (w, h)
        });
        let node = Node {
            key: self.next_key,
            parent: Some(parent),
            depth,
            kind,
            size,
            pad: crate::convert::u32_to_f32(u32::try_from(rng.below(4)).unwrap_or(0).saturating_mul(2)),
            gap: crate::convert::u32_to_f32(u32::try_from(rng.below(3)).unwrap_or(0).saturating_mul(2)),
            grow: rng.chance(0.25),
            color: *rng.pick(&PALETTE).unwrap_or(&PALETTE[0]),
            words: usize::try_from(rng.below(6).saturating_add(1)).unwrap_or(1),
        };
        self.next_key = self.next_key.saturating_add(1);
        self.nodes.push(node);
    }

    /// One seeded edit: add a node, remove a subtree, restyle, retext or
    /// move a node; what it did, to log.
    pub fn mutate(&mut self, rng: &mut Rng) -> String {
        let n = self.nodes.len();
        let pick = if n > 1 {
            rng.index(n.saturating_sub(1)).saturating_add(1)
        } else {
            0
        };
        match rng.below(6) {
            5 => {
                self.toggle_parent_override();
                "toggle parent style".to_owned()
            }
            0 | 1 if n > 1 || pick == 0 => {
                let parent = self.parent_for_new(rng);
                self.add(rng, parent);
                format!("add under #{}", self.nodes.get(parent).map_or(0, |p| p.key))
            }
            2 if n > 2 => {
                let key = self.nodes.get(pick).map_or(0, |x| x.key);
                let gone = self.remove(pick);
                format!("remove #{key} ({gone} nodes)")
            }
            3 if n > 1 => {
                let Some(node) = self.nodes.get_mut(pick) else {
                    return "nothing".to_owned();
                };
                node.words = usize::try_from(rng.below(8).saturating_add(1)).unwrap_or(1);
                node.pad = crate::convert::u32_to_f32(u32::try_from(rng.below(4)).unwrap_or(0).saturating_mul(2));
                format!("retext #{}", node.key)
            }
            _ if n > 1 => {
                let color = *rng.pick(&PALETTE).unwrap_or(&PALETTE[0]);
                let grow = rng.chance(0.5);
                let Some(node) = self.nodes.get_mut(pick) else {
                    return "nothing".to_owned();
                };
                node.color = color;
                node.grow = grow;
                if let Some((w, h)) = node.size.as_mut() {
                    *w = (*w + 8.0).min(160.0);
                    *h = (*h + 4.0).min(64.0);
                }
                format!("restyle #{}", node.key)
            }
            _ => {
                self.add(rng, 0);
                "add under #0".to_owned()
            }
        }
    }

    /// Remove node `i` and everything under it; how many went.
    fn remove(&mut self, i: usize) -> usize {
        let mut gone = vec![false; self.nodes.len()];
        if let Some(g) = gone.get_mut(i) {
            *g = true;
        }
        // Parents come before their children in the list.
        for j in i.saturating_add(1)..self.nodes.len() {
            let under = self
                .nodes
                .get(j)
                .and_then(|n| n.parent)
                .is_some_and(|p| gone.get(p).copied().unwrap_or(false));
            if let (true, Some(g)) = (under, gone.get_mut(j)) {
                *g = true;
            }
        }
        let mut new_index = vec![0_usize; self.nodes.len()];
        let mut kept = Vec::with_capacity(self.nodes.len());
        for (j, node) in std::mem::take(&mut self.nodes).into_iter().enumerate() {
            if gone.get(j).copied().unwrap_or(false) {
                continue;
            }
            if let Some(slot) = new_index.get_mut(j) {
                *slot = kept.len();
            }
            kept.push(node);
        }
        for node in &mut kept {
            node.parent = node.parent.and_then(|p| new_index.get(p).copied());
        }
        let removed = gone.iter().filter(|g| **g).count();
        self.nodes = kept;
        removed
    }

    /// Change only the parent's placement style, leaving the tree model intact.
    pub fn toggle_parent_override(&self) {
        self.parent_override.update(|on| *on = !*on);
    }

    /// Mount the model by key. A row finds its current data by key after an edit,
    /// even when a removal shifts its index in the model.
    pub fn mounted(tree: crate::Signal<Self>) -> Element {
        let children = crate::Computed::new(move || {
            tree.with(|model| {
                let mut children = crate::hash::Map::<u64, Vec<u64>>::default();
                for node in &model.nodes {
                    if let Some(parent) = node.parent.and_then(|p| model.nodes.get(p)) {
                        children.entry(parent.key).or_default().push(node.key);
                    }
                }
                children
            })
        });
        Self::mounted_node(tree, children, 0)
    }

    fn mounted_node(
        tree: crate::Signal<Self>,
        children: crate::Computed<crate::hash::Map<u64, Vec<u64>>>,
        key: u64,
    ) -> Element {
        let current = crate::Computed::new(move || {
            tree.with(|model| {
                let i = model.nodes.binary_search_by_key(&key, |n| n.key).ok()?;
                Some((i, model.nodes.get(i)?.clone()))
            })
        });
        let Some((_, initial)) = current.get_untracked() else {
            return Element::Empty;
        };
        let active = tree.with_untracked(|m| m.parent_override);
        let content = div().key(key);
        let content = match initial.kind {
            Kind::Text => content.child(
                crate::text_bound(move || {
                    current.with(|n| {
                        n.as_ref().map_or_else(String::new, |(i, n)| {
                            (0..n.words)
                                .filter_map(|j| WORDS.get(i.saturating_add(j).checked_rem(WORDS.len())?).copied())
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                    })
                })
                .text_size(14.0)
                .line_height(20.0),
            ),
            Kind::Fixed => content,
            kind => {
                let container = match kind {
                    Kind::Grid => content
                        .display(Display::Grid)
                        .grid_columns(Tracks::repeat(3, Track::Fr(1.0))),
                    Kind::Wrap => content
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Row)
                        .flex_wrap(true),
                    Kind::Row => content.display(Display::Flex).flex_direction(FlexDirection::Row),
                    _ => content.display(Display::Flex).flex_direction(FlexDirection::Column),
                };
                container.child(crate::component::each(
                    move || children.with(|by_parent| by_parent.get(&key).cloned().unwrap_or_default()),
                    |k| *k,
                    move |row| Self::mounted_node(tree, children, row.key()),
                ))
            }
        };
        let node = content.into_element().restyle(move |style| {
            current.with(|n| {
                let Some((_, n)) = n else { return style };
                let mut style = style.padding(n.pad);
                if n.grow {
                    style = style.flex(Flex::grow(1.0));
                }
                if n.kind != Kind::Text {
                    style = style.background(Color::hex(n.color));
                }
                if let Some((w, h)) = n.size {
                    style = style.width(w).height(h);
                    if active.get() {
                        style = if key & 4 != 0 {
                            style.padding(12.0)
                        } else {
                            style.width(177.0)
                        };
                    }
                } else if n.kind != Kind::Text {
                    style = style.gap(n.gap);
                }
                style
            })
        });
        if initial.kind == Kind::Fixed && key & 3 == 0 {
            crate::once::component(move || crate::component::show(|| true, move || node.clone()))
                .key(key)
                .into_element()
        } else if initial.kind == Kind::Fixed && key & 1 == 0 {
            crate::once::component(move || node).key(key).into_element()
        } else {
            node
        }
    }

    /// Independently build the current model from scratch.
    #[must_use]
    pub fn element(&self) -> Element {
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(list) = n.parent.and_then(|p| children.get_mut(p)) {
                list.push(i);
            }
        }
        self.build(0, &children)
    }

    fn build(&self, i: usize, children: &[Vec<usize>]) -> Element {
        let Some(n) = self.nodes.get(i) else {
            return Element::Empty;
        };
        if let Some((w, h)) = n.size {
            let active = self.parent_override;
            let pad = n.key & 4 != 0;
            let place = move |s: crate::Style| {
                if !active.get() {
                    s
                } else if pad {
                    s.padding(12.0)
                } else {
                    s.width(177.0)
                }
            };
            let leaf = move |n: &Node, w, h| {
                let d = div()
                    .key(n.key)
                    .background(Color::hex(n.color))
                    .padding(n.pad)
                    .height(h)
                    .when(n.grow, |d| d.flex(Flex::grow(1.0)));
                if n.key & 2 == 0 { d.width(w) } else { d.width(move || w) }
            };
            return leaf(n, w, h).into_element().restyle(place);
        }
        if n.kind == Kind::Text {
            let words: Vec<&str> = (0..n.words)
                .map(|w| {
                    WORDS
                        .get((w.saturating_add(i)).checked_rem(WORDS.len()).unwrap_or(0))
                        .copied()
                        .unwrap_or("x")
                })
                .collect();
            return div()
                .key(n.key)
                .padding(n.pad)
                .when(n.grow, |d| d.flex(Flex::grow(1.0)))
                .child(text(words.join(" ")).text_size(14.0).line_height(20.0))
                .into_element();
        }
        let mut d = div()
            .key(n.key)
            .background(Color::hex(n.color))
            .padding(n.pad)
            .gap(n.gap);
        d = match n.kind {
            Kind::Row => d.display(Display::Flex).flex_direction(FlexDirection::Row),
            Kind::Wrap => d
                .display(Display::Flex)
                .flex_direction(FlexDirection::Row)
                .flex_wrap(true),
            Kind::Grid => d.display(Display::Grid).grid_columns(Tracks::repeat(3, Track::Fr(1.0))),
            Kind::Fixed => d,
            Kind::Column | Kind::Text => d.display(Display::Flex).flex_direction(FlexDirection::Column),
        };
        if n.grow {
            d = d.flex(Flex::grow(1.0));
        }
        let kids: Vec<Element> = children
            .get(i)
            .map(|list| list.iter().map(|&c| self.build(c, children)).collect())
            .unwrap_or_default();
        d.children(kids).into_element()
    }
}

#[cfg(test)]
#[expect(clippy::arithmetic_side_effects, reason = "test values are small")]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn seeds_follow_iterations_explicit_seeds_and_the_seed_variable() {
        assert_eq!(seeds_from(1, &[], None), [0]);
        assert_eq!(seeds_from(3, &[], None), [0, 1, 2]);
        assert_eq!(seeds_from(1, &[10, 20], None), [10, 20]);
        assert_eq!(seeds_from(2, &[10], None), [0, 1, 10]);
        assert_eq!(seeds_from(1, &[10], Some(7)), [7]);
        assert_eq!(
            seeds_from(2, &[10], Some(7)),
            [7, 8],
            "SEED starts the iterations, alone"
        );
    }

    #[test]
    fn every_seed_walks_its_own_way_and_the_same_seed_the_same() {
        let walk = |seed| {
            let mut r = Rng::new(seed);
            (0..8).map(|_| r.next_u64()).collect::<Vec<_>>()
        };
        assert_eq!(walk(0), walk(0));
        assert_ne!(walk(0), walk(1));
        assert!(walk(0).iter().all(|&x| x != 0), "seed 0 is not stuck at zero");
    }

    /// A run of `seed`: producers that send with random delays, the log of what ran.
    fn produce(seed: u64) -> (Vec<String>, Vec<u32>) {
        let got = Rc::new(RefCell::new(Vec::new()));
        let mut s = Scheduler::new(seed);
        for p in 0..4_u32 {
            let got = Rc::clone(&got);
            s.spawn(format!("producer {p}"), move |s| step(s, p, 0, got));
        }
        fn step(s: &mut Scheduler, p: u32, n: u32, got: Rc<RefCell<Vec<u32>>>) {
            got.borrow_mut().push(p * 100 + n);
            if n < 5 {
                let delay = s.random_delay(Duration::from_millis(20));
                s.spawn_after(delay, format!("producer {p} step {}", n + 1), move |s| {
                    step(s, p, n + 1, got);
                });
            }
        }
        s.run_to_end();
        assert!(s.is_idle());
        let order = got.borrow().clone();
        (s.log().to_vec(), order)
    }

    #[test]
    fn a_seed_repeats_its_order_and_another_seed_takes_another() {
        let (log, order) = produce(3);
        assert_eq!(produce(3), (log, order.clone()), "the same seed, the same run");
        assert_eq!(order.len(), 24);
        let differs = (4..12).any(|seed| produce(seed).1 != order);
        assert!(differs, "other seeds interleave the producers otherwise");
        // Whatever the order, each producer's own steps stay in order.
        for p in 0..4 {
            let mine: Vec<u32> = order.iter().copied().filter(|v| v / 100 == p).collect();
            assert!(mine.windows(2).all(|w| w[0] < w[1]), "{mine:?}");
        }
    }

    #[test]
    fn the_clock_runs_gui_timers_at_their_times_among_the_tasks() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let mut s = Scheduler::new(9);
        let t = Rc::clone(&seen);
        clock::after(Duration::from_millis(15), move || {
            t.borrow_mut().push("timer".to_owned())
        });
        for at in [10_u64, 20] {
            let t = Rc::clone(&seen);
            s.spawn_after(Duration::from_millis(at), format!("task {at}"), move |_| {
                t.borrow_mut().push(format!("task {at}"));
            });
        }
        s.advance_clock(Duration::from_millis(30));
        assert_eq!(*seen.borrow(), ["task 10", "timer", "task 20"]);
        assert_eq!(s.now(), Duration::from_millis(30));
    }

    #[test]
    fn mail_from_producers_in_any_order_is_seen_glitch_free_and_whole() {
        use crate::reactive::{Computed, Effect, Signal, batch};
        run_seeded(24, &[], |seed| {
            let scope = crate::Scope::new();
            let (items, total, glitches) = scope.run(|| {
                let items = Signal::new(Vec::<u32>::new());
                let total = Signal::new(0_u64);
                let sum = Computed::new(move || items.with(|v| v.iter().map(|&x| u64::from(x)).sum::<u64>()));
                let glitches = Rc::new(RefCell::new(0_u32));
                let g = Rc::clone(&glitches);
                // An effect that sees the list and the total together: they
                // must agree whenever it runs.
                Effect::new(move || {
                    if sum.get() != total.get() {
                        *g.borrow_mut() += 1;
                    }
                });
                (items, total, glitches)
            });
            let sender = scope.run(|| {
                crate::mailbox(move |v: u32| {
                    batch(|| {
                        items.update(|list| list.push(v));
                        total.update(|t| *t += u64::from(v));
                    });
                })
            });
            let mut s = Scheduler::new(seed);
            for p in 0..3_u32 {
                for n in 0..4_u32 {
                    let tx = sender.clone();
                    let delay = s.random_delay(Duration::from_millis(30));
                    s.spawn_after(delay, format!("send {p}.{n}"), move |_| {
                        assert!(tx.send(p * 10 + n + 1).is_ok());
                    });
                }
            }
            // Mail is delivered at random points between sends, as frames fall.
            for k in 0..6 {
                let delay = s.random_delay(Duration::from_millis(30));
                s.spawn_after(delay, format!("deliver {k}"), |_| {
                    crate::mailbox::deliver();
                });
            }
            s.run_to_end();
            crate::mailbox::deliver();
            assert_eq!(*glitches.borrow(), 0, "seed {seed}: an effect saw old and new mixed");
            assert_eq!(items.with(Vec::len), 12, "seed {seed}: every message arrived");
            assert_eq!(
                total.get(),
                (0..3_u64)
                    .flat_map(|p| (0..4_u64).map(move |n| p * 10 + n + 1))
                    .sum::<u64>()
            );
            scope.dispose();
        });
    }

    #[test]
    fn a_random_tree_has_its_size_and_shape_and_edits_repeat_by_seed() {
        for topology in Topology::ALL {
            let tree = RandomTree::new(5, 300, topology);
            assert_eq!(tree.len(), 301);
            let deepest = tree.nodes.iter().map(|n| n.depth).max().unwrap_or(0);
            assert!(deepest <= MAX_DEPTH, "{topology:?} nests {deepest}");
            if topology == Topology::Wide {
                assert_eq!(deepest, 1);
            }
            let mut a = tree.clone();
            let mut b = tree;
            let (mut ra, mut rb) = (Rng::new(11), Rng::new(11));
            for _ in 0..50 {
                assert_eq!(a.mutate(&mut ra), b.mutate(&mut rb));
            }
            assert_eq!(a, b);
            assert!(
                a.nodes
                    .iter()
                    .skip(1)
                    .all(|n| n.parent.is_some_and(|p| p < a.nodes.len()))
            );
        }
        assert_ne!(
            RandomTree::new(1, 50, Topology::Mixed),
            RandomTree::new(2, 50, Topology::Mixed)
        );
    }
}
