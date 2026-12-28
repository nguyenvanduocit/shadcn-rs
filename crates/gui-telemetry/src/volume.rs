//! Every volume number in one place (ADR-0051 §6, §7, §9).
//!
//! D310 (the owner, superseding D297's proposal) sets the volume: every UI frame's record is sent, within 500 KB of
//! logs per active minute and 125 MB per install per day. D304's numbers are what FIELD-SPIKE measured at the intake
//! (`docs/m10/field-spike.md`). Change them here and nowhere else.

use std::time::Duration;

/// A window: a fixed 10 s of session-monotonic time, aligned to the session start (§7).
pub(crate) const WINDOW_NS: u64 = 10_000_000_000;

/// D310: logs sent per active minute (window and frames logs, uncompressed JSON): 500 KB.
pub(crate) const ACTIVE_MINUTE_BYTES: usize = 512_000;
/// Windows in a minute.
pub(crate) const WINDOWS_PER_MINUTE: usize = 6;
/// D310: one install's logs per day (125 MB), everything sent: the hard cap.
pub(crate) const DAY_BYTES: u64 = 131_072_000;
/// D574: the part of the day kept for the session log, recorder incidents and the app's own logs (8 MB): warnings,
/// errors and measurements still go on a day whose frames spent the rest.
const LOGS_RESERVE_BYTES: u64 = 8_192_000;
/// The part of the day windows and RUM share. Past it a window keeps its `window` log first, then its frames in order
/// of interest; what is dropped is counted.
pub(crate) const RECORDS_DAY_BYTES: u64 = DAY_BYTES.saturating_sub(LOGS_RESERVE_BYTES);
/// The spool's most bytes (50 MB); the oldest windows are dropped first, and counted.
pub(crate) const SPOOL_BYTES: u64 = 52_428_800;

/// §6: the window profile's byte share (10 KB), measured on its encoding before deflate (≈ 1,200 stacks).
pub(crate) const PROFILE_SHARE: usize = 10_240;
/// A `frames` log's target size (48 KB, the per-log volume ceiling); a window has as many as its frames need. Larger
/// logs deflate their alike records better.
pub(crate) const FRAMES_LOG_TARGET: usize = 49_152;
/// §7: the per-log volume ceiling (48 KB): a names delta past it goes on in further logs.
pub(crate) const LOG_CEILING: usize = 49_152;
/// The most bytes of one name sent (a page, component or signal name); a longer one is cut and ends in `…`.
pub(crate) const NAME_BYTES: usize = 256;
/// Datadog's tag limit: the app's name, version and commit are cut to this many characters.
pub(crate) const TAG_CHARS: usize = 100;
/// The bytes of plain frames (no detector, jank, latency or baseline) a window holds for its `frames` logs (8 MB);
/// past it they are counted as unsent. Frames of interest are always held.
pub(crate) const MAX_HELD_BYTES: usize = 8_388_608;
/// §6: input to shown over this is a frame of interest (the input-latency detector's floor).
pub(crate) const LATENCY_BUDGET_US: u32 = 50_000;
/// A frame whose UI and render time reach this is a RUM long task.
pub(crate) const LONG_TASK: Duration = Duration::from_millis(50);

/// D304: the intake answers 202 and silently drops a log's attributes past about 1 MiB, so no log leaves at or over
/// this many bytes of JSON: its largest attribute is cut, never a key, and the cut counted.
pub(crate) const HARD_STOP: usize = 1_000_000;
/// D304: a request's most uncompressed JSON.
pub(crate) const BATCH_BYTES: usize = 5_000_000;
/// D304: a request's most logs.
pub(crate) const BATCH_LOGS: usize = 1000;

/// The bytes a window may send in all (its `window` log and its `frames` logs): an active minute's share.
pub(crate) fn window_bytes() -> usize {
    ACTIVE_MINUTE_BYTES
        .checked_div(WINDOWS_PER_MINUTE)
        .unwrap_or(ACTIVE_MINUTE_BYTES)
}
