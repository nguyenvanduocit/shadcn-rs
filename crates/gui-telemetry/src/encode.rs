//! The wire's byte-level pieces (ADR-0051 §4, §7; `tools/fixtures/field/README.md` is canonical): zlib and base64,
//! the `frames` blob's framing, the fields of a `FrameRecord` and its attribution entries the window summary reads,
//! and the hard stop per log.

use gui::observe::{PresentInput, ScrollGesture};
use gui::profile::Shows;
use serde_json::{Map, Value};

use crate::volume::HARD_STOP;

/// The UI record, attribution and profile version.
pub(crate) const VERSION: u8 = 1;
/// A `FrameRecord`'s bytes (§4.1).
pub(crate) const RECORD_BYTES: usize = 384;
/// An attribution block's header and one entry (§4.2).
const BLOCK_HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 28;
/// A `PresentRecord`'s bytes (§4.3).
pub(crate) const PRESENT_BYTES: usize = 64;
/// The UI times of a record, in its order (`record::UI_TIMES`).
pub(crate) const UI_FIELDS: [&str; 10] = [
    "input",
    "timers_mail",
    "effects",
    "build",
    "bindings",
    "layout",
    "shape",
    "paint",
    "commit",
    "forgiven",
];
/// `jank` codes (none first).
pub(crate) const JANK: [&str; 6] = ["none", "ui-cpu", "render-cpu", "gpu", "compositor", "stuffing"];
/// The ops that are timed (`Op` codes: Setup, Body, Binding, Effect, Handler, MailAnswer, TimerRun, LayoutRun,
/// Shape, Record, Encode, Upload): the waste summary counts these.
const TIMED_OPS: [u8; 12] = [0, 1, 4, 5, 6, 7, 8, 10, 13, 14, 16, 17];

/// `raw` as a blob travels (§7): zlib (HTTP `deflate`), then base64, in one string.
pub(crate) fn blob(raw: &[u8]) -> String {
    base64(&zlib(raw))
}

/// zlib, as `Content-Encoding: deflate` means (RFC 9110 §8.4.1.2).
pub(crate) fn zlib(raw: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(raw, 6)
}

/// Standard base64 with padding.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let digit = |word: u32, shift: u32| {
        let index = usize::try_from(word.checked_shr(shift).unwrap_or(0) & 0x3F).unwrap_or(0);
        char::from(ALPHABET.get(index).copied().unwrap_or(b'A'))
    };
    let mut out = String::with_capacity(bytes.len().div_ceil(3).saturating_mul(4));
    for chunk in bytes.chunks(3) {
        let byte = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let word = byte(0).checked_shl(16).unwrap_or(0) | byte(1).checked_shl(8).unwrap_or(0) | byte(2);
        out.push(digit(word, 18));
        out.push(digit(word, 12));
        out.push(if chunk.len() > 1 { digit(word, 6) } else { '=' });
        out.push(if chunk.len() > 2 { digit(word, 0) } else { '=' });
    }
    out
}

/// An unsigned LEB128 varint.
pub(crate) fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(u8::try_from(v & 0x7F).unwrap_or(0) | 0x80);
        v = v.wrapping_shr(7);
    }
    out.push(u8::try_from(v).unwrap_or(0));
}

/// The varint at `at`, which moves past it.
pub(crate) fn get_varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64u32).step_by(7) {
        let b = *bytes.get(*at)?;
        *at = at.saturating_add(1);
        v |= u64::from(b & 0x7F).checked_shl(shift)?;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// A whole present copied off the feed on the worker.
pub(crate) struct Present {
    pub(crate) drawn: Option<gui::profile::DrawnCounts>,
    pub(crate) header: [u8; PRESENT_BYTES],
    pub(crate) members: Vec<PresentInput>,
    pub(crate) interval_ns: u64,
    pub(crate) gesture: Option<ScrollGesture>,
}

impl Present {
    pub(crate) fn read(header: &[u8], shows: &Shows<'_>) -> Option<Self> {
        let header = header.try_into().ok()?;
        if header_is_v2(&header) {
            Some(Self {
                header,
                drawn: shows.drawn,
                members: shows.members.to_vec(),
                interval_ns: shows.interval_ns,
                gesture: shows.gesture,
            })
        } else {
            None
        }
    }

    pub(crate) fn commit(&self) -> u64 {
        u64_at(&self.header, 8).unwrap_or_default()
    }

    pub(crate) fn ui_commit(&self) -> Option<u64> {
        let flags = *self.header.get(1)?;
        let commit = self.commit();
        (flags & 1 == 0 && commit != 0).then_some(commit)
    }

    pub(crate) fn drawing_ns(&self) -> u64 {
        u64_at(&self.header, 32).unwrap_or_default()
    }

    pub(crate) fn shown_ns(&self) -> u64 {
        u64_at(&self.header, 48).unwrap_or_default()
    }

    pub(crate) fn sequence(&self) -> u32 {
        u32_at(&self.header, 56).unwrap_or_default()
    }

    pub(crate) fn slow_gesture(&self) -> Option<ScrollGesture> {
        self.gesture
            .filter(|_| self.header.get(1).is_some_and(|flags| flags & 64 != 0))
    }

    pub(crate) fn wire_len(&self) -> usize {
        PRESENT_BYTES
            .saturating_add(10)
            .saturating_add(self.members.len().saturating_mul(12))
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.header);
        put_varint(out, u64::try_from(self.members.len()).unwrap_or(u64::MAX));
        for input in &self.members {
            out.extend_from_slice(&input.input_seq.to_le_bytes());
            out.extend_from_slice(&input.arrival_ns.to_le_bytes());
        }
    }
}

fn header_is_v2(header: &[u8; PRESENT_BYTES]) -> bool {
    header.first() == Some(&2) && u32_at(header, 56).is_some_and(|seq| seq != 0)
}

/// Frames blob v2 (D316). The OS window scopes the entire present section.
pub(crate) fn frames_blob(blocks: &[&[u8]], window: u16, presents: &[&Present]) -> Vec<u8> {
    let size = blocks.iter().fold(16usize, |n, b| n.saturating_add(b.len()));
    let size = presents
        .iter()
        .fold(size, |n, present| n.saturating_add(present.wire_len()));
    let mut out = Vec::with_capacity(size);
    out.push(2);
    put_varint(&mut out, u64::try_from(blocks.len()).unwrap_or(u64::MAX));
    for block in blocks {
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&window.to_le_bytes());
    put_varint(&mut out, u64::try_from(presents.len()).unwrap_or(u64::MAX));
    for present in presents {
        present.write(&mut out);
    }
    out
}

fn bytes_at<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    bytes_at(b, at).map(u16::from_le_bytes)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    bytes_at(b, at).map(u32::from_le_bytes)
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    bytes_at(b, at).map(u64::from_le_bytes)
}

/// What the window summary reads of a `FrameRecord` (offsets of §4.1 and the fixtures README).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Head {
    pub(crate) window: u16,
    pub(crate) page: u16,
    pub(crate) frame: u64,
    pub(crate) commit: u64,
    pub(crate) t0_ns: u64,
    pub(crate) inputs: u32,
    /// [`UI_FIELDS`] in ns.
    pub(crate) ui: [u32; 10],
    pub(crate) shown_ns: u32,
    pub(crate) gpu_ns: u32,
    pub(crate) render_ns: u32,
    pub(crate) input_to_shown_us: u32,
    pub(crate) missed_vblanks: u16,
    pub(crate) jank: u8,
    pub(crate) detectors: u32,
}

impl Head {
    /// The record at the start of `block`, when it reads as one.
    pub(crate) fn read(block: &[u8]) -> Option<Self> {
        if block.len() < RECORD_BYTES || block.first() != Some(&VERSION) {
            return None;
        }
        let mut ui = [0u32; 10];
        for (i, t) in ui.iter_mut().enumerate() {
            *t = u32_at(block, i.checked_mul(4)?.checked_add(40)?)?;
        }
        let jank = *block.get(98)?;
        if usize::from(jank) >= JANK.len() {
            return None;
        }
        Some(Self {
            window: u16_at(block, 2)?,
            page: u16_at(block, 4)?,
            frame: u64_at(block, 8)?,
            commit: u64_at(block, 16)?,
            t0_ns: u64_at(block, 24)?,
            inputs: u32_at(block, 36)?,
            ui,
            shown_ns: u32_at(block, 80)?,
            gpu_ns: u32_at(block, 84)?,
            render_ns: u32_at(block, 88)?,
            input_to_shown_us: u32_at(block, 92)?,
            missed_vblanks: u16_at(block, 96)?,
            jank,
            detectors: u32_at(block, 256)?,
        })
    }

    /// The UI time the investigator calls `ui`: every UI field but `shape` (inside layout) and `forgiven`.
    pub(crate) fn ui_ns(&self) -> u64 {
        self.ui
            .iter()
            .zip(UI_FIELDS)
            .filter(|(_, name)| !matches!(*name, "shape" | "forgiven"))
            .fold(0u64, |n, (t, _)| n.saturating_add(u64::from(*t)))
    }
}

/// One attribution entry's cost, for the waste summary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cost {
    pub(crate) site: u32,
    pub(crate) why: u32,
    pub(crate) phase: u8,
    pub(crate) op: u8,
    pub(crate) timed: bool,
    pub(crate) count: u64,
    pub(crate) unchanged: u64,
    pub(crate) self_ns: u64,
}

/// The entries of the attribution block after the record in `block` (§4.2); none when it does not read.
pub(crate) fn costs(block: &[u8]) -> impl Iterator<Item = Cost> + '_ {
    let n = u16_at(block, RECORD_BYTES.saturating_add(2)).map_or(0, usize::from);
    let first = RECORD_BYTES.saturating_add(BLOCK_HEADER_BYTES);
    (0..n).map_while(move |i| {
        let at = i.checked_mul(ENTRY_BYTES)?.checked_add(first)?;
        let op = *block.get(at.checked_add(9)?)?;
        Some(Cost {
            site: u32_at(block, at)?,
            why: u32_at(block, at.checked_add(4)?)?,
            phase: *block.get(at.checked_add(8)?)?,
            op,
            timed: TIMED_OPS.contains(&op),
            count: u64::from(u32_at(block, at.checked_add(12)?)?),
            unchanged: u64::from(u32_at(block, at.checked_add(16)?)?),
            self_ns: u64::from(u32_at(block, at.checked_add(20)?)?),
        })
    })
}

/// The `q`-th percentile (`q` in hundredths) of `sorted` values, as the investigator takes it: the value at rank
/// ⌈q·n⌉.
pub(crate) fn percentile(sorted: &[u32], q: usize) -> u32 {
    let rank = sorted.len().saturating_mul(q).div_ceil(100);
    sorted
        .get(rank.saturating_sub(1).min(sorted.len().saturating_sub(1)))
        .copied()
        .unwrap_or(0)
}

/// The attributes a cut never touches: the decoration and the join keys (§7).
const KEYS: [&str; 19] = [
    "ddsource",
    "service",
    "version",
    "commit",
    "session_id",
    "ddtags",
    "date",
    "status",
    "kind",
    "window_index",
    "window",
    "frame",
    "frames",
    "t0_ns",
    "page",
    "incident.kind",
    "incident.signature",
    "incident.detector",
    "cut",
];

/// What `log` takes as JSON.
pub(crate) fn json_len(log: &Map<String, Value>) -> usize {
    serde_json::to_vec(log).map_or(usize::MAX, |v| v.len())
}

/// Whether a cut leaves `key` alone: a key of [`KEYS`], or a count (`dropped.*`, `frames_*`) the conservation of
/// drops reads back from a log that is lost.
fn protected(key: &str) -> bool {
    KEYS.contains(&key) || key.starts_with("dropped.") || key.starts_with("frames_")
}

/// Keep `log` under [`HARD_STOP`] bytes of JSON (D304): cut its largest attribute that is no key (a blob, as a rule)
/// until it fits, and count the bytes cut on it as `cut`. The bytes cut (0 when it already fit), or `None` when even
/// its keys pass the limit: the log cannot go, and the caller drops and counts it.
pub(crate) fn hard_stop(log: &mut Map<String, Value>) -> Option<usize> {
    let mut size = json_len(log);
    if size < HARD_STOP {
        return Some(0);
    }
    let mut cut = 0usize;
    // Room for `"cut":<n>,` and what escaping a cut string might still add.
    let margin = 64usize;
    while size.saturating_add(margin) >= HARD_STOP {
        let largest = log
            .iter()
            .filter(|(k, _)| !protected(k))
            .map(|(k, v)| (k.clone(), serde_json::to_vec(v).map_or(0, |b| b.len())))
            .max_by_key(|(_, n)| *n);
        let Some((key, len)) = largest else { break };
        let over = size.saturating_add(margin).saturating_sub(HARD_STOP).saturating_add(1);
        match log.get_mut(&key) {
            Some(Value::String(text)) if text.len() > over => {
                let mut keep = text.len().saturating_sub(over);
                while !text.is_char_boundary(keep) {
                    keep = keep.saturating_sub(1);
                }
                cut = cut.saturating_add(text.len().saturating_sub(keep));
                text.truncate(keep);
            }
            _ => {
                cut = cut.saturating_add(len);
                log.remove(&key);
            }
        }
        size = json_len(log);
    }
    log.insert("cut".to_owned(), Value::from(u64::try_from(cut).unwrap_or(u64::MAX)));
    (json_len(log) < HARD_STOP).then_some(cut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xFF, 0xFE, 0xFD]), "//79");
    }

    #[test]
    fn a_blob_inflates_back() {
        let raw: Vec<u8> = (0..5000u32).map(|i| u8::try_from(i % 7).unwrap()).collect();
        let text = blob(&raw);
        let zipped = zlib(&raw);
        assert_eq!(text, base64(&zipped));
        assert_eq!(miniz_oxide::inflate::decompress_to_vec_zlib(&zipped).unwrap(), raw);
    }

    #[test]
    fn varints_round_trip() {
        let mut out = Vec::new();
        for v in [0, 1, 127, 128, 300, u64::from(u32::MAX), u64::MAX] {
            out.clear();
            put_varint(&mut out, v);
            let mut at = 0;
            assert_eq!(get_varint(&out, &mut at), Some(v));
            assert_eq!(at, out.len());
        }
    }

    #[test]
    fn percentiles_are_the_investigators() {
        let v: Vec<u32> = (1..=20).collect();
        assert_eq!(percentile(&v, 50), 10);
        assert_eq!(percentile(&v, 95), 19);
        assert_eq!(percentile(&v, 100), 20);
        assert_eq!(percentile(&[7], 95), 7);
        assert_eq!(percentile(&[], 50), 0);
    }

    /// D304: a log over the hard stop loses bytes of its largest attribute, never a key, and says how many.
    #[test]
    fn the_hard_stop_cuts_the_blob_never_a_key() {
        let mut log = Map::new();
        log.insert("kind".to_owned(), "frames".into());
        log.insert("session_id".to_owned(), "s".into());
        log.insert("window_index".to_owned(), 70_000u64.into());
        log.insert("blob".to_owned(), "A".repeat(1_500_000).into());
        log.insert("note".to_owned(), "kept".into());
        let cut = hard_stop(&mut log).unwrap();
        assert!(json_len(&log) < HARD_STOP, "{}", json_len(&log));
        assert!(cut >= 500_000, "{cut}");
        assert_eq!(log.get("cut"), Some(&Value::from(u64::try_from(cut).unwrap())));
        assert_eq!(log.get("window_index"), Some(&Value::from(70_000u64)));
        assert_eq!(log.get("note"), Some(&Value::from("kept")));
        let mut small = Map::new();
        small.insert("blob".to_owned(), "A".repeat(1000).into());
        assert_eq!(hard_stop(&mut small), Some(0));
        assert!(small.get("cut").is_none());
    }

    /// X8: a log whose keys alone pass the limit is not returned as if it fit; a count is never cut away.
    #[test]
    fn a_log_whose_keys_pass_the_limit_cannot_go() {
        let mut log = Map::new();
        log.insert("kind".to_owned(), "window".into());
        log.insert("service".to_owned(), "s".repeat(1_100_000).into());
        log.insert("dropped.rejected".to_owned(), 3u64.into());
        assert_eq!(hard_stop(&mut log), None);
        assert_eq!(log.get("dropped.rejected"), Some(&Value::from(3u64)));
    }
}
