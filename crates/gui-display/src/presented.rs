//! When a frame reached the screen (D488): Metal's presented handler on the
//! drawable a frame is presented with, reached through wgpu's
//! `SurfaceTexture::as_hal` (D487). The handler runs on a thread of Metal's
//! and only sends `(tag, when)` on a bounded channel; the render thread
//! drains it ([`PresentedFeed::take`]). `when` is `None` when Metal reports
//! the frame was never shown (a hidden window, a frame replaced first).

use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::Message as _;
use objc2::rc::Weak;
use objc2::runtime::ProtocolObject;
use objc2_metal::MTLDrawable;

/// Metal's presented handler: called with the drawable once it is shown or dropped.
type Handler = RcBlock<dyn Fn(std::ptr::NonNull<ProtocolObject<dyn MTLDrawable>>)>;

/// How many presented times may wait for the render thread.
const WAITING: usize = 32;

/// The sending half, one per window surface.
#[derive(Clone, Debug)]
pub struct PresentedSink(SyncSender<(u64, Option<Instant>)>);

/// The receiving half, on the render thread.
#[derive(Debug)]
pub struct PresentedFeed {
    rx: Receiver<(u64, Option<Instant>)>,
}

/// A sink and its feed.
#[must_use]
pub fn presented_channel() -> (PresentedSink, PresentedFeed) {
    let (tx, rx) = sync_channel(WAITING);
    (PresentedSink(tx), PresentedFeed { rx })
}

impl PresentedFeed {
    /// Hand each presented time that came since the last call to `f`, with its tag.
    pub fn take(&self, f: &mut dyn FnMut(u64, Option<Instant>)) {
        while let Ok((tag, when)) = self.rx.try_recv() {
            f(tag, when);
        }
    }
}

/// Ask Metal to report when `texture` reaches the screen, under `tag`.
/// Call before presenting it. Whether a report will come: false off Metal.
pub fn on_presented(texture: &wgpu::SurfaceTexture, tag: u64, sink: &PresentedSink) -> bool {
    let Some(drawable) = metal_drawable(texture) else {
        return false;
    };
    let weak = Weak::from_retained(&drawable);
    let sink = sink.0.clone();
    let handler: Handler = RcBlock::new(move |_: std::ptr::NonNull<ProtocolObject<dyn MTLDrawable>>| {
        let when = weak.load().map(|d| d.presentedTime()).and_then(instant_of_media_time);
        // Full or gone: the render thread is not draining, and the record keeps its estimate.
        let _unsent = sink.try_send((tag, when));
    });
    add_presented_handler(&drawable, &handler);
    true
}

#[expect(
    unsafe_code,
    reason = "reads the Metal drawable of an acquired surface texture (ADR-0029, site 37)"
)]
fn metal_drawable(texture: &wgpu::SurfaceTexture) -> Option<objc2::rc::Retained<ProtocolObject<dyn MTLDrawable>>> {
    // SAFETY: the guard is dropped before this returns, so no wgpu lock is held
    // when the caller presents; the drawable is only retained, never presented
    // or released through it, as wgpu's as_hal contract asks.
    let hal = unsafe { texture.as_hal::<wgpu::hal::api::Metal>() }?;
    Some(hal.drawable().retain())
}

#[expect(
    unsafe_code,
    reason = "adds a presented handler to a drawable before it is presented (ADR-0029, site 38)"
)]
fn add_presented_handler(drawable: &ProtocolObject<dyn MTLDrawable>, handler: &Handler) {
    // SAFETY: Metal copies the block, so it may be called after this returns
    // and from any thread; the block only reads the drawable through a weak
    // reference and sends on a channel, both of which are thread-safe.
    unsafe { drawable.addPresentedHandler(RcBlock::as_ptr(handler)) };
}

/// A Core Animation media time (seconds of the host clock, Metal's
/// `presentedTime`) as an `Instant`; `None` for Metal's 0, never shown.
fn instant_of_media_time(seconds: f64) -> Option<Instant> {
    if !(seconds.is_finite() && seconds > 0.0) {
        return None;
    }
    let (numer, denom) = crate::host_timebase();
    let now = Instant::now();
    let host_ns = u128::from(crate::host_ticks())
        .checked_mul(u128::from(numer))?
        .checked_div(u128::from(denom))?;
    let host = Duration::from_nanos(u64::try_from(host_ns).ok()?);
    let presented = Duration::try_from_secs_f64(seconds).ok()?;
    now.checked_sub(host.saturating_sub(presented))
}
