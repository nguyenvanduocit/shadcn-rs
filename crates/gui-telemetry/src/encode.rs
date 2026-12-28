//! The wire's byte-level pieces (ADR-0051 §4, §7; `tools/fixtures/field/README.md` is canonical): zlib and base85,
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

/// `raw` as a blob travels (§7): zlib (HTTP `deflate`), then unpadded RFC 1924 base85.
pub(crate) fn blob(raw: &[u8]) -> String {
    base85(&zlib(raw))
}

/// zlib, as `Content-Encoding: deflate` means (RFC 9110 §8.4.1.2).
pub(crate) fn zlib(raw: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(raw, 6)
}

fn base85(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 85] =
        b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!#$%&()*+-;<=>?@^_`{|}~";
    let mut out = String::with_capacity(bytes.len().div_ceil(4).saturating_mul(5));
    for chunk in bytes.chunks(4) {
        let mut padded = [0; 4];
        if let Some(prefix) = padded.get_mut(..chunk.len()) {
            prefix.copy_from_slice(chunk);
        }
        let mut word = u32::from_be_bytes(padded);
        let mut digits = [b'0'; 5];
        for digit in digits.iter_mut().rev() {
            let index = usize::try_from(word % 85).unwrap_or_default();
            *digit = ALPHABET.get(index).copied().unwrap_or(b'0');
            word /= 85;
        }
        out.extend(digits.into_iter().take(chunk.len().saturating_add(1)).map(char::from));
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

    pub(crate) fn gpu_ns(&self) -> u32 {
        u32_at(&self.header, 4).unwrap_or_default()
    }

    pub(crate) fn target_ns(&self) -> u64 {
        u64_at(&self.header, 24).unwrap_or_default()
    }

    pub(crate) fn drawing_ns(&self) -> u64 {
        u64_at(&self.header, 32).unwrap_or_default()
    }

    pub(crate) fn shown_ns(&self) -> u64 {
        u64_at(&self.header, 48).unwrap_or_default()
    }

    /// Whether it reached the screen: its present neither failed nor went offscreen for a hidden window.
    pub(crate) fn on_screen(&self) -> bool {
        self.shown_ns() != 0
            && self
                .header
                .get(1)
                .is_some_and(|flags| flags & crate::trace::OFFSCREEN == 0)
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
}

fn header_is_v2(header: &[u8; PRESENT_BYTES]) -> bool {
    header.first() == Some(&2) && u32_at(header, 56).is_some_and(|seq| seq != 0)
}

/// D329's fields in little-endian offset order, including all reserved bytes.
const FRAME_SCHEMA: [(&str, u32); 113] = [
    ("version", 1),
    ("flags", 1),
    ("window", 2),
    ("page", 2),
    ("cause_bits", 2),
    ("frame", 8),
    ("commit", 8),
    ("t0_ns", 8),
    ("first_input_seq", 4),
    ("inputs", 4),
    ("ui.input", 4),
    ("ui.timers_mail", 4),
    ("ui.effects", 4),
    ("ui.build", 4),
    ("ui.bindings", 4),
    ("ui.layout", 4),
    ("ui.shape", 4),
    ("ui.paint", 4),
    ("ui.commit", 4),
    ("ui.forgiven", 4),
    ("shown_ns", 4),
    ("gpu_ns", 4),
    ("render_ns", 4),
    ("input_to_shown_us", 4),
    ("missed_vblanks", 2),
    ("jank", 1),
    ("reserved.0", 1),
    ("reserved.1", 1),
    ("reserved.2", 1),
    ("reserved.3", 1),
    ("reserved.4", 1),
    ("counts.writes", 4),
    ("counts.effects", 4),
    ("counts.setups", 4),
    ("counts.unmounts", 4),
    ("counts.remounts", 4),
    ("counts.bindings_ran", 4),
    ("counts.bindings_unchanged", 4),
    ("counts.layout_asks", 4),
    ("counts.layout_ran", 4),
    ("counts.layout_unchanged", 4),
    ("counts.placements", 4),
    ("counts.measures", 4),
    ("counts.visits_resolved", 4),
    ("counts.visits_walked", 4),
    ("counts.visits_placed", 4),
    ("counts.shaped", 4),
    ("counts.shaped_unchanged", 4),
    ("counts.glyphs", 4),
    ("counts.chunks", 4),
    ("counts.chunks_recorded", 4),
    ("counts.chunks_relaid", 4),
    ("counts.chunks_repainted", 4),
    ("counts.chunks_unchanged", 4),
    ("counts.chunks_moved", 4),
    ("counts.chunks_visited", 4),
    ("counts.encoded", 4),
    ("counts.uploaded_bytes", 4),
    ("counts.atlas_bytes", 4),
    ("counts.damage_px", 4),
    ("counts.damage_rects", 4),
    ("counts.layers", 4),
    ("counts.layers_kept", 4),
    ("counts.nodes", 4),
    ("counts.access_sent", 4),
    ("counts.allocations", 4),
    ("counts.allocated_bytes", 4),
    ("counts.duplicate_keys", 4),
    ("counts.late_writes", 4),
    ("detectors", 4),
    ("reserved", 4),
    ("top_writes.0.name", 4),
    ("top_writes.0.writes", 2),
    ("top_writes.0.pad", 2),
    ("top_writes.1.name", 4),
    ("top_writes.1.writes", 2),
    ("top_writes.1.pad", 2),
    ("top_writes.2.name", 4),
    ("top_writes.2.writes", 2),
    ("top_writes.2.pad", 2),
    ("top_writes.3.name", 4),
    ("top_writes.3.writes", 2),
    ("top_writes.3.pad", 2),
    ("top_writes.4.name", 4),
    ("top_writes.4.writes", 2),
    ("top_writes.4.pad", 2),
    ("top_writes.5.name", 4),
    ("top_writes.5.writes", 2),
    ("top_writes.5.pad", 2),
    ("top_writes.6.name", 4),
    ("top_writes.6.writes", 2),
    ("top_writes.6.pad", 2),
    ("top_writes.7.name", 4),
    ("top_writes.7.writes", 2),
    ("top_writes.7.pad", 2),
    ("pad.0", 4),
    ("pad.1", 4),
    ("pad.2", 4),
    ("pad.3", 4),
    ("pad.4", 4),
    ("pad.5", 4),
    ("pad.6", 4),
    ("pad.7", 4),
    ("pad.8", 4),
    ("pad.9", 4),
    ("pad.10", 4),
    ("pad.11", 4),
    ("pad.12", 4),
    ("pad.13", 4),
    ("block.version", 1),
    ("block.flags", 1),
    ("block.entries", 2),
    ("block.folded_ops", 4),
];
const PRESENT_SCHEMA: [(&str, u32); 12] = [
    ("version", 1),
    ("flags", 1),
    ("inputs", 2),
    ("gpu_ns", 4),
    ("commit", 8),
    ("vblank_ns", 8),
    ("target_ns", 8),
    ("drawing_ns", 8),
    ("submitted_ns", 8),
    ("shown_ns", 8),
    ("present_seq", 4),
    ("input_to_shown_us", 4),
];
const FRAME_HEADER_BYTES: usize = RECORD_BYTES.saturating_add(BLOCK_HEADER_BYTES);
const ENTRY_KEY_BYTES: usize = 12;

/// A pool block's count describes exactly its trailing entries.
pub(crate) fn block_size_matches(block: &[u8]) -> bool {
    u16_at(block, RECORD_BYTES.saturating_add(2)).is_some_and(|count| {
        count <= 256 && block.len() == FRAME_HEADER_BYTES.saturating_add(usize::from(count).saturating_mul(ENTRY_BYTES))
    })
}

#[inline]
fn field(row: &[u8], at: usize, width: u32) -> u64 {
    match width {
        1 => row.get(at).copied().map(u64::from),
        2 => u16_at(row, at).map(u64::from),
        4 => u32_at(row, at).map(u64::from),
        _ => u64_at(row, at),
    }
    .unwrap_or_default()
}

#[inline]
fn put_delta(out: &mut Vec<u8>, delta: u64, width: u32) {
    let shift = 8u32.saturating_sub(width).saturating_mul(8);
    let signed = delta.wrapping_shl(shift).cast_signed().wrapping_shr(shift);
    put_varint(
        out,
        signed.cast_unsigned().wrapping_shl(1) ^ signed.wrapping_shr(63).cast_unsigned(),
    );
}

fn record_columns<'a>(
    out: &mut Vec<u8>,
    rows: impl Iterator<Item = &'a [u8]> + Clone,
    schema: &[(&str, u32)],
    initial: &[u8],
    presents: bool,
) {
    let mut offset = 0usize;
    for &(name, width) in schema {
        let next = offset.saturating_add(usize::try_from(width).unwrap_or_default());
        let mut base = field(initial, offset, width);
        let mut step = 0u64;
        let frame = !presents && name == "frame";
        let t0 = !presents && name == "t0_ns";
        let relative = presents && (24..=48).contains(&offset);
        for row in rows.clone() {
            let mut value = field(row, offset, width);
            if relative {
                value = value.wrapping_sub(field(row, 16, 8));
            }
            let delta = value.wrapping_sub(base);
            let wire = if t0 {
                let change = delta.wrapping_sub(step);
                step = delta;
                change
            } else {
                delta.wrapping_sub(u64::from(frame))
            };
            put_delta(out, wire, width);
            base = value;
        }
        offset = next;
    }
}

/// Reusable worker scratch. The output receives frame, flag and present columns in wire order.
/// Keys and cost columns are collected on the same pass through attribution entries.
#[derive(Default)]
pub(crate) struct FrameEncoder {
    out: Vec<u8>,
    keys: Vec<u8>,
    values: [Vec<u8>; 4],
    #[cfg(test)]
    previous: Vec<u8>,
    #[cfg(test)]
    keep_base: bool,
    #[cfg(test)]
    match_position: bool,
}

impl FrameEncoder {
    pub(crate) fn frames_blob(&mut self, blocks: &[&[u8]], window: u16, presents: &[&Present]) -> String {
        self.pack(blocks, window, presents);
        blob(&self.out)
    }

    fn pack(&mut self, blocks: &[&[u8]], window: u16, presents: &[&Present]) {
        self.out.clear();
        self.keys.clear();
        for values in &mut self.values {
            values.clear();
        }
        self.out.push(3);
        put_varint(&mut self.out, u64::try_from(blocks.len()).unwrap_or(u64::MAX));
        let initial: &[u8] = &[];
        #[cfg(not(test))]
        let match_position = false;
        #[cfg(test)]
        let (initial, match_position) = (
            if self.keep_base {
                self.previous.as_slice()
            } else {
                initial
            },
            self.match_position,
        );
        record_columns(&mut self.out, blocks.iter().copied(), &FRAME_SCHEMA, initial, false);

        let mut previous = initial;
        for block in blocks {
            let (entries, _) = block
                .get(FRAME_HEADER_BYTES..)
                .unwrap_or_default()
                .as_chunks::<ENTRY_BYTES>();
            for (index, entry) in entries.iter().enumerate() {
                let start = FRAME_HEADER_BYTES.saturating_add(index.saturating_mul(ENTRY_BYTES));
                let before = previous.get(start..start.saturating_add(ENTRY_BYTES));
                let same =
                    before.filter(|b| match_position || b.get(..ENTRY_KEY_BYTES) == entry.get(..ENTRY_KEY_BYTES));
                self.out.push(u8::from(same.is_some()));
                if same.is_none() {
                    for (at, width) in [(0, 4), (4, 4), (8, 1), (9, 1), (10, 2)] {
                        put_varint(&mut self.keys, field(entry, at, width));
                    }
                }
                for (values, at) in self.values.iter_mut().zip([12, 16, 20, 24]) {
                    let value = field(entry, at, 4);
                    let base = same.map_or(0, |b| field(b, at, 4));
                    put_delta(values, value.wrapping_sub(base), 4);
                }
            }
            previous = block;
        }
        #[cfg(test)]
        if self.keep_base {
            let mut next = Vec::new();
            next.extend_from_slice(previous);
            self.previous = next;
        }
        self.out.extend_from_slice(&self.keys);
        for values in &self.values {
            self.out.extend_from_slice(values);
        }
        self.out.extend_from_slice(&window.to_le_bytes());
        put_varint(&mut self.out, u64::try_from(presents.len()).unwrap_or(u64::MAX));
        record_columns(
            &mut self.out,
            presents.iter().map(|p| p.header.as_slice()),
            &PRESENT_SCHEMA,
            &[],
            true,
        );
        for present in presents {
            put_varint(&mut self.out, u64::try_from(present.members.len()).unwrap_or(u64::MAX));
        }
        for width in [4, 8] {
            let mut base = 0u64;
            for member in presents.iter().flat_map(|p| &p.members) {
                let value = if width == 4 {
                    u64::from(member.input_seq)
                } else {
                    member.arrival_ns
                };
                put_delta(&mut self.out, value.wrapping_sub(base), width);
                base = value;
            }
        }
    }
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
    /// The UI time the investigator calls `ui`, as gui judges it ([`gui::profile::ui_work_ns`]: the outer phases;
    /// D389): what a window summary and a RUM long task read.
    pub(crate) ui_work_ns: u64,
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
            ui_work_ns: gui::profile::ui_work_ns(block)?,
        })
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
    use crate::testkit::{decode_blobs, hex};

    fn frame(number: u64, entry: Option<(u32, u32)>) -> Vec<u8> {
        let mut block = crate::testkit::block(number, 1, 0, u16::from(entry.is_some()), 1);
        block[8..16].copy_from_slice(&number.to_le_bytes());
        if let Some((site, count)) = entry {
            block[392..396].copy_from_slice(&site.to_le_bytes());
            block[404..408].copy_from_slice(&count.to_le_bytes());
        }
        block
    }

    fn assert_frames(text: &str, rows: &[&[u8]]) {
        let result = decode_blobs(&[text]).unwrap();
        assert_eq!(
            result[0][0],
            serde_json::json!(rows.iter().map(|r| hex(r)).collect::<Vec<_>>())
        );
    }

    /// Issue 928, class 26 (D389): UI time has one judgement, the outer phases (input, timers and mail, build,
    /// layout, paint, commit). A distinct power of two per UI time shows which fields a sum took: Head's equals gui's
    /// and the outer-phase sum, never effects, bindings, shape or forgiven.
    #[test]
    fn ui_time_is_the_outer_phases_as_gui_judges_it_class_26() {
        let mut block = crate::testkit::block(0, 1, 0, 0, 1);
        for i in 0..UI_FIELDS.len() {
            let at = 40 + 4 * i;
            block[at..at + 4].copy_from_slice(&(1u32 << i).to_le_bytes());
        }
        // input 0, timers_mail 1, build 3, layout 5, paint 7, commit 8.
        let outer: u64 = [0, 1, 3, 5, 7, 8].iter().map(|i| 1u64 << i).sum();
        let head = Head::read(&block).unwrap();
        assert_eq!(gui::profile::ui_work_ns(&block), Some(outer));
        assert_eq!(head.ui_work_ns, outer);
    }

    #[test]
    fn field_delta_clears_reused_entries_class_41() {
        let rows = [frame(1, Some((5, 7))), frame(2, None), frame(3, Some((5, 2)))];
        let rows: Vec<_> = rows.iter().map(Vec::as_slice).collect();
        assert_frames(&FrameEncoder::default().frames_blob(&rows, 0, &[]), &rows);
    }

    #[test]
    fn field_delta_checks_entry_keys_class_9() {
        let rows = [frame(1, Some((5, 7))), frame(2, Some((7, 2))), frame(3, Some((7, 3)))];
        let rows: Vec<_> = rows.iter().map(Vec::as_slice).collect();
        assert_frames(&FrameEncoder::default().frames_blob(&rows, 0, &[]), &rows);
        let mut broken = FrameEncoder {
            match_position: true,
            ..FrameEncoder::default()
        };
        let text = broken.frames_blob(&rows, 0, &[]);
        let decoded = decode_blobs(&[&text]).unwrap();
        assert_ne!(decoded[0][0][1], hex(rows[1]), "referee accepted a position-only match");
    }

    #[test]
    fn field_delta_reuses_buffers_class_13() {
        let row = frame(1, Some((5, 7)));
        let other = frame(2, Some((7, 2)));
        let blocks: Vec<_> = [row.as_slice(), other.as_slice()]
            .into_iter()
            .cycle()
            .take(1200)
            .collect();
        let mut encoder = FrameEncoder::default();
        encoder.frames_blob(&blocks, 0, &[]);
        let storage = |e: &FrameEncoder| {
            [&e.out, &e.keys, &e.values[0], &e.values[1], &e.values[2], &e.values[3]]
                .map(|b| (b.as_ptr(), b.capacity()))
        };
        let initial = storage(&encoder);
        assert!(initial.iter().all(|(_, n)| *n > 0));
        for _ in 0..100 {
            encoder.frames_blob(&blocks, 0, &[]);
            assert_eq!(encoder.out.first(), Some(&3));
            assert_eq!(storage(&encoder), initial, "encoding must reuse its working buffers");
        }
    }

    #[test]
    fn field_delta_same_frames_same_blob_class_42() {
        let mut row = frame(1, Some((5, 7)));
        row[99..104].fill(0xa3);
        row[260..264].fill(0x56);
        row[270..272].fill(0x29);
        row[328..384].fill(0xff);
        let mut encoder = FrameEncoder::default();
        let first = encoder.frames_blob(&[&row], 0, &[]);
        encoder.frames_blob(&[&frame(15, Some((19, 8)))], 7, &[]);
        assert_eq!(first, encoder.frames_blob(&[&row], 0, &[]));
        assert_frames(&first, &[&row]);
    }

    #[test]
    fn field_delta_referee_catches_a_base_carried_between_blobs_class_11() {
        let mut broken = FrameEncoder {
            keep_base: true,
            ..FrameEncoder::default()
        };
        let first = frame(11, None);
        let second = frame(19, None);
        let text = broken.frames_blob(&[&first], 0, &[]);
        assert_frames(&text, &[&first]);
        let text = broken.frames_blob(&[&second], 0, &[]);
        let error = decode_blobs(&[&text]).unwrap_err();
        assert!(error.contains("unsupported record version"), "{error}");
    }

    /// Issue 903 (4): the Rust encoder's own round trip through the independent referee for what only the Python
    /// seeded round trip covered: u64 fields that wrap (frame, commit, t0 and its delta of delta, a present's
    /// vblank-relative times), frames of 256 attribution entries (the most a record holds) next to 255, and presents
    /// around one with no members. Members themselves come only from gui (`PresentInput` is `non_exhaustive`, with
    /// no constructor outside gui): the Rust side round-trips real ones in
    /// `tests/send.rs::field_send_b_revisit_and_exact_input_membership`.
    #[test]
    fn field_delta_wraps_u64_fields_carries_256_entries_and_present_members() {
        let mut rows = Vec::new();
        for (i, (number, commit, t0, entries)) in [
            (u64::MAX, u64::MAX, u64::MAX - 10, 256u16),
            (0, 0, 5, 256),
            (1, u64::MAX - 1, u64::MAX, 255),
            (u64::MAX - 3, 7, 2, 0),
        ]
        .into_iter()
        .enumerate()
        {
            let mut block = crate::testkit::block(t0, 1, 0, entries, u64::try_from(i).unwrap());
            block[8..16].copy_from_slice(&number.to_le_bytes());
            block[16..24].copy_from_slice(&commit.to_le_bytes());
            rows.push(block);
        }
        let present = |sequence: u32, vblank: u64| {
            let mut header = [0u8; PRESENT_BYTES];
            header[0] = 2;
            header[1] = 64;
            for (at, value) in (8..56).step_by(8).zip([
                vblank,
                vblank.wrapping_add(4_000_000),
                vblank.wrapping_sub(3),
                u64::MAX,
                0,
                vblank.wrapping_add(8_000_000),
            ]) {
                header[at..at + 8].copy_from_slice(&value.to_le_bytes());
            }
            header[56..60].copy_from_slice(&sequence.to_le_bytes());
            Present {
                drawn: None,
                header,
                members: Vec::new(),
                interval_ns: 16_000_000,
                gesture: None,
            }
        };
        let presents = [
            present(u32::MAX, u64::MAX - 1_000),
            present(0, 3),
            present(11, 20_000_000),
        ];
        let blocks: Vec<&[u8]> = rows.iter().map(Vec::as_slice).collect();
        let shown: Vec<&Present> = presents.iter().collect();
        let text = FrameEncoder::default().frames_blob(&blocks, 7, &shown);
        let decoded = decode_blobs(&[&text]).unwrap();
        assert_eq!(
            decoded[0][0],
            serde_json::json!(rows.iter().map(|r| hex(r)).collect::<Vec<_>>())
        );
        let expected: Vec<_> = presents
            .iter()
            .map(|p| {
                let members: Vec<_> = p.members.iter().map(|m| (m.input_seq, m.arrival_ns)).collect();
                serde_json::json!([hex(&p.header), members])
            })
            .collect();
        assert_eq!(decoded[0][1], serde_json::json!(expected));
        assert_eq!(decoded[0][2], 7);
    }

    /// Issue 903 (3), class 11: the referee reads a varint only in its one canonical form, so an encoder that pads
    /// one (a count written `80 00` for 0) is caught, not read as the same value.
    #[test]
    fn field_delta_referee_rejects_a_padded_varint_class_11() {
        let mut encoder = FrameEncoder::default();
        encoder.frames_blob(&[], 0, &[]);
        let canonical = encoder.out.clone();
        assert_eq!(canonical.get(1), Some(&0), "the frame count");
        decode_blobs(&[&blob(&canonical)]).unwrap();
        let mut padded = canonical;
        padded.splice(1..2, [0x80, 0x00]);
        let error = decode_blobs(&[&blob(&padded)]).unwrap_err();
        assert!(error.contains("non-canonical varint"), "{error}");
    }

    #[test]
    fn field_delta_base85_matches_python() {
        assert_eq!(base85(b""), "");
        assert_eq!(base85(b"f"), "W&");
        assert_eq!(base85(b"fo"), "W^V");
        assert_eq!(base85(b"foo"), "W^Zo");
        assert_eq!(base85(b"foobar"), "W^Zp|VR8");
        assert_eq!(base85(&[0xFF; 3]), "|Ns9");
    }

    #[test]
    fn a_blob_inflates_back() {
        let raw: Vec<u8> = (0..5000u32).map(|i| u8::try_from(i % 7).unwrap()).collect();
        let text = blob(&raw);
        let zipped = zlib(&raw);
        assert_eq!(text, base85(&zipped));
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
