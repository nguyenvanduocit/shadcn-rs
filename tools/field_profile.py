"""Field profile formats, analysis and exports (ADR-0051 s4, s6-s8; FIELD-TOOL). Stdlib only.

The byte layouts and the JSON shapes read here are written down in tools/fixtures/field/README.md, including where
ADR-0051 left a choice open. `tools/field.py` is the command line; this module holds the decoders, the analyses
(sessions, timeline, rank, interaction, explain, diff) and the exporters (pprof, speedscope, Chrome trace).
"""

from __future__ import annotations

import base64
import gzip
import hashlib
import json
import math
import struct
import sys
import zlib
from bisect import bisect_left
from collections import defaultdict, deque
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "tools/fixtures/field"
CACHE = ROOT / "field-cache"


class FormatError(ValueError):
    """A payload that does not follow the documented layout."""


# --------------------------------------------------------------------------------------------------------------
# Vocabulary (ADR-0051 s3), matching gui::profile (FIELD-TYPES). The index of each name is its wire code.

WHY_KINDS = ("Unknown", "Signal", "Input", "Scroll", "Resize", "Animation", "Mail", "Timer", "Mount", "Theme",
             "Engine")
WHY = {name: index for index, name in enumerate(WHY_KINDS)}
WHY_SHIFT = 28
WHY_ID = (1 << WHY_SHIFT) - 1
INPUT_SEQ_BITS = 24  # Input why id: input kind in bits 24..27, input sequence low 24 bits
INPUT_KINDS = ("pointer", "key", "text", "wheel", "drag", "hover", "touch", "other")
ENGINE_REASONS = {1: "evicted", 2: "device-lost", 3: "fonts", 4: "other"}
SITE_WHYS = {"Scroll", "Animation", "Mail", "Timer", "Mount"}  # why ids that are site ids
OPS = (
    "Setup", "Body", "Unmount", "Remount", "Binding", "Effect", "Handler", "MailAnswer", "TimerRun",
    "LayoutAsk", "LayoutRun", "Measure", "Place", "Shape", "Record", "PropertyMove", "Encode", "Upload", "AccessSend",
    "Other",
)
OP = {name: index for index, name in enumerate(OPS)}
TIMED_OPS = {
    "Setup", "Body", "Binding", "Effect", "Handler", "MailAnswer", "TimerRun", "LayoutRun", "Shape", "Record",
    "Encode", "Upload",
}
PHASES = ("Input", "Effects", "Build", "Layout", "Paint", "Commit", "Compose", "Encode", "Upload", "Gpu", "Present")
PHASE = {name: index for index, name in enumerate(PHASES)}
RENDER_PHASES = {"Compose", "Encode", "Upload", "Gpu", "Present"}
JANK = ("none", "ui-cpu", "render-cpu", "gpu", "compositor", "stuffing")
DETECTORS = ("steady-redraw", "scroll-row-work", "remount", "over-budget", "input-latency", "waste")
# cause_bits: bit (1 << kind code) is set when a why of that kind is a root cause of the frame (rows mounting
# because of a scroll set only the Scroll bit). The steady-redraw detector fires on cause_bits == 0; the explain
# rule also counts a frame steady when only Unknown or Engine bits are set.
STEADY_MASK = sum(1 << i for i, k in enumerate(WHY_KINDS) if k not in ("Unknown", "Engine"))
REC_SATURATED = 1  # FrameRecord.flags: a value was clipped to its field
ENTRY_RESIDENT, ENTRY_ENTERING, ENTRY_SATURATED, ENTRY_FOLDED = 1, 2, 4, 8  # attribution entry flags
PRESENT_NO_UI, PRESENT_RENEWED, PRESENT_SATURATED = 1, 2, 4  # PresentRecord.flags
PRESENT_ESTIMATED, PRESENT_GESTURE_LATENCY = 8, 64
PRESENT_GPU_TIMED, PRESENT_GPU_LOST = 16, 32
ROOT_SITE, OTHER_SITE = 0, 1  # site 0 is the root (empty name), site 1 `<other>`, the fold target
PAGE_NONE, PAGE_OTHER = 0, 0xFFFF

UI_FIELDS = ("input", "timers_mail", "effects", "build", "bindings", "layout", "shape", "paint", "commit", "forgiven")
# The outer phases a frame's UI time sums (`UiTime::is_work`, D389): `tools/field.py selftest-obs` checks them.
UI_WORK = ("input", "timers_mail", "build", "layout", "paint", "commit")
COUNT_FIELDS = (  # gui::profile::record::COUNTS, snake_cased
    "writes", "effects", "setups", "unmounts", "remounts", "bindings_ran", "bindings_unchanged",
    "layout_asks", "layout_ran", "layout_unchanged", "placements", "measures",
    "visits_resolved", "visits_walked", "visits_placed", "shaped", "shaped_unchanged", "glyphs",
    "chunks", "chunks_recorded", "chunks_relaid", "chunks_repainted", "chunks_unchanged", "chunks_moved",
    "chunks_visited", "encoded", "uploaded_bytes", "atlas_bytes", "damage_px", "damage_rects", "layers",
    "layers_kept", "nodes", "access_sent", "allocations", "allocated_bytes", "duplicate_keys", "late_writes",
)
# Byte offset of each named FrameRecord field (gui::profile::record `at`); checked against RECORD by selftest-obs.
RECORD_AT = {"version": 0, "flags": 1, "window": 2, "page": 4, "cause": 6, "frame": 8, "commit": 16, "t0": 24,
             "first_input": 32, "inputs": 36, "times": 40, "shown": 80, "gpu": 84, "render": 88,
             "input_to_shown": 92, "missed": 96, "jank": 98, "counts": 104, "detectors": 256, "top_writes": 264,
             "end": 328}
VERSION = 1
# FrameRecord, 384 bytes (gui::profile::record `at`): keys 0-39, UI times 40-79, joined 80-103, counts 104-255,
# detectors 256, top writes 264-327, pad.
RECORD = struct.Struct("<BBHHHQQQII" + "10I" + "IIIIHB5x" + "38I" + "I4x" + "IH2x" * 8 + "56x")
RECORD_KEYS = ("version", "flags", "window", "page", "cause_bits", "frame", "commit", "t0_ns", "first_input_seq",
               "inputs")
JOINED_KEYS = ("shown_ns", "gpu_ns", "render_ns", "input_to_shown_us", "missed_vblanks", "jank")
# Attribution block: header (version u8, flags u8, entries u16, folded ops u32), then at most 256 28-byte entries.
BLOCK = struct.Struct("<BBHI")
BLOCK_ENTRIES = 256
BLOCK_FOLDED, BLOCK_SATURATED = 1, 2  # header flags: some entry holds folded ops; the folded count was clipped
ENTRY = struct.Struct("<IIBBHIIII")
# PresentRecord, 64 bytes.
FRAMES_VERSION, PRESENT_VERSION = 3, 2
PRESENT = struct.Struct("<BBHIQQQQQQII")
OS_WINDOW = struct.Struct("<H")
PROFILE_FIELDS = ("page", "why", "phase", "site", "op", "count", "unchanged", "self_ns", "max_ns")
assert len(COUNT_FIELDS) == 38 and RECORD.size == 384 and ENTRY.size == 28 and PRESENT.size == 64
assert BLOCK.size == 8


def why(kind: str, ident: int = 0) -> int:
    return (WHY[kind] << WHY_SHIFT) | (ident & WHY_ID)


def input_why(kind: str, seq: int) -> int:
    return why("Input", (INPUT_KINDS.index(kind) << INPUT_SEQ_BITS) | (seq & ((1 << INPUT_SEQ_BITS) - 1)))


def engine_why(reason: str) -> int:
    return why("Engine", next(code for code, name in ENGINE_REASONS.items() if name == reason))


def why_kind(value: int) -> str:
    kind = value >> WHY_SHIFT
    return WHY_KINDS[kind] if kind < len(WHY_KINDS) else f"kind{kind}"


def name_of(table, index):
    return table[index] if 0 <= index < len(table) else f"#{index}"


# --------------------------------------------------------------------------------------------------------------
# Varints, blobs and the binary records.


def put_varint(out: bytearray, value: int) -> None:
    if value < 0:
        raise FormatError("negative varint")
    while value >= 0x80:
        out.append((value & 0x7F) | 0x80)
        value >>= 7
    out.append(value)


def get_varint(buf, pos: int) -> tuple[int, int]:
    result = shift = 0
    while True:
        if pos >= len(buf):
            raise FormatError("truncated varint")
        byte = buf[pos]
        pos += 1
        if shift == 63 and byte > 1:
            raise FormatError("varint exceeds u64")
        result |= (byte & 0x7F) << shift
        if byte < 0x80:
            if shift and byte == 0:
                raise FormatError("non-canonical varint")
            return result, pos
        shift += 7


def blob_out(raw: bytes) -> str:
    """A blob as sent: zlib level 6, then unpadded RFC 1924 base85."""
    return base64.b85encode(zlib.compress(raw, 6), pad=False).decode("ascii")


BLOB_CAP = 64 << 20  # inflated bytes one blob may hold; a blob sent under 48 KB never comes near it


def blob_in(value, cap: int = BLOB_CAP) -> bytes:
    """Undo `blob_out`, inflating at most `cap` bytes."""
    if not isinstance(value, str) or not value:
        raise FormatError("missing blob")
    if len(value) % 5 == 1:
        raise FormatError("invalid base85 length")
    try:
        data = base64.b85decode(value)
    except ValueError as error:
        raise FormatError(f"invalid base85 blob: {error}") from None
    stream = zlib.decompressobj()
    try:
        out = stream.decompress(data, cap + 1)
    except zlib.error as error:
        raise FormatError(f"blob does not inflate: {error}") from None
    if len(out) > cap:
        raise FormatError(f"blob inflates past {cap} bytes")
    if not stream.eof:
        raise FormatError("truncated zlib blob")
    if stream.unused_data:
        raise FormatError("trailing bytes after zlib blob")
    return out


def u32(value) -> int:
    return max(0, min(int(value), 0xFFFFFFFF))


def pack_record(r: dict) -> bytes:
    top = list(r.get("top_writes", ()))[:8]
    top += [(0, 0)] * (8 - len(top))
    return RECORD.pack(
        VERSION, r.get("flags", 0), r.get("window", 0), r.get("page", 0), r.get("cause_bits", 0), r["frame"],
        r.get("commit", 0), r["t0_ns"], r.get("first_input_seq", 0), r.get("inputs", 0),
        *(u32(r["ui"].get(k, 0)) for k in UI_FIELDS),
        u32(r.get("shown_ns", 0)), u32(r.get("gpu_ns", 0)), u32(r.get("render_ns", 0)),
        u32(r.get("input_to_shown_us", 0)), min(r.get("missed_vblanks", 0), 0xFFFF), r.get("jank", 0),
        *(u32(r["counts"].get(k, 0)) for k in COUNT_FIELDS), u32(r.get("detectors", 0)),
        *(min(v, 0xFFFF) if i % 2 else u32(v) for pair in top for i, v in enumerate(pair)),
    )


def unpack_record(buf, pos: int = 0) -> dict:
    v = RECORD.unpack_from(buf, pos)
    if v[0] != VERSION:
        raise FormatError(f"frame record version {v[0]}")
    r = dict(zip(RECORD_KEYS, v[:10]))
    r["ui"] = dict(zip(UI_FIELDS, v[10:20]))
    r.update(zip(JOINED_KEYS, v[20:26]))
    if r["jank"] >= len(JANK):
        raise FormatError(f"jank code {r['jank']}")
    r["counts"] = dict(zip(COUNT_FIELDS, v[26:64]))
    r["detectors"] = v[64]
    pairs = v[65:81]
    r["top_writes"] = [(pairs[i], pairs[i + 1]) for i in range(0, 16, 2) if pairs[i] or pairs[i + 1]]
    return r


ENTRY_KEYS = ("site", "why", "phase", "op", "flags", "count", "unchanged", "self_ns", "max_ns")
PRESENT_KEYS = (
    "version", "flags", "inputs", "gpu_ns", "commit", "vblank_ns", "target_ns", "drawing_ns", "submitted_ns",
    "shown_ns", "present_seq", "input_to_shown_us",
)
ENTRY_KEY_WIDTHS = (4, 4, 1, 1, 2)
MEMBER_WIDTHS = (4, 8)


def column_offsets(fields):
    offset = 0
    for name, width in fields:
        yield name, offset, width
        offset += width


# D329, in little-endian byte order. Widths include all reserved and pad bytes.
FRAME_COLUMNS = tuple(column_offsets((
    *zip(RECORD_KEYS, (1, 1, 2, 2, 2, 8, 8, 8, 4, 4)),
    *((f"ui.{name}", 4) for name in UI_FIELDS),
    *zip(JOINED_KEYS, (4, 4, 4, 4, 2, 1)),
    *((f"reserved.{i}", 1) for i in range(5)),
    *((f"counts.{name}", 4) for name in COUNT_FIELDS),
    ("detectors", 4), ("reserved", 4),
    *((f"top_writes.{i}.{name}", width) for i in range(8) for name, width in (("name", 4), ("writes", 2), ("pad", 2))),
    *((f"pad.{i}", 4) for i in range(14)),
    ("block.version", 1), ("block.flags", 1), ("block.entries", 2), ("block.folded_ops", 4),
)))
PRESENT_COLUMNS = tuple(column_offsets(zip(PRESENT_KEYS, (1, 1, 2, 4, 8, 8, 8, 8, 8, 8, 4, 4))))
PRESENT_RELATIVE = {"target_ns", "drawing_ns", "submitted_ns", "shown_ns"}
FRAME_HEADER_SIZE = RECORD.size + BLOCK.size
assert len(FRAME_COLUMNS) == 113 and sum(width for _, _, width in FRAME_COLUMNS) == FRAME_HEADER_SIZE
assert len(PRESENT_COLUMNS) == 12 and sum(width for _, _, width in PRESENT_COLUMNS) == PRESENT.size


def encode_block(entries) -> bytes:
    """An attribution block (s4.2, gui::profile::record::encode_block): its 8-byte header and the entries.

    The header's `folded` is exactly the sum of the counts of the FOLDED entries, clipped at u32 with flag bit 1;
    flag bit 0 says some entry holds folded ops."""
    if len(entries) > BLOCK_ENTRIES:
        raise FormatError(f"attribution block over {BLOCK_ENTRIES} entries")
    folded = sum(e["count"] for e in entries if e["flags"] & ENTRY_FOLDED)
    flags = (BLOCK_FOLDED if folded else 0) | (BLOCK_SATURATED if folded > 0xFFFFFFFF else 0)
    out = bytearray(BLOCK.pack(VERSION, flags, len(entries), u32(folded)))
    for e in entries:
        out += ENTRY.pack(*(u32(e[k]) if k not in ("phase", "op", "flags") else e[k] for k in ENTRY_KEYS))
    return bytes(out)


def decode_block(raw, pos: int) -> tuple[list, dict, int]:
    """Entries, the header (`folded_ops`, `folded_clipped`) and the position after the block."""
    if pos + BLOCK.size > len(raw):
        raise FormatError("truncated attribution block header")
    version, flags, n, folded = BLOCK.unpack_from(raw, pos)
    if version != VERSION:
        raise FormatError(f"attribution block version {version}")
    if n > BLOCK_ENTRIES:  # DecodeError::Bounds: checked before reading any entry
        raise FormatError(f"attribution block of {n} entries, more than {BLOCK_ENTRIES}")
    head = {"folded_ops": folded, "folded_clipped": bool(flags & BLOCK_SATURATED)}
    pos += BLOCK.size
    if pos + n * ENTRY.size > len(raw):
        raise FormatError("truncated attribution block")
    entries = [dict(zip(ENTRY_KEYS, ENTRY.unpack_from(raw, pos + i * ENTRY.size))) for i in range(n)]
    for e in entries:  # as gui::profile::record::decode_block: an undefined code is an error, not a guess
        if e["why"] >> WHY_SHIFT >= len(WHY_KINDS) or e["phase"] >= len(PHASES) or e["op"] >= len(OPS):
            raise FormatError(f"attribution entry with an undefined code: {e}")
    return entries, head, pos + n * ENTRY.size


def width_mask(width):
    return (1 << (8 * width)) - 1


def write_delta(out, value, width):
    bits = 8 * width
    signed = ((value + (1 << (bits - 1))) & width_mask(width)) - (1 << (bits - 1))
    put_varint(out, (signed << 1) ^ (signed >> (bits - 1)))


class FrameReader:
    def __init__(self, raw):
        self.raw = raw
        self.pos = 0

    def take(self, size):
        end = self.pos + size
        if end > len(self.raw):
            raise FormatError("truncated frames blob")
        value = self.raw[self.pos:end]
        self.pos = end
        return value

    def varint(self, width=8):
        value, self.pos = get_varint(self.raw, self.pos)
        if value > width_mask(width):
            raise FormatError(f"varint exceeds u{width * 8}")
        return value

    def delta(self, width):
        value = self.varint(width)
        return (value >> 1) ^ -(value & 1)

    def bound(self, minimum, section):
        if minimum > len(self.raw) - self.pos:
            raise FormatError(f"{section} count exceeds bytes left")


def write_columns(out, rows, columns, relative=()):
    for name, offset, width in columns:
        base = last_delta = 0
        mask = width_mask(width)
        for row in rows:
            value = int.from_bytes(row[offset:offset + width], "little")
            if name in relative:
                value = (value - int.from_bytes(row[16:24], "little")) & mask
            delta = (value - base) & mask
            if name == "frame":
                write_delta(out, delta - 1, width)
            elif name == "t0_ns":
                write_delta(out, delta - last_delta, width)
                last_delta = delta
            else:
                write_delta(out, delta, width)
            base = value


def read_columns(reader, count, size, columns, relative=()):
    rows = [bytearray(size) for _ in range(count)]
    for name, offset, width in columns:
        base = last_delta = 0
        mask = width_mask(width)
        for row in rows:
            delta = reader.delta(width)
            if name == "frame":
                delta += 1
            elif name == "t0_ns":
                delta = last_delta = (last_delta + delta) & mask
            base = (base + delta) & mask
            value = base
            if name in relative:
                value = (base + int.from_bytes(row[16:24], "little")) & mask
            row[offset:offset + width] = value.to_bytes(width, "little")
    return rows


def write_entries(out, records):
    previous = []
    keys, costs = [], []
    for record in records:
        entries = list(ENTRY.iter_unpack(record[FRAME_HEADER_SIZE:]))
        for index, entry in enumerate(entries):
            before = previous[index] if index < len(previous) else None
            same = before is not None and entry[:5] == before[:5]
            out.append(int(same))
            if not same:
                keys.append(entry[:5])
            costs.append((entry[5:], before[5:] if same else (0, 0, 0, 0)))
        previous = entries
    for key in keys:
        for value in key:
            put_varint(out, value)
    for column in range(4):
        for values, bases in costs:
            write_delta(out, values[column] - bases[column], 4)


def read_entries(reader, records):
    counts = [BLOCK.unpack_from(record, RECORD.size)[2] for record in records]
    if any(count > BLOCK_ENTRIES for count in counts):
        raise FormatError(f"attribution block over {BLOCK_ENTRIES} entries")
    total = sum(counts)
    reader.bound(total * 5 + 3, "entry")
    flags = reader.take(total)
    if any(flag > 1 for flag in flags):
        raise FormatError("invalid same-key flag")
    reader.bound(flags.count(0) * 5 + total * 4 + 3, "entry key")
    previous = []
    entries = []
    start = 0
    zero = (0, 0, 0, 0)
    for count in counts:
        current = []
        for index, same in enumerate(flags[start:start + count]):
            if same:
                if index >= len(previous):
                    raise FormatError("same-key flag without a slot in the preceding frame")
                key, bases, _ = previous[index]
            else:
                key = tuple(reader.varint(width) for width in ENTRY_KEY_WIDTHS)
                bases = zero
            current.append((key, [0] * 4, bases))
        entries.extend(current)
        start += count
        previous = current

    for column in range(4):
        for _, values, bases in entries:
            values[column] = (bases[column] + reader.delta(4)) & width_mask(4)
    start = 0
    for record, count in zip(records, counts):
        for key, values, _ in entries[start:start + count]:
            record += ENTRY.pack(*key, *values)
        start += count


def encode_frame_bytes(records, presents=(), window=0) -> bytes:
    """Encode packed frame-plus-block bytes and (packed present, members) pairs."""
    for record in records:
        if len(record) < FRAME_HEADER_SIZE:
            raise FormatError("truncated frame and block header")
        count = BLOCK.unpack_from(record, RECORD.size)[2]
        if count > BLOCK_ENTRIES or len(record) != FRAME_HEADER_SIZE + count * ENTRY.size:
            raise FormatError("invalid packed attribution block size")
    if any(len(header) != PRESENT.size for header, _ in presents):
        raise FormatError("invalid packed present size")
    out = bytearray([FRAMES_VERSION])
    put_varint(out, len(records))
    write_columns(out, records, FRAME_COLUMNS)
    write_entries(out, records)
    out += OS_WINDOW.pack(window)
    put_varint(out, len(presents))
    write_columns(out, [header for header, _ in presents], PRESENT_COLUMNS, PRESENT_RELATIVE)
    for _, members in presents:
        put_varint(out, len(members))
    for column, width in enumerate(MEMBER_WIDTHS):
        base = 0
        for _, members in presents:
            for member in members:
                value = member[column]
                if not 0 <= value <= width_mask(width):
                    raise FormatError(f"present member value exceeds u{width * 8}")
                write_delta(out, value - base, width)
                base = value
    return bytes(out)


def decode_frame_bytes(raw: bytes) -> tuple[list, list, int]:
    """Rebuild the packed bytes exactly. The investigator validates their record codes separately."""
    reader = FrameReader(raw)
    if reader.take(1)[0] != FRAMES_VERSION:
        raise FormatError(f"frames blob version {raw[0]}")
    count = reader.varint()
    reader.bound(count * len(FRAME_COLUMNS) + OS_WINDOW.size + 1, "frame")
    records = read_columns(reader, count, FRAME_HEADER_SIZE, FRAME_COLUMNS)
    read_entries(reader, records)

    window, = OS_WINDOW.unpack(reader.take(OS_WINDOW.size))
    count = reader.varint()
    reader.bound(count * (len(PRESENT_COLUMNS) + 1), "present")
    headers = read_columns(reader, count, PRESENT.size, PRESENT_COLUMNS, PRESENT_RELATIVE)
    counts = [reader.varint() for _ in headers]
    total = sum(counts)
    reader.bound(total * len(MEMBER_WIDTHS), "present member")
    columns = []
    for width in MEMBER_WIDTHS:
        values = []
        base = 0
        for _ in range(total):
            base = (base + reader.delta(width)) & width_mask(width)
            values.append(base)
        columns.append(values)
    members = zip(*columns)
    presents = [(bytes(header), tuple(next(members) for _ in range(n))) for header, n in zip(headers, counts)]
    if reader.pos != len(raw):
        raise FormatError(f"{len(raw) - reader.pos} trailing bytes in frames blob")
    return [bytes(record) for record in records], presents, window


def encode_frames(records, presents=(), window=0) -> bytes:
    packed = [pack_record(r) + encode_block(r.get("entries", ())) for r in records]
    shown = [(PRESENT.pack(PRESENT_VERSION, *(p.get(k, 0) for k in PRESENT_KEYS[1:])), p.get("members", ()))
             for p in presents]
    return encode_frame_bytes(packed, shown, window)


def decode_frames(raw: bytes) -> tuple[list, list, int]:
    packed, shown, window = decode_frame_bytes(raw)
    records = []
    for block in packed:
        r = unpack_record(block)
        r["entries"], head, _ = decode_block(block, RECORD.size)
        r.update(head)
        records.append(r)
    presents = []
    for header, members in shown:
        present = dict(zip(PRESENT_KEYS, PRESENT.unpack(header)))
        if present["version"] != PRESENT_VERSION:
            raise FormatError(f"present record version {present['version']}")
        if not present["present_seq"]:
            raise FormatError("zero present sequence")
        if members and (not present["shown_ns"] or any(not seq for seq, _ in members)):
            raise FormatError("present membership requires a shown time and nonzero input sequences")
        present.update(window=window, members=members)
        presents.append(present)
    return records, presents, window


def encode_profile(stacks, folded=0) -> bytes:
    """A window `profile` (s6, gui::profile::fold): varints version, folded, stack count, nine per stack."""
    out = bytearray()
    for v in (VERSION, folded, len(stacks)):
        put_varint(out, v)
    for s in stacks:
        for key in PROFILE_FIELDS:
            put_varint(out, s[key])
    return bytes(out)


def profile_folded(raw: bytes) -> int:
    """The header's `folded`: stacks folded to fit the share plus additions folded on arrival (gui::profile::fold)."""
    return get_varint(raw, get_varint(raw, 0)[1])[0]


def decode_profile(raw: bytes) -> list:
    version, pos = get_varint(raw, 0) if raw else (None, 0)
    if version != VERSION:
        raise FormatError(f"profile blob version {version}")
    _folded, pos = get_varint(raw, pos)
    count, pos = get_varint(raw, pos)
    if count * len(PROFILE_FIELDS) > len(raw) - pos:
        raise FormatError("profile stack count exceeds bytes left")
    stacks = []
    for _ in range(count):
        s = {}
        for key in PROFILE_FIELDS:
            s[key], pos = get_varint(raw, pos)
        stacks.append(s)
    if pos != len(raw):
        raise FormatError(f"{len(raw) - pos} trailing bytes in profile blob")
    return stacks


# --------------------------------------------------------------------------------------------------------------
# Names: the per-session tables sent as deltas with each window (ADR-0051 s4.4).


class Keyed(str):
    """A text to print that compares by its key (D392): a site's code path, so two sites whose names print alike
    (a label holding `>`, two bodies of one short name, a clipped name) stay apart in every aggregation. It hashes
    as its text, so it may share a dict with plain strings; against a plain string it compares as text."""

    __slots__ = ("key",)

    def __new__(cls, text: str, key):
        obj = super().__new__(cls, text)
        obj.key = key
        return obj

    def __eq__(self, other):
        if isinstance(other, Keyed):
            return self.key == other.key
        return str.__eq__(self, other)

    def __ne__(self, other):
        return not self == other

    __hash__ = str.__hash__

    def __reduce__(self):
        return (Keyed, (str(self), self.key))


def key_of(text) -> tuple:
    """The key a text aggregates by: a Keyed text's key, else the text."""
    return text.key if isinstance(text, Keyed) else (text,)


class Names:
    """A session's interner tables. A site is `(parent, name, kind, code, at)`: `name` prints, `code` (16 hex
    digits, wire v4, D392) tells sites apart, `kind` is what a signature names; a v3 row has neither, so its name
    stands for both."""

    def __init__(self):
        self.sites = {ROOT_SITE: (None, "", None, None, None), OTHER_SITE: (ROOT_SITE, "<other>", None, None, None)}
        self.names = {0: "<other>"}
        self.pages = {PAGE_NONE: "-", PAGE_OTHER: "<other>"}
        self.page_labels = {}
        self._paths = {}

    def merge(self, delta) -> None:
        if not isinstance(delta, dict):
            return
        for row in delta.get("sites", ()):
            sid, parent, name, *rest = row
            kind, code, at = (list(rest) + [None, None, None])[:3]
            self.sites[int(sid)] = (int(parent), str(name), kind, code, at)
        for nid, name in delta.get("names", ()):
            self.names[int(nid)] = str(name)
        for pid, name, *label in delta.get("pages", ()):
            self.pages[int(pid)] = str(name)
            if label:
                self.page_labels[name] = label[0]
        self._paths.clear()

    def path(self, sid: int) -> tuple:
        """The site's segments from the root, each a Keyed name keyed by its code."""
        if sid in self._paths:
            return self._paths[sid]
        segments, seen, cur = [], set(), sid
        while cur != ROOT_SITE and cur not in seen:
            seen.add(cur)
            entry = self.sites.get(cur)
            if entry is None:
                segments.append(Keyed(f"site#{cur}", ("site#", cur)))
                break
            parent, name, _, code, _ = entry
            segments.append(Keyed(name, ("code", code) if code else ("name", name)))
            cur = parent
        result = tuple(reversed(segments)) or (Keyed("<root>", ("root",)),)
        self._paths[sid] = result
        return result

    def site(self, sid: int) -> str:
        """The site's path to print, joined by `>`, keyed by its segments' codes."""
        path = self.path(sid)
        return Keyed(">".join(path), tuple(seg.key for seg in path))

    def grouped_bodies(self) -> list:
        """Kinds that more than one body of this build carry (D392): what one signature groups. Each is
        `(name, kind, bodies, [at...])`: how many bodies and their call sites, the most bodies first."""
        codes = defaultdict(dict)
        for _, name, kind, code, at in self.sites.values():
            if kind and code:
                codes[(name, kind)][code] = at or "-"
        return sorted(((name, kind, len(ats), sorted(set(ats.values()))) for (name, kind), ats in codes.items()
                       if len(ats) > 1), key=lambda g: (-g[2], g[0], g[1]))

    def name(self, nid: int) -> str:
        return self.names.get(nid, f"name#{nid}")

    def page(self, pid: int) -> str:
        return self.pages.get(pid, f"page#{pid}")

    def why(self, value: int, exact: bool = False) -> str:
        kind, ident = why_kind(value), value & WHY_ID
        if kind == "Signal":
            return f"Signal({self.name(ident)})"
        if kind == "Input":
            text = name_of(INPUT_KINDS, ident >> INPUT_SEQ_BITS)
            return f"Input({text}#{ident & ((1 << INPUT_SEQ_BITS) - 1)})" if exact else f"Input({text})"
        if kind in SITE_WHYS:
            site = self.site(ident)
            return Keyed(f"{kind}({site})", (kind, site.key))
        if kind == "Resize":
            return f"Resize(window {ident})"
        if kind in ("Theme", "Unknown"):
            return kind
        if kind == "Engine":
            return f"Engine({ENGINE_REASONS.get(ident, ident)})"
        return f"{kind}#{ident}"


# --------------------------------------------------------------------------------------------------------------
# Loading: intake bodies, Datadog API pulls and JSON lines, all reduced to plain log and RUM event objects.

RUM_TYPES = {"view", "action", "error", "long_task", "resource"}


def dig(obj, key, default=None):
    """`obj[key]`, or the nested path for a dotted key (Datadog nests dotted attributes when it stores them)."""
    if not isinstance(obj, dict):
        return default
    if key in obj:
        return obj[key]
    cur = obj
    for part in key.split("."):
        if not isinstance(cur, dict) or part not in cur:
            return default
        cur = cur[part]
    return cur


def iso_ms(text):
    """Epoch ms of a Datadog ISO timestamp (`2026-12-03T11:41:54.681Z`), or None."""
    try:
        return round(datetime.fromisoformat(str(text).replace("Z", "+00:00")).timestamp() * 1000)
    except ValueError:
        return None


def unwrap(item):
    """A Datadog API search item becomes the event it holds, with its Datadog id kept as `_dd_id`.

    A pulled RUM event has no `date` of its own: the item's ISO `timestamp` stands in for it."""
    attrs = item.get("attributes") if isinstance(item, dict) else None
    if isinstance(attrs, dict) and isinstance(attrs.get("attributes"), dict) and "id" in item:
        inner = dict(attrs["attributes"])
        for key in ("service", "message", "status", "timestamp", "tags"):
            if key in attrs and key not in inner:
                inner[key] = attrs[key]
        if inner.get("date") is None and attrs.get("timestamp") is not None:
            inner["date"] = iso_ms(attrs["timestamp"])
        inner["_dd_id"] = item["id"]
        return inner
    return item


def digest(value) -> str | None:
    if value is None:
        return None
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def view_revision(event):
    return dig(event, "_dd.document_version") or 0, dig(event, "view.time_spent") or 0


def event_key(event, rum: bool) -> tuple:
    """What makes two copies of one event the same event, whatever shape or pull they came from."""
    if rum:
        kind = dig(event, "type")
        ident = dig(event, f"{kind}.id")
        return ("rum", dig(event, "session.id"), kind, ident,
                digest({k: v for k, v in event.items() if k != "_dd_id"}) if ident is None else None)
    kind = dig(event, "kind")
    if kind == "session":
        return ("log", dig(event, "session_id"), kind)
    if kind == "frames":
        return ("log", dig(event, "session_id"), kind, dig(event, "window_index"),
                digest(dig(event, "blob")), digest(dig(event, "names")))
    if kind in ("window", "incident"):
        return ("log", dig(event, "session_id"), kind, dig(event, "window_index"), dig(event, "frame"),
                dig(event, "incident.signature"), digest(dig(event, "blob")), digest(dig(event, "profile")),
                digest(dig(event, "names")), dig(event, "date") if kind == "incident" else None,
                dig(event, "window"), dig(event, "present_seq"), dig(event, "input_seq"))
    plain = {k: v for k, v in event.items() if k != "_dd_id"}
    return ("log", dig(event, "session_id"), kind, digest(plain))


def expand(obj):
    if isinstance(obj, list):
        for item in obj:
            yield from expand(item)
    elif isinstance(obj, dict):
        if isinstance(obj.get("data"), list) and "kind" not in obj and "type" not in obj:
            for item in obj["data"]:
                yield unwrap(item)
        else:
            yield unwrap(obj)


def read_events(path: Path):
    text = path.read_text()
    if path.suffix in (".jsonl", ".ndjson"):
        for line in text.splitlines():
            if line.strip():
                yield from expand(json.loads(line))
    else:
        yield from expand(json.loads(text))


class Session:
    def __init__(self, sid: str):
        self.id = sid
        self.meta = {}
        self.names = Names()
        self.windows = []
        self.frames_logs = []
        self.incidents = []
        self.other_logs = []
        self.views, self.actions, self.errors, self.long_tasks = [], [], [], []
        self.stacks = []
        self.records = {}
        self.presents = []
        self.presents_by_id = {}
        self.present_membership = {}
        self.covering_presents = defaultdict(list)
        self.problems = []

    service = property(lambda self: str(self.meta.get("service", "?")))
    version = property(lambda self: str(self.meta.get("version", "?")))
    os = property(lambda self: str(self.meta.get("os", "?")))
    anchor_ms = property(lambda self: int(self.meta.get("mono0_epoch_ms") or 0))

    @property
    def interval_ns(self) -> int:
        displays = self.meta.get("displays") or [{}]
        return int(displays[0].get("refresh_ns") or 16_666_667)

    def mono_of_date(self, date) -> int:
        return int((float(date) - self.anchor_ms) * 1_000_000) if date is not None else 0

    def mono_of(self, event) -> int:
        """A RUM event's session-monotonic ns: its `context.mono_ns`, which gui-telemetry sends on every event. A
        date is re-anchored after a sleep (the session's clock stops, the wall clock does not), so it maps back
        through the session anchor only for events sent before that field."""
        mono = dig(event, "context.mono_ns")
        return int(mono) if mono is not None else self.mono_of_date(dig(event, "date"))

    @property
    def rules_versions(self) -> list:
        """The detector rules versions the session's window logs and perf incidents name; 0 for logs without one
        (judged before rules were versioned)."""
        logs = [*self.windows, *(i for i in self.incidents if dig(i, "incident.kind") == "perf")]
        return sorted({int(dig(log, "rules_version") or 0) for log in logs})

    def sorted_records(self):
        return [self.records[k] for k in sorted(self.records, key=lambda k: (self.records[k]["t0_ns"], k))]

    @property
    def frames(self) -> int:
        counted = sum(int(dig(w, "frames", 0) or 0) for w in self.windows)
        return counted or len(self.records)

    @property
    def duration_ns(self) -> int:
        ends = [int(dig(w, "t0_ns", 0)) + int(dig(w, "dur_ns", 0)) for w in self.windows]
        ends += [r["t0_ns"] + r["shown_ns"] for r in self.records.values()]
        ends += [self.mono_of(e) for e in [*self.actions, *self.views, *self.long_tasks]
                 if dig(e, "date") is not None or dig(e, "context.mono_ns") is not None]
        ends += [p["shown_ns"] for p in self.presents]
        return max(ends, default=0)

    def page_names(self) -> list:
        seen = {}
        for v in self.views:
            seen.setdefault(str(dig(v, "view.name")), None)
        for w in self.windows:
            for name in (dig(w, "pages") or {}):
                seen.setdefault(name, None)
        for r in self.sorted_records():
            seen.setdefault(self.names.page(r["page"]), None)
        return [p for p in seen if p not in ("-", "None")]

    def finish(self) -> None:
        self.windows.sort(key=lambda w: int(dig(w, "window_index", 0)))
        for log in [*self.windows, *self.frames_logs, *self.incidents]:
            self.names.merge(dig(log, "names"))
        for w in self.windows:
            index = int(dig(w, "window_index", 0))
            try:
                raw = blob_in(dig(w, "profile"))
                w["_folded"] = profile_folded(raw)
                for s in decode_profile(raw):
                    s["window"] = index
                    self.stacks.append(s)
            except (FormatError, ValueError) as error:
                self.problems.append(f"window {index}: profile {error}")
        for log in self.frames_logs:
            self._take_frames(log, f"frames log of window {dig(log, 'window_index')}")
        for log in self.incidents:
            if dig(log, "blob") is not None:
                log["_frames"] = self._take_frames(log, f"incident {dig(log, 'incident.signature')}")
        self.presents = sorted(self.presents_by_id.values(), key=lambda p: (p["drawing_ns"], p["window"], p["present_seq"]))
        # In sequence order, only presents that advance the highest shown commit can
        # be the first covering present. Their commits are strictly increasing.
        for p in sorted(self.presents, key=lambda p: p["present_seq"]):
            if p["shown_ns"] and p["commit"]:
                covering = self.covering_presents[p["window"]]
                if not covering or p["commit"] > covering[-1]["commit"]:
                    covering.append(p)
        # Session order is the session's own time: a date steps back with the wall clock and moves after a sleep.
        self.views.sort(key=lambda v: (self.mono_of(v), dig(v, "date", 0)))
        self.actions.sort(key=lambda a: (self.mono_of(a), dig(a, "date", 0)))

    def _take_frames(self, log, label) -> list:
        try:
            records, presents, _ = decode_frames(blob_in(dig(log, "blob")))
            self._index_presents(presents)
        except (FormatError, ValueError, struct.error) as error:
            self.problems.append(f"{label}: {error}")
            return []
        for r in records:
            self.records.setdefault((r["window"], r["frame"]), r)
        return [(r["window"], r["frame"]) for r in records]

    def _index_presents(self, presents):
        """Validate the whole capture before adding any present or membership to the session."""
        new_presents, new_members = {}, {}
        for p in presents:
            window, present_seq = p["window"], p["present_seq"]
            key = (window, present_seq)
            old = new_presents.get(key, self.presents_by_id.get(key))
            if old is not None:
                if old != p:
                    raise FormatError(f"conflicting present capture for window {window} present {present_seq}")
                continue
            new_presents[key] = p
            for seq, arrival in p["members"]:
                member = (window, seq)
                if member in new_members or member in self.present_membership:
                    raise FormatError(f"conflicting membership for window {window} input {seq}")
                new_members[member] = (present_seq, arrival)
        self.presents_by_id.update(new_presents)
        self.present_membership.update(new_members)


class Store:
    def __init__(self):
        self.sessions = {}
        self.seen_ids = set()
        self.seen = {}
        self.duplicates = 0

    @classmethod
    def load(cls, paths) -> "Store":
        store = cls()
        files = []
        for path in map(Path, paths):
            if path.is_dir():  # out/ and selftest/ hold this tool's own exports, not field data
                files += sorted(p for p in path.rglob("*") if p.suffix in (".json", ".jsonl", ".ndjson")
                                and not {"out", "selftest"} & set(p.relative_to(path).parts[:-1]))
            elif path.exists():
                files.append(path)
        for path in files:
            for event in read_events(path):
                store.add(event)
        for session in store.sessions.values():
            session.finish()
        return store

    def session_for(self, sid) -> Session:
        sid = str(sid)
        if sid not in self.sessions:
            self.sessions[sid] = Session(sid)
        return self.sessions[sid]

    def fresh(self, event, rum: bool) -> bool:
        """False for a copy already loaded (same Datadog id, or the same event by `event_key`)."""
        dd_id = event.get("_dd_id")
        if dd_id is not None:
            if dd_id in self.seen_ids:
                self.duplicates += 1
                return False
            self.seen_ids.add(dd_id)
        key = event_key(event, rum)
        if key in self.seen:
            self.duplicates += 1
            return False
        self.seen[key] = event
        return True

    def add(self, event) -> None:
        if not isinstance(event, dict):
            return
        if dig(event, "type") in RUM_TYPES and dig(event, "session.id") is not None:
            s = self.session_for(dig(event, "session.id"))
            if dig(event, "type") == "view":  # a view is updated in place: keep its latest document
                key = event_key(event, True)
                old = self.seen.get(key)
                if old is not None:
                    self.duplicates += 1
                    if view_revision(event) > view_revision(old):
                        s.views[s.views.index(old)] = event
                        self.seen[key] = event
                    return
            if not self.fresh(event, True):
                return
            {"view": s.views, "action": s.actions, "error": s.errors, "long_task": s.long_tasks}.get(
                dig(event, "type"), []).append(event)
            return
        kind, sid = dig(event, "kind"), dig(event, "session_id")
        if kind is None or sid is None or not self.fresh(event, False):
            return
        s = self.session_for(sid)
        for key in ("service", "version", "commit"):
            if dig(event, key) is not None:
                s.meta.setdefault(key, dig(event, key))
        if kind == "session":
            for key, value in event.items():
                s.meta[key] = value
        elif kind == "window":
            s.windows.append(event)
        elif kind == "frames":
            s.frames_logs.append(event)
        elif kind == "incident":
            s.incidents.append(event)
        else:
            s.other_logs.append(event)

    def ordered(self) -> list:
        return sorted(self.sessions.values(), key=lambda s: (s.anchor_ms, s.id))

    def find(self, key: str) -> Session:
        if key in self.sessions:
            return self.sessions[key]
        hits = [s for s in self.sessions.values() if s.id.startswith(key)]
        if len(hits) != 1:
            known = ", ".join(s.id[:8] for s in self.ordered())
            raise LookupError(f"session {key!r} matches {len(hits)} sessions (known: {known})")
        return hits[0]

    def select(self, keys) -> list:
        """Sessions by id prefix, `service@version` or `service`; no keys means every session."""
        if not keys:
            return self.ordered()
        chosen = []
        for key in keys:
            if "@" in key:
                service, version = key.split("@", 1)
                hits = [s for s in self.ordered() if s.service == service and s.version == version]
            else:
                hits = [s for s in self.ordered() if s.service == key]
                if not hits:
                    hits = [self.find(key)]
            if not hits:
                raise LookupError(f"no session matches {key!r}")
            chosen += [s for s in hits if s not in chosen]
        return chosen


# --------------------------------------------------------------------------------------------------------------
# Small helpers.


def ms(ns) -> str:
    return f"{ns / 1e6:.2f}"


def pct(part, whole) -> str:
    return f"{100 * part / whole:.1f}%" if whole else "-"


def percentile(values, q):
    values = sorted(values)
    if not values:
        return 0
    return values[min(len(values) - 1, max(0, math.ceil(q * len(values)) - 1))]


def waste_ns(s) -> int:
    return s["self_ns"] * s["unchanged"] // s["count"] if s["count"] else 0


def stamp(session: Session, mono_ns: int = 0) -> str:
    if not session.anchor_ms:
        return "-"
    when = datetime.fromtimestamp((session.anchor_ms + mono_ns / 1e6) / 1000, timezone.utc)
    return when.strftime("%Y-%m-%d %H:%M:%S")


def table(rows, headers) -> str:
    cells = [list(map(str, headers))] + [[str(c) for c in row] for row in rows]
    widths = [max(len(row[i]) for row in cells) for i in range(len(headers))]
    lines = ["  ".join(c.ljust(w) for c, w in zip(row, widths)).rstrip() for row in cells]
    lines.insert(1, "  ".join("-" * w for w in widths))
    return "\n".join(lines)


def resolve(session: Session, s, exact=False) -> dict:
    n = session.names
    return {
        "page": n.page(s["page"]) if "page" in s else "-", "why": n.why(s["why"], exact),
        "phase": name_of(PHASES, s["phase"]), "site": n.site(s["site"]), "op": name_of(OPS, s["op"]),
    }


def causes_text(bits: int) -> str:
    return ",".join(k for i, k in enumerate(WHY_KINDS) if bits >> i & 1) or "none"


def detectors_text(bits: int) -> str:
    return ",".join(d for i, d in enumerate(DETECTORS) if bits >> i & 1)


def ui_total(r) -> int:
    """A frame's UI time: the sum of its outer phases, as gui judges it (`gui::profile::ui_work_ns`, D389).
    Effects, bindings and shape run inside them; forgiven is not work."""
    return sum(r["ui"].get(k, 0) for k in UI_WORK)


def in_window(session, s, window) -> bool:
    return window is None or s.get("window") == window


class Agg:
    __slots__ = ("count", "unchanged", "self_ns", "max_ns", "waste_ns", "sessions", "pages", "frames")

    def __init__(self):
        self.count = self.unchanged = self.self_ns = self.max_ns = self.waste_ns = 0
        self.sessions, self.pages, self.frames = set(), set(), set()

    def add(self, s, session=None, page=None, frame=None):
        self.count += s["count"]
        self.unchanged += s["unchanged"]
        self.self_ns += s["self_ns"]
        self.max_ns = max(self.max_ns, s["max_ns"])
        self.waste_ns += waste_ns(s)
        if session is not None:
            self.sessions.add(session)
        if page is not None:
            self.pages.add(page)
        if frame is not None:
            self.frames.add(frame)
        return self


def aggregate_stacks(sessions, page=None, window=None, exact=False) -> dict:
    """(site, why, phase, op) -> Agg over the window profiles of the sessions."""
    out = defaultdict(Agg)
    pages = select_pages(sessions, page)
    for session in sessions:
        for s in session.stacks:
            if not in_window(session, s, window):
                continue
            r = resolve(session, s, exact)
            if pages is not None and r["page"] not in pages:
                continue
            out[(r["site"], r["why"], r["phase"], r["op"])].add(s, session.id, r["page"])
    return out


def page_label(name: str | None) -> str:
    """The collector escapes delimiters inside each label before joining the path."""
    if name is None or name == "<other>":
        return name or "-"
    return unquote(name.rsplit(">", 1)[-1].partition("@")[0])


class PageIndex:
    def __init__(self, sessions):
        self.names = set()
        self.separate = {}
        for session in sessions:
            self.separate.update(session.names.page_labels)
            self.names.update(session.page_names())
            self.names.update(name for pid, name in session.names.pages.items() if pid not in (PAGE_NONE, PAGE_OTHER))
            self.names.update(session.names.page(s["page"]) for s in session.stacks)
            self.names.update(session.names.page(r["page"]) for r in session.records.values())
            for event in (*session.incidents, *session.actions, *session.errors):
                name = dig(event, "page") or dig(event, "view.name")
                if name is not None:
                    self.names.add(name)
        self.labels = defaultdict(set)
        for name in self.names:
            self.labels[self.label(name)].add(name)

    def label(self, name):
        return self.separate[name] if name in self.separate else page_label(name)

    def display(self, name):
        label = self.label(name)
        if len(self.labels.get(label, ())) > 1:
            return f"{label} [={name}]"
        return label


def select_pages(sessions, wanted):
    """Resolve a filter once across its input, including --format all and per-session exports."""
    if wanted is None or isinstance(wanted, frozenset):
        return wanted
    pages = PageIndex(sessions)
    if wanted.startswith("=") and wanted[1:] in pages.names:
        return frozenset([wanted[1:]])
    if wanted in pages.names and wanted != pages.label(wanted):
        return frozenset([wanted])
    matches = pages.labels.get(wanted)
    if not matches:
        matches = {name for name in pages.names if name.rsplit(">", 1)[-1] == wanted}
    if len(matches) > 1:
        print(f"warning: page {wanted!r} matches {len(matches)} identities: "
              + ", ".join(f"={name}" for name in sorted(matches)), file=sys.stderr)
    return frozenset(matches)


# --------------------------------------------------------------------------------------------------------------
# sessions


def sessions_rows(store: Store) -> list:
    rows = []
    for s in store.ordered():
        kinds = defaultdict(int)
        for log in s.incidents:
            kind = str(dig(log, "incident.kind"))
            kinds[f"perf:{dig(log, 'incident.detector')}" if kind == "perf" else kind] += 1
        rows.append({
            "session": s.id, "service": s.service, "version": s.version, "os": s.os, "start": stamp(s),
            "duration_s": round(s.duration_ns / 1e9, 1), "frames": s.frames, "pages": s.page_names(),
            "windows": len(s.windows), "records": len(s.records), "actions": len(s.actions),
            "incidents": dict(sorted(kinds.items())), "rules_versions": s.rules_versions, "problems": s.problems,
        })
    return rows


def sessions_text(store: Store) -> str:
    rows = sessions_rows(store)
    body = table(
        [(r["session"][:8], r["service"], r["version"], r["os"], r["start"], r["duration_s"], r["frames"],
          len(r["pages"]), r["actions"], ", ".join(f"{k}x{v}" for k, v in r["incidents"].items()) or "-",
          ",".join(map(str, r["rules_versions"])) or "-")
         for r in rows],
        ("session", "service", "version", "os", "start (UTC)", "dur s", "frames", "pages", "actions", "incidents",
         "rules"),
    )
    extra = []
    for row in rows:
        pages = PageIndex([store.sessions[row["session"]]])
        extra.append(f"{row['session'][:8]} pages: {' | '.join(map(pages.display, row['pages']))}")
    # Detectors judged by different rules are not one series (R4): say so where a reader compares sessions.
    versions = sorted({v for r in rows for v in r["rules_versions"]})
    if len(versions) > 1:
        each = ", ".join("%s %s" % (r["session"][:8], r["rules_versions"]) for r in rows)
        extra += [f"rules versions differ: {each}"]
    extra += [f"{r['session'][:8]} problem: {p}" for r in rows for p in r["problems"]]
    return "\n".join([body, *extra])


# --------------------------------------------------------------------------------------------------------------
# Joins use the session and OS window before any frame, present or input identity.


def action_frame(session, action):
    return session.records.get((dig(action, "context.window"), dig(action, "context.frame")))


def action_present(session, action):
    window = dig(action, "context.window")
    seq = dig(action, "context.input_seq")
    present_seq = dig(action, "context.present_seq")
    member = session.present_membership.get((window, seq))
    if member and (present_seq is None or present_seq == member[0]):
        present_seq, arrival = member
    else:
        arrival = None
    return present_seq, session.presents_by_id.get((window, present_seq)), arrival


def frame_present(session, frame):
    if not frame["commit"] or not frame["shown_ns"]:
        return None
    covering = session.covering_presents.get(frame["window"], ())
    i = bisect_left(covering, frame["commit"], key=lambda p: p["commit"])
    return covering[i] if i < len(covering) else None


def gpu_timing(present, frame=None):
    if present:
        if present["flags"] & PRESENT_GPU_LOST:
            return None, "lost"
        if present["flags"] & PRESENT_GPU_TIMED:
            return present["gpu_ns"], "measured"
    elif frame and frame["gpu_ns"]:
        return frame["gpu_ns"], "measured"
    return None, "unavailable"


def present_detector(present):
    return "input-latency" if present["flags"] & PRESENT_GESTURE_LATENCY else ""


INCIDENT_KEYS = ("window", "frame", "present_seq", "input_seq")


def incident_identity(event, rum=False):
    prefix = "context" if rum else "incident"
    keys = [dig(event, f"{prefix}.{key}") for key in ("signature", "detector")]
    return (*keys, *(dig(event, f"context.{key}" if rum else key) for key in INCIDENT_KEYS))


def incident_rows(session):
    errors = defaultdict(deque)
    # Joined on the session's own ms, not on the date: a date moves when the sender re-anchors after a sleep.
    for error in session.errors:
        if dig(error, "context.signature") and dig(error, "context.detector"):
            mono, date = dig(error, "context.mono_ns"), dig(error, "date")
            if mono is not None:
                when = int(mono) // 1_000_000
            else:
                when = int(date) - session.anchor_ms if session.anchor_ms and date is not None else None
            errors[incident_identity(error, rum=True), when].append(error)
    rows = []
    for log in session.incidents:
        t0 = dig(log, "t0_ns")
        when = int(t0) // 1_000_000 if t0 is not None else None
        identity = incident_identity(log)
        matches = errors.get((identity, when)) or errors.get((identity, None))
        error = matches.popleft() if matches else None
        # A log without t0_ns (the field recorder's) is placed by its date through the session's first anchor:
        # after a sleep that is off by the time slept, so the row is marked approximate.
        approximate = {} if t0 is not None else {"approximate": True}
        rows.append({
            "t_ns": t0 if t0 is not None else session.mono_of_date(dig(log, "date")), **approximate,
            "kind": "incident", "incident": dig(log, "incident.kind"),
            "signature": dig(log, "incident.signature"), "detector": dig(log, "incident.detector"),
            **{key: dig(log, key) for key in INCIDENT_KEYS},
            "page": dig(log, "page"), "jank": dig(log, "jank"), "latency_ms": dig(log, "latency_ms"),
            "top": dig(log, "top") or [], "attached_frames": len(log.get("_frames", [])),
            "rum_errors": [dig(error, "error.id")] if error else [], "rum_only": False,
        })
    for matches in errors.values():
        for e in matches:
            rows.append({
                "t_ns": session.mono_of(e), "kind": "incident", "incident": "perf",
                "signature": dig(e, "context.signature"), "detector": dig(e, "context.detector"),
                **{key: dig(e, f"context.{key}") for key in INCIDENT_KEYS},
                "page": dig(e, "view.name"), "jank": None, "latency_ms": None, "top": [], "attached_frames": 0,
                "rum_errors": [dig(e, "error.id")], "rum_only": True,
            })
    return rows


def incident_context(row, display):
    keys = " ".join(f"{key} {row[key]}" for key in INCIDENT_KEYS if row[key] is not None)
    errors = ", ".join(row["rum_errors"])
    return (f"{keys} page {display(row['page'])}, signature {row['signature']}, "
            f"jank {row['jank']}, latency {row['latency_ms']} ms, {row['attached_frames']} frames attached"
            + (f", RUM {'only ' if row['rum_only'] else ''}error {errors}" if errors else ""))


def action_kind(action) -> str:
    return str(dig(action, "context.input_kind") or dig(action, "action.type") or "?")


def top_entries(session, entries, n=3, key="self_ns"):
    ranked = sorted(entries, key=lambda e: (-e[key], e["site"], e["op"]))
    return [dict(resolve(session, e), **{k: e[k] for k in ("count", "unchanged", "self_ns", "flags")})
            for e in ranked[:n]]


def entry_text(e) -> str:
    return (f"{e['site']}.{e['op']} x{e['count']} ({e['unchanged']} unch) {ms(e['self_ns'])}ms "
            f"[{e['why']} / {e['phase']}]")


def window_telemetry(session):
    extras = defaultdict(lambda: defaultdict(int))
    for log in session.frames_logs:
        for key in ("names_cut", "cut"):
            if dig(log, key) is not None:
                extras[dig(log, "window_index")][key] += dig(log, key)
    fields = ("frames_sent", "frames_unsent", "frames_dropped", "presents_sent", "presents_unsent",
              "presents_repeated", "presents_dropped", "gpu_times_lost", "incidents_unsent", "resident_bytes", "cpu_us")
    for w in session.windows:
        info = {key: dig(w, key) for key in fields if dig(w, key) is not None}
        dropped = dict(dig(w, "dropped") or {})
        dropped.update({key.removeprefix("dropped."): value for key, value in w.items() if key.startswith("dropped.")})
        if dropped:
            info["dropped"] = dropped
        frame_logs = extras.pop(dig(w, "window_index"), {})
        for key in ("names_cut", "cut"):
            if key in w or key in frame_logs:
                info[key] = (dig(w, key) or 0) + frame_logs.get(key, 0)
        yield w, info


def timeline_rows(session: Session, start_s=None, end_s=None) -> list:
    rows = []
    for v in session.views:
        rows.append({"t_ns": session.mono_of(v), "kind": "view",
                     "page": dig(v, "view.name"), "view": dig(v, "view.id"),
                     "time_spent_ms": round((dig(v, "view.time_spent") or 0) / 1e6, 1)})
    for w, telemetry in window_telemetry(session):
        pages = dig(w, "pages") or {}
        rows.append({
            "t_ns": int(dig(w, "t0_ns", 0)), "kind": "window", "window": dig(w, "window_index"),
            "frames": dig(w, "frames"), "profile_folded": w.get("_folded", dig(w, "profile_folded", 0)),
            **telemetry,
            "pages": {
                name: {
                    "frames": p.get("frames"), "ui_p95_ms": round((dig(p, "phases_us.ui.p95") or 0) / 1e3, 2),
                    "shown_p95_ms": round((dig(p, "phases_us.shown.p95") or 0) / 1e3, 2),
                    "missed_vblanks": p.get("missed_vblanks"), "jank": p.get("jank"),
                    "waste_share": round(dig(p, "waste.unchanged", 0) / max(1, dig(p, "waste.ops", 0)), 3),
                } for name, p in pages.items()
            },
        })
    incidents = incident_rows(session)
    incident_frames, frame_actions = defaultdict(list), defaultdict(list)
    keyed_presents = {}
    for row in incidents:
        incident_frames[row["window"], row["frame"]].append(row["detector"] or row["incident"])
    for action in session.actions:
        key = (dig(action, "context.window"), dig(action, "context.frame"))
        frame_actions[key].append(f"{action_kind(action)}#{dig(action, 'context.input_seq')}")
        seq = dig(action, "context.present_seq")
        if key in session.records and seq is not None:
            previous = keyed_presents.get(key)
            if previous is None or seq < previous[0]:
                keyed_presents[key] = (seq, dig(action, "context.shown_ns"))
    for r in session.sorted_records():
        key = (r["window"], r["frame"])
        if key in keyed_presents:
            present_seq, shown_ns = keyed_presents[key]
            p = session.presents_by_id.get((r["window"], present_seq))
        else:
            p = frame_present(session, r)
            present_seq = p["present_seq"] if p else None
            shown_ns = None
        if p:
            shown_ns = p["shown_ns"] or None
        elif shown_ns is None and 0 < r["shown_ns"] < 0xFFFFFFFF:
            shown_ns = r["t0_ns"] + r["shown_ns"]
        gpu_ns, gpu_status = gpu_timing(p, r)
        rows.append({
            "t_ns": r["t0_ns"], "kind": "frame", "window": r["window"], "frame": r["frame"], "commit": r["commit"],
            "page": session.names.page(r["page"]), "causes": causes_text(r["cause_bits"]),
            "inputs": [r["first_input_seq"], r["inputs"]] if r["inputs"] else [],
            "ui_ms": round(ui_total(r) / 1e6, 3), "layout_ms": round(r["ui"]["layout"] / 1e6, 3),
            "render_ms": round(r["render_ns"] / 1e6, 3),
            "gpu_ms": round(gpu_ns / 1e6, 3) if gpu_ns is not None else None, "gpu_status": gpu_status,
            "shown_ms": round((shown_ns - r["t0_ns"]) / 1e6, 3) if shown_ns is not None else None,
            "missed": r["missed_vblanks"], "shown_ns": shown_ns, "present_seq": present_seq,
            "input_to_shown_ms": r["input_to_shown_us"] / 1000 if r["input_to_shown_us"] else None,
            "jank": name_of(JANK, r["jank"]), "detectors": detectors_text(r["detectors"]),
            "damage_px": r["counts"]["damage_px"],
            "top": [entry_text(e) for e in top_entries(session, r["entries"])],
            "actions": frame_actions.get(key, []), "incidents": incident_frames.get(key, []),
        })
    for p in session.presents:
        gpu_ns, gpu_status = gpu_timing(p)
        rows.append({
            "t_ns": p["shown_ns"] or p["drawing_ns"], "kind": "present", "window": p["window"],
            "present_seq": p["present_seq"], "commit": p["commit"], "shown_ns": p["shown_ns"] or None,
            "estimated": bool(p["flags"] & PRESENT_ESTIMATED), "detector": present_detector(p),
            "gpu_ns": gpu_ns, "gpu_status": gpu_status,
            "members": [{"input_seq": seq, "arrival_ns": arrival, "input_to_shown_ns": p["shown_ns"] - arrival}
                        for seq, arrival in p["members"]],
        })
    rows.extend(dict(r, kind="action") for r in interaction_rows([session]))
    rows.extend(incidents)
    for t in session.long_tasks:
        rows.append({"t_ns": session.mono_of(t), "kind": "long_task",
                     "window": dig(t, "context.window"),
                     "frame": dig(t, "context.frame"), "duration_ms": round((dig(t, "long_task.duration") or 0) / 1e6, 1)})
    order = {"view": 0, "window": 1, "action": 2, "frame": 3, "present": 4, "incident": 5, "long_task": 6}
    rows.sort(key=lambda r: (r["t_ns"], order[r["kind"]]))
    if start_s is not None:
        rows = [r for r in rows if r["t_ns"] >= start_s * 1e9 or r["kind"] == "window" and r["t_ns"] + 10e9 > start_s * 1e9]
    if end_s is not None:
        rows = [r for r in rows if r["t_ns"] <= end_s * 1e9]
    return rows


def timeline_text(session: Session, rows) -> str:
    display = PageIndex([session]).display
    out = [f"session {session.id} {session.service} {session.version} {session.os} start {stamp(session)} UTC"]
    for r in rows:
        t = f"{r['t_ns'] / 1e9:9.3f}s" if not r.get("approximate") else f"~{r['t_ns'] / 1e9:8.3f}s"
        k = r["kind"]
        if k == "view":
            out.append(f"{t} VIEW    {display(r['page'])} ({r['view']}, {r['time_spent_ms']} ms)")
        elif k == "window":
            out.append(f"{t} WINDOW  {r['window']}: {r['frames']} frames, folded {r['profile_folded']}")
            telemetry = {key: value for key, value in r.items()
                         if key not in ("t_ns", "kind", "window", "frames", "profile_folded", "pages", "dropped")}
            telemetry.update({f"dropped.{key}": value for key, value in r.get("dropped", {}).items() if value})
            if telemetry:
                out.append(f"{'':19}" + ", ".join(f"{key} {value}" for key, value in telemetry.items()))
            for name, p in r["pages"].items():
                jank = ", ".join(f"{j} {n}" for j, n in (p["jank"] or {}).items() if n) or "none"
                out.append(f"{'':11}         {display(name)}: {p['frames']} frames, ui p95 {p['ui_p95_ms']} ms, shown p95 "
                           f"{p['shown_p95_ms']} ms, missed {p['missed_vblanks']}, jank {jank}, unchanged "
                           f"{100 * p['waste_share']:.0f}% of ops")
        elif k == "frame":
            det = f" DETECT {r['detectors']}" if r["detectors"] else ""
            inputs = f" {r['inputs'][1]} UI inputs, first #{r['inputs'][0]}" if r["inputs"] else ""
            out.append(f"{t} FRAME   {r['frame']} {display(r['page'])} causes {r['causes']}{inputs} ui "
                       f"{r['ui_ms']} (layout {r['layout_ms']}) render {r['render_ms']} gpu {gpu_text(r)} shown "
                       f"{r['shown_ms']} ms missed {r['missed']} jank {r['jank']} damage {r['damage_px']}{det}")
            out.append(f"{'':19}window {r['window']} present {r['present_seq']} shown {r['shown_ns']} ns "
                       f"input-to-shown {r['input_to_shown_ms']} ms")
            for line in r["top"]:
                out.append(f"{'':19}{line}")
            if r["actions"] or r["incidents"]:
                out.append(f"{'':19}joins: actions {r['actions']} incidents {r['incidents']}")
        elif k == "action":
            latency = (f"gesture p95 {r['gesture_p95_ms']} ms, {r['frames']} frames, {r['missed']} missed, "
                       f"{r['distance_px']} px" if r["frames"] is not None else f"latency {r['latency_ms']} ms")
            out.append(f"{t} ACTION  {r['input']} #{r['input_seq']} on {r['target']} {latency} "
                       f"-> window {r['window']} frame {r['frame']} present {r['present_seq']} "
                       f"shown {r['shown_ns']} ns ({r['record'] or 'no capture'})")
        elif k == "present":
            det = f" DETECT {r['detector']}" if r["detector"] else ""
            shown = f"shown {r['shown_ns']} ns" if r["shown_ns"] is not None else "unshown"
            out.append(f"{t} PRESENT {r['present_seq']} window {r['window']} commit {r['commit']} "
                       f"{shown}{' estimated' if r['estimated'] else ''}, {len(r['members'])} inputs{det}"
                       + (", gpu lost" if r["gpu_status"] == "lost" else ""))
        elif k == "incident":
            out.append(f"{t} INCIDENT {r['incident']} {r['detector'] or ''} {incident_context(r, display)}")
            for top in r["top"][:3]:
                out.append(f"{'':19}{entry_text(top)}")
        else:
            out.append(f"{t} LONGTASK window {r['window']} frame {r['frame']} {r['duration_ms']} ms")
    return "\n".join(out)


# --------------------------------------------------------------------------------------------------------------
# rank


RANK_KEYS = {"waste": "waste_ns", "time": "self_ns", "count": "count", "unchanged": "unchanged"}


def rank_rows(sessions, by="waste", page=None, limit=20) -> list:
    agg = aggregate_stacks(sessions, page)
    total_self = sum(a.self_ns for a in agg.values())
    total_waste = sum(a.waste_ns for a in agg.values())
    key = RANK_KEYS[by]
    ordered = sorted(agg.items(), key=lambda kv: (-getattr(kv[1], key), kv[0]))
    rows = []
    for (site, why_text, phase, op), a in ordered[:limit]:
        rows.append({
            "site": site, "why": why_text, "phase": phase, "op": op, "count": a.count, "unchanged": a.unchanged,
            "self_ns": a.self_ns, "waste_ns": a.waste_ns, "max_ns": a.max_ns,
            "time_share": round(a.self_ns / total_self, 4) if total_self else 0,
            "waste_share": round(a.waste_ns / total_waste, 4) if total_waste else 0,
            "sessions": len(a.sessions), "pages": sorted(a.pages),
        })
    return rows


def rank_text(rows, by) -> str:
    return f"ranked by {by}\n" + table(
        [(i + 1, f"{100 * r['time_share']:.1f}%", f"{100 * r['waste_share']:.1f}%", ms(r["self_ns"]),
          ms(r["waste_ns"]), ms(r["max_ns"]), r["count"], r["unchanged"], r["sessions"], r["phase"], r["op"], r["why"],
          r["site"]) for i, r in enumerate(rows)],
        ("#", "time%", "waste%", "self ms", "waste ms", "worst ms", "count", "unch", "sess", "phase", "op", "why",
         "site"),
    )


# --------------------------------------------------------------------------------------------------------------
# interaction: input -> frames -> present (ADR-0051 s8)


def interaction_rows(sessions) -> list:
    rows = []
    for session in sessions:
        for a in session.actions:
            r = action_frame(session, a)
            present_seq, p, arrival = action_present(session, a)
            kind = action_kind(a)
            mono = dig(a, "context.mono_ns")
            start = arrival if arrival is not None else mono
            shown = (p["shown_ns"] or None) if p else dig(a, "context.shown_ns")
            latency = shown - arrival if shown is not None and arrival is not None else None
            exact_ms = latency / 1e6 if latency is not None else None
            reported_ms = dig(a, "context.latency_ms")
            gesture = dig(a, "context.frames") is not None
            gpu_ns, gpu_status = gpu_timing(p, r)
            row = {
                "session": session.id, "input": kind, "input_seq": dig(a, "context.input_seq"),
                "t_ns": start if start is not None else session.mono_of(a),
                "window": dig(a, "context.window"), "view": dig(a, "view.id"), "page": dig(a, "view.name"),
                "target": dig(a, "action.target.name"), "latency_ms": reported_ms if gesture or exact_ms is None else exact_ms,
                "frame": dig(a, "context.frame"), "present_seq": present_seq,
                "shown_ns": shown, "arrival_ns": arrival, "input_to_shown_ns": latency, "input_to_shown_ms": exact_ms,
                "frames": dig(a, "context.frames"), "missed": dig(a, "context.missed"),
                "distance_px": dig(a, "context.distance_px"), "gesture_p95_ms": reported_ms if gesture else None,
                "record": "frame" if r else "present" if p else None,
                "gpu_ms": round(gpu_ns / 1e6, 3) if gpu_ns is not None else None, "gpu_status": gpu_status,
            }
            if p:
                row.update({
                    "commit": p["commit"], "present_detector": present_detector(p),
                    "shown_estimated": bool(p["flags"] & PRESENT_ESTIMATED),
                    "queue_ms": round(max(0, p["drawing_ns"] - start) / 1e6, 3) if start is not None else None,
                    "ui_ms": 0.0 if p["flags"] & PRESENT_NO_UI else None, "ui_phases_ms": {},
                    "render_ms": round(max(0, p["submitted_ns"] - p["drawing_ns"]) / 1e6, 3),
                    "present_ms": round(max(0, shown - p["submitted_ns"] - gpu_ns) / 1e6, 3)
                    if shown is not None and gpu_ns is not None else None,
                    "sites": [],
                })
            if r:
                ui = ui_total(r)
                row.update({
                    "queue_ms": round(max(0, r["t0_ns"] - start) / 1e6, 3) if start is not None else None,
                    "ui_ms": round(ui / 1e6, 3),
                    "ui_phases_ms": {k: round(v / 1e6, 3) for k, v in r["ui"].items() if v and k != "shape"},
                    "frame_page": session.names.page(r["page"]), "causes": causes_text(r["cause_bits"]),
                    "detectors": detectors_text(r["detectors"]),
                    "sites": [entry_text(e) for e in top_entries(session, r["entries"], 4)],
                })
                if not p:
                    row.update(render_ms=r["render_ns"] / 1e6,
                               present_ms=round(max(0, r["shown_ns"] - ui - r["render_ns"] - gpu_ns) / 1e6, 3)
                               if r["shown_ns"] and gpu_ns is not None else None)
            rows.append(row)
    return rows


def interaction_summary(rows) -> list:
    groups = defaultdict(list)
    for r in rows:
        groups[r["input"]].append(r)
    out = []
    for kind, items in sorted(groups.items()):
        lat = [float(r["latency_ms"]) for r in items if r["latency_ms"] is not None]
        rec = [r for r in items if r["record"]]

        def mean(key, rec=rec):
            values = [r[key] for r in rec if r[key] is not None]
            return round(sum(values) / len(values), 3) if values else None
        out.append({
            "input": kind, "n": len(items), "p50_ms": percentile(lat, 0.5), "p95_ms": percentile(lat, 0.95),
            "max_ms": max(lat, default=0), "with_record": len(rec), "queue_ms": mean("queue_ms"),
            "ui_ms": mean("ui_ms"), "render_ms": mean("render_ms"), "gpu_ms": mean("gpu_ms"),
            "present_ms": mean("present_ms"),
        })
    return out


def gpu_text(row):
    return row["gpu_status"] if row["gpu_ms"] is None else row["gpu_ms"]


def interaction_text(rows, sessions) -> str:
    pages = {s.id: PageIndex([s]) for s in sessions}
    summary = interaction_summary(rows)
    head = table(
        [(s["input"], s["n"], s["p50_ms"], s["p95_ms"], s["max_ms"], s["with_record"], s["queue_ms"], s["ui_ms"],
          s["render_ms"], s["gpu_ms"], s["present_ms"]) for s in summary],
        ("input", "n", "p50 ms", "p95 ms", "max ms", "records", "queue", "ui", "render", "gpu", "present"),
    )
    lines = [head]
    for r in rows:
        display = pages[r["session"]].display
        extra = (f" gesture p95 {r['gesture_p95_ms']} ms, {r['frames']} frames, {r['missed']} missed, "
                 f"{r['distance_px']} px") if r["frames"] is not None else ""
        lines.append(f"{r['session'][:8]} {r['input']} #{r['input_seq']} {r['target']} {r['latency_ms']} ms "
                     f"page {display(r['page'])} window {r['window']} frame {r['frame']} present {r['present_seq']} "
                     f"shown {r['shown_ns']} ns{extra}")
        if r["record"]:
            phases = " ".join(f"{k} {v}" for k, v in r["ui_phases_ms"].items()) or "-"
            lines.append(f"    queue {r['queue_ms']} | ui {r['ui_ms']} ({phases}) | render {r['render_ms']} | gpu "
                         f"{gpu_text(r)} | present {r['present_ms']} | input-to-shown {r['input_to_shown_ms']} ms")
            if r.get("causes"):
                lines.append(f"    frame page {display(r['frame_page'])}, causes {r['causes']}, detectors {r['detectors'] or 'none'}")
            if r.get("present_detector"):
                lines.append(f"    present detector {r['present_detector']}")
            lines += [f"      {s}" for s in r["sites"]]
    return "\n".join(lines)


# --------------------------------------------------------------------------------------------------------------
# explain: findings and the narrative an agent reads


ROW_OPS = {"Setup", "Body", "Binding", "Effect", "LayoutRun", "Shape", "Record", "Remount", "Unmount"}
# UI work counted by the frame-end steady-redraw detector.
REDRAW_WORK = {("Layout", "LayoutRun"), ("Paint", "Record")}


def ui_redraw(record):
    return record["counts"]["layout_ran"] or record["counts"]["chunks_recorded"]


def findings(session: Session, window=None) -> list:
    """Defects found from the data alone; each names site, why, phase and op. Rules in README `explain`."""
    found, claimed = [], set()
    agg = aggregate_stacks([session], window=window)

    def add(kind, key, a, principle, detail, frames=None):
        if key in claimed:
            return
        claimed.add(key)
        site, why_text, phase, op = key
        found.append({
            "kind": kind, "site": site, "why": why_text, "phase": phase, "op": op, "count": a.count,
            "unchanged": a.unchanged, "self_ns": a.self_ns, "waste_ns": a.waste_ns, "pages": sorted(a.pages),
            "frames": frames, "principle": principle, "detail": detail,
        })

    for key, a in sorted(agg.items(), key=lambda kv: -kv[1].count):
        if key[3] == "Remount" and a.count:
            add("remount", key, a, "no remount that loses state",
                f"{a.count} remounts: an instance of the same site and key path was unmounted and mounted again")
    steady = defaultdict(Agg)
    records = [r for r in session.sorted_records() if window is None or r["t0_ns"] // 10**10 == window]
    steady_frames = defaultdict(set)
    for r in records:
        if r["cause_bits"] & STEADY_MASK or not ui_redraw(r):
            continue
        for e in r["entries"]:
            res = resolve(session, e)
            if (res["phase"], res["op"]) not in REDRAW_WORK:  # a cache-hit ask or a handler is not the redraw
                continue
            key = (res["site"], res["why"], res["phase"], res["op"])
            steady[key].add(e, session.id, session.names.page(r["page"]), r["frame"])
            steady_frames[key].add(r["frame"])
    for key, a in sorted(steady.items(), key=lambda kv: (-kv[1].self_ns, kv[0])):
        add("steady-redraw", key, agg.get(key, a), "no redraw in a steady frame",
            f"ran in {len(steady_frames[key])} frames with no input, write, scroll, animation, timer, mail or resize",
            len(steady_frames[key]))
    for key, a in sorted(agg.items(), key=lambda kv: -kv[1].waste_ns):
        site, why_text, phase, op = key
        if not why_text.startswith("Scroll(") or op not in ROW_OPS:
            continue
        # Under the scroller by codes, not by text (D392): a label holding `>` is no ancestor.
        if isinstance(why_text, Keyed) and isinstance(site, Keyed):
            scroller, path = why_text.key[1], site.key
            under = len(path) > len(scroller) and path[:len(scroller)] == scroller
        else:
            scroller = why_text[len("Scroll("):-1]
            under = site != scroller and site.startswith(scroller + ">")
        if not under or "gui::Scrollbar" in site:
            continue
        if a.count >= 64 and 2 * a.unchanged >= a.count:
            add("per-row-scroll", key, a, "no per-row work in a long list",
                f"{a.count} {op} ops on rows under the scroller on pure scroll, {pct(a.unchanged, a.count)} unchanged")
    for key, a in sorted(agg.items(), key=lambda kv: -kv[1].waste_ns):
        op = key[3]
        if op in TIMED_OPS and a.count >= 64 and 2 * a.unchanged >= a.count:
            label = {"LayoutRun": "wasted relayout", "Shape": "wasted reshape", "Record": "wasted record",
                     "Binding": "wasted binding"}.get(op, f"wasted {op}")
            add(label.replace(" ", "-"), key, a, "work in proportion to change",
                f"{label}: {pct(a.unchanged, a.count)} of {a.count} ops gave the result they replaced, "
                f"~{ms(a.waste_ns)} ms spent for nothing")
    return found


def explain_detectors(session, window):
    def in_scope(t_ns):
        return window is None or t_ns // 10**10 == window

    incidents = [r for r in incident_rows(session) if in_scope(r["t_ns"])]
    frames = [{"frame": r["frame"], "window": r["window"], "t_ns": r["t0_ns"],
               "page": session.names.page(r["page"]), "causes": causes_text(r["cause_bits"]),
               "detectors": detectors_text(r["detectors"]), "top": top_entries(session, r["entries"])}
              for r in session.sorted_records() if r["detectors"] and in_scope(r["t0_ns"])]
    presents = [{"window": p["window"], "present_seq": p["present_seq"], "shown_ns": p["shown_ns"],
                 "detector": present_detector(p)}
                for p in session.presents if present_detector(p) and in_scope(p["shown_ns"])]
    return {"incidents": incidents, "detector_frames": frames, "detector_presents": presents}


def explain_text(session: Session, at_s=None, limit=10) -> str:
    display = PageIndex([session]).display
    window = int(at_s // 10) if at_s is not None else None
    out = [f"EXPLAIN session {session.id}: {session.service} {session.version} on {session.os}, start "
           f"{stamp(session)} UTC, {session.duration_ns / 1e9:.1f} s, {session.frames} frames, "
           f"refresh {1e9 / session.interval_ns:.0f} Hz"]
    if window is not None:
        out.append(f"scope: window {window} ({window * 10}-{window * 10 + 10} s) around t={at_s:.3f} s")
    out.append("pages: " + " | ".join(map(display, session.page_names())))
    if session.problems:
        out += [f"DATA PROBLEM: {p}" for p in session.problems]

    out.append("\n== Detector incidents")
    detected = explain_detectors(session, window)
    if not any(detected.values()):
        out.append("none")
    for row in detected["incidents"]:
        out.append(f"- {row['incident']} {row['detector'] or ''} at {row['t_ns'] / 1e9:.3f} s, {incident_context(row, display)}")
        out.extend(f"    {entry_text(e)}" for e in row["top"][:3])
    for p in detected["detector_presents"][:limit]:
        out.append(f"- DETECT {p['detector']} on window {p['window']} present {p['present_seq']} "
                   f"shown {p['shown_ns']} ns")
    for r in detected["detector_frames"][:limit]:
        out.append(f"- DETECT {r['detectors']} on window {r['window']} frame {r['frame']} at {r['t_ns'] / 1e9:.3f} s, "
                   f"page {display(r['page'])}, causes {r['causes']}")
        out.extend(f"    {entry_text(e)}" for e in r["top"])

    out.append("\n== Findings (site | why | phase | op)")
    found = findings(session, window)
    if not found:
        out.append("none: no rule fired")
    for i, f in enumerate(found, 1):
        out.append(f"{i}. DEFECT {f['kind']}: {f['site']} | why {f['why']} | phase {f['phase']} | op {f['op']}")
        out.append(f"   {f['detail']}; self {ms(f['self_ns'])} ms, waste {ms(f['waste_ns'])} ms; pages "
                   f"{', '.join(map(display, f['pages']))}; breaks: {f['principle']}")

    grouped = session.names.grouped_bodies()
    if grouped:
        out.append("\n== Bodies grouped in signatures (one type and label, several call sites; label them to part them)")
        for name, kind, bodies, ats in grouped[:limit]:
            out.append(f"- {name} (kind {kind}): {bodies} bodies at {', '.join(ats[:4])}"
                       + (f" and {len(ats) - 4} more" if len(ats) > 4 else ""))

    out.append("\n== What ran, by why (the write or event at the root of each op's chain)")
    agg = aggregate_stacks([session], window=window)
    by_why = defaultdict(Agg)
    sites_by_why = defaultdict(lambda: defaultdict(int))
    for (site, why_text, phase, op), a in agg.items():
        by_why[why_text].count += a.count
        by_why[why_text].unchanged += a.unchanged
        by_why[why_text].self_ns += a.self_ns
        by_why[why_text].waste_ns += a.waste_ns
        last = Keyed(f"{site.split('>')[-1]}.{op}", (key_of(site)[-1:], op))
        sites_by_why[why_text][last] += a.self_ns
    total = sum(a.self_ns for a in by_why.values())
    rows = []
    for why_text, a in sorted(by_why.items(), key=lambda kv: -kv[1].self_ns)[:limit]:
        top = sorted(sites_by_why[why_text].items(), key=lambda kv: -kv[1])[:3]
        rows.append((why_text, ms(a.self_ns), pct(a.self_ns, total), a.count, pct(a.unchanged, a.count),
                     ", ".join(f"{k} {ms(v)}" for k, v in top)))
    out.append(table(rows, ("why", "self ms", "time%", "ops", "unchanged", "top site.op (ms)")))

    out.append("\n== Did it change anything")
    records = [r for r in session.sorted_records() if window is None or r["t0_ns"] // 10**10 == window]
    proven = [r for r in records if r["counts"]["damage_px"] == 0 and ui_redraw(r)]
    ops = sum(a.count for a in agg.values())
    unchanged = sum(a.unchanged for a in agg.values())
    out.append(f"{unchanged} of {ops} ops ({pct(unchanged, ops)}) gave the result they replaced; estimated waste "
               f"{ms(sum(a.waste_ns for a in agg.values()))} ms of {ms(total)} ms self time.")
    out.append(f"{len(proven)} of {len(records)} sent frame records did work with zero damage (wasted, proven)"
               + (f": frames {', '.join(str(r['frame']) for r in proven[:8])}" if proven else "."))

    out.append("\n== Top waste with component paths")
    rows = rank_rows([session], "waste", limit=limit) if window is None else [
        {"site": k[0], "why": k[1], "phase": k[2], "op": k[3], "waste_ns": a.waste_ns, "self_ns": a.self_ns,
         "count": a.count, "unchanged": a.unchanged}
        for k, a in sorted(agg.items(), key=lambda kv: -kv[1].waste_ns)[:limit]]
    out.append(table([(ms(r["waste_ns"]), ms(r["self_ns"]), r["count"], r["unchanged"], r["phase"], r["op"],
                       r["why"], r["site"]) for r in rows if r["waste_ns"]],
                     ("waste ms", "self ms", "count", "unch", "phase", "op", "why", "site")))

    out.append("\n== Pages (window summaries)")
    for w in session.windows:
        if window is not None and int(dig(w, "window_index", -1)) != window:
            continue
        for name, p in (dig(w, "pages") or {}).items():
            jank = ", ".join(f"{j} {n}" for j, n in (p.get("jank") or {}).items() if n) or "none"
            out.append(f"window {dig(w, 'window_index')} {display(name)}: {p.get('frames')} frames, ui p95 "
                       f"{(dig(p, 'phases_us.ui.p95') or 0) / 1e3:.2f} ms, gpu p95 "
                       f"{(dig(p, 'phases_us.gpu.p95') or 0) / 1e3:.2f} ms, shown p95 "
                       f"{(dig(p, 'phases_us.shown.p95') or 0) / 1e3:.2f} ms, missed {p.get('missed_vblanks')}, "
                       f"jank {jank}")
    return "\n".join(out)


# --------------------------------------------------------------------------------------------------------------
# Samples: stacks for the exporters. A stack is why -> phase -> site segments -> op (ADR-0051 s6).

# Sample columns: every one adds up across samples, which is what pprof and speedscope do with them. The worst
# single op (`max`) does not add up: it travels as the pprof label `worst_ns` and in trace args and text reports.
SAMPLE_TYPES = (("ops", "count"), ("self", "nanoseconds"), ("waste", "count"), ("waste_time", "nanoseconds"))
TYPE_ALIASES = {"count": "ops", "ops": "ops", "time": "self", "self": "self", "waste": "waste",
                "waste_time": "waste_time"}
WORST_LABEL = "worst_ns"


def stack_names(session, s, exact=False) -> tuple:
    r = resolve(session, s, exact)
    return (r["why"], f"phase:{r['phase']}", *session.names.path(s["site"]), f"op:{r['op']}")


def values_of(s) -> dict:
    return {"ops": s["count"], "self": s["self_ns"], "waste": s["unchanged"], "waste_time": waste_ns(s),
            "max": s["max_ns"]}


def samples_from_profiles(sessions, page=None, window=None) -> list:
    pages = select_pages(sessions, page)
    out = []
    for session in sessions:
        for s in session.stacks:
            if not in_window(session, s, window):
                continue
            name = session.names.page(s["page"])
            if pages is not None and name not in pages:
                continue
            out.append((stack_names(session, s), values_of(s), {"page": name}))
    return out


def samples_from_records(session, records, interaction=None, page=None) -> list:
    pages = select_pages([session], page)
    out = []
    for r in records:
        name = session.names.page(r["page"])
        if pages is not None and name not in pages:
            continue
        labels = {"page": name, "frame": r["frame"]}
        if interaction:
            labels["interaction"] = interaction
        for e in r["entries"]:
            out.append((stack_names(session, e), values_of(e), labels))
    return out


def interaction_records(session, selector: str):
    """Records for one input (`123` = input_seq) or every input of a kind (`click`), with a label per input."""
    picked = []
    for a in session.actions:
        seq = dig(a, "context.input_seq")
        if seq is None:
            continue
        if selector.isdigit() and int(selector) != int(seq):
            continue
        if not selector.isdigit() and action_kind(a) != selector:
            continue
        record = action_frame(session, a)
        picked.append((f"{action_kind(a)}#{seq}", [record] if record else []))
    return picked


def merge_samples(samples) -> list:
    merged = {}
    for names, values, labels in samples:
        key = (names, tuple(sorted(labels.items())))
        if key in merged:
            cur = merged[key][1]
            for k, v in values.items():
                cur[k] = max(cur[k], v) if k == "max" else cur[k] + v
        else:
            merged[key] = (names, dict(values), dict(labels))
    return list(merged.values())


def totals(samples) -> dict:
    out = defaultdict(int)
    for _, values, _ in samples:
        for k, v in values.items():
            if k != "max":
                out[k] += v
    return dict(out)


# --------------------------------------------------------------------------------------------------------------
# pprof profile.proto, written and read by hand (github.com/google/pprof/proto/profile.proto).


class Proto:
    def __init__(self):
        self.buf = bytearray()

    def key(self, field, wire):
        put_varint(self.buf, field << 3 | wire)

    def int(self, field, value):
        self.key(field, 0)
        put_varint(self.buf, value & 0xFFFFFFFFFFFFFFFF)

    def bytes(self, field, data):
        self.key(field, 2)
        put_varint(self.buf, len(data))
        self.buf += data

    def packed(self, field, values):
        inner = bytearray()
        for v in values:
            put_varint(inner, v & 0xFFFFFFFFFFFFFFFF)
        self.bytes(field, inner)


def to_pprof(samples, time_nanos=0, duration_nanos=0, comments=(), default="self") -> bytes:
    strings, index = [""], {"": 0}

    def s(text):
        text = str(text)
        if text not in index:
            index[text] = len(strings)
            strings.append(text)
        return index[text]

    p = Proto()
    for name, unit in SAMPLE_TYPES:
        vt = Proto()
        vt.int(1, s(name))
        vt.int(2, s(unit))
        p.bytes(1, vt.buf)
    functions = {}
    for names, values, labels in samples:
        locations = []
        for name in reversed(names):
            if name not in functions:
                functions[name] = len(functions) + 1
            locations.append(functions[name])
        sample = Proto()
        sample.packed(1, locations)
        sample.packed(2, [round(values.get(name, 0)) for name, _ in SAMPLE_TYPES])
        numeric = {WORST_LABEL: values["max"]} if "max" in values else {}
        for key, value in [*labels.items(), *numeric.items()]:
            label = Proto()
            label.int(1, s(key))
            if isinstance(value, int):
                label.int(3, value)
                if key == WORST_LABEL:
                    label.int(4, s("nanoseconds"))
            else:
                label.int(2, s(value))
            sample.bytes(3, label.buf)
        p.bytes(2, sample.buf)
    mapping = Proto()
    mapping.int(1, 1)
    mapping.int(5, s("field"))
    mapping.int(7, 1)  # has_functions
    p.bytes(3, mapping.buf)
    for name, fid in functions.items():
        loc, line = Proto(), Proto()
        loc.int(1, fid)
        loc.int(2, 1)
        line.int(1, fid)
        loc.bytes(4, line.buf)
        p.bytes(4, loc.buf)
        fn = Proto()
        fn.int(1, fid)
        fn.int(2, s(name))
        fn.int(3, s(name))
        fn.int(4, s("field"))
        p.bytes(5, fn.buf)
    period = Proto()
    period.int(1, s("ops"))
    period.int(2, s("count"))
    p.bytes(11, period.buf)
    p.int(12, 1)
    p.int(9, time_nanos)
    p.int(10, duration_nanos)
    comment_ids = [s(c) for c in comments]
    default_id = s(default)
    for c in comment_ids:
        p.int(13, c)
    p.int(14, default_id)
    for text in strings:
        p.bytes(6, text.encode())
    return gzip.compress(bytes(p.buf), mtime=0)


def pb_fields(buf):
    pos = 0
    while pos < len(buf):
        key, pos = get_varint(buf, pos)
        field, wire = key >> 3, key & 7
        if wire == 0:
            value, pos = get_varint(buf, pos)
        elif wire == 2:
            n, pos = get_varint(buf, pos)
            value, pos = bytes(buf[pos:pos + n]), pos + n
        elif wire == 1:
            value, pos = buf[pos:pos + 8], pos + 8
        elif wire == 5:
            value, pos = buf[pos:pos + 4], pos + 4
        else:
            raise FormatError(f"wire type {wire}")
        yield field, wire, value


def signed(value):
    return value - (1 << 64) if value >= 1 << 63 else value


def ints(wire, value):
    if wire == 0:
        return [signed(value)]
    out, pos = [], 0
    while pos < len(value):
        v, pos = get_varint(value, pos)
        out.append(signed(v))
    return out


def from_pprof(data: bytes) -> dict:
    raw = gzip.decompress(data) if data[:2] == b"\x1f\x8b" else data
    strings, types, samples_raw, locations, functions = [], [], [], {}, {}
    for field, wire, value in pb_fields(raw):
        if field == 6:
            strings.append(value.decode())
        elif field == 1:
            vt = {f: v for f, _, v in pb_fields(value)}
            types.append((vt.get(1, 0), vt.get(2, 0)))
        elif field == 2:
            samples_raw.append(value)
        elif field == 4:
            loc = {"lines": []}
            for f, w, v in pb_fields(value):
                if f == 1:
                    loc["id"] = v
                elif f == 4:
                    loc["lines"].append({ff: vv for ff, _, vv in pb_fields(v)}.get(1, 0))
            locations[loc["id"]] = loc
        elif field == 5:
            fn = {f: v for f, _, v in pb_fields(value)}
            functions[fn[1]] = fn.get(2, 0)
    samples = []
    for value in samples_raw:
        locs, vals, labels = [], [], {}
        for f, w, v in pb_fields(value):
            if f == 1:
                locs += ints(w, v)
            elif f == 2:
                vals += ints(w, v)
            elif f == 3:
                lb = {ff: vv for ff, _, vv in pb_fields(v)}
                labels[strings[lb.get(1, 0)]] = strings[lb[2]] if lb.get(2) else lb.get(3, 0)
        names = tuple(strings[functions[fid]] for loc in reversed(locs) for fid in locations[loc]["lines"])
        values = dict(zip((strings[t] for t, _ in types), vals))
        if WORST_LABEL in labels:
            values["max"] = labels.pop(WORST_LABEL)
        samples.append((names, values, labels))
    return {"types": [(strings[t], strings[u]) for t, u in types], "samples": samples}


# --------------------------------------------------------------------------------------------------------------
# speedscope and Chrome trace events


def to_speedscope(profiles, kind="self", name="field") -> dict:
    kind = TYPE_ALIASES[kind]
    unit = dict(SAMPLE_TYPES)[kind]
    frames, index = [], {}
    doc = {
        "$schema": "https://www.speedscope.app/file-format-schema.json", "shared": {"frames": frames},
        "profiles": [], "name": name, "activeProfileIndex": 0, "exporter": "tools/field.py (ADR-0051)",
    }
    for title, samples in profiles:
        stacks, weights = [], []
        for names, values, _ in samples:
            weight = values.get(kind, 0)
            if weight <= 0:
                continue
            stack = []
            for n in names:
                if n not in index:
                    index[n] = len(frames)
                    frames.append({"name": n})
                stack.append(index[n])
            stacks.append(stack)
            weights.append(weight)
        doc["profiles"].append({
            "type": "sampled", "name": title, "unit": "nanoseconds" if unit == "nanoseconds" else "none",
            "startValue": 0, "endValue": sum(weights), "samples": stacks, "weights": weights,
        })
    return doc


# UI track boxes in order: (label, ui field). Only the disjoint outer phases (UI_WORK) and the forgiven wait follow
# one another; effects, bindings and shape run nested inside them (D389) and take no time of their own on the track:
# their ops are drawn inside the outer phase that ran them (review F2).
BOXES = (
    ("input", "input"), ("timers and mail", "timers_mail"), ("build", "build"), ("layout", "layout"),
    ("paint", "paint"), ("commit", "commit"), ("forgiven wait", "forgiven"),
)
assert tuple(f for _, f in BOXES if f != "forgiven") == UI_WORK
PHASE_BOX = {"Input": "input", "Build": "build", "Layout": "layout", "Paint": "paint", "Commit": "commit"}
# An effect runs inside the outer phase that flushed it, which its entry does not name: the trace places it in the
# first of these with time (a resolve's build, else the input or the delivery that wrote its source).
EFFECT_BOXES = ("build", "input", "timers_mail")


def entry_box(res, ui=None) -> str:
    """The outer phase box an op is drawn in: a binding or a shape in its phase's, a timer run or mail answer in
    timers and mail, an effect per EFFECT_BOXES; render-thread phases on the render track."""
    if res["op"] in ("TimerRun", "MailAnswer"):
        return "timers_mail"
    if res["phase"] == "Effects":
        return next((b for b in EFFECT_BOXES if ui and ui.get(b)), EFFECT_BOXES[0])
    return PHASE_BOX.get(res["phase"], "render")


def to_trace(session: Session, records, actions=(), incidents=(), pid=1) -> dict:
    events = [
        {"ph": "M", "pid": pid, "name": "process_name",
         "args": {"name": f"{session.service} {session.version} {session.id[:8]}"}},
        {"ph": "M", "pid": pid, "tid": 1, "name": "thread_name", "args": {"name": "UI"}},
        {"ph": "M", "pid": pid, "tid": 2, "name": "thread_name", "args": {"name": "render"}},
        {"ph": "M", "pid": pid, "tid": 3, "name": "thread_name", "args": {"name": "GPU"}},
    ]
    for r in records:
        t0 = r["t0_ns"] / 1000
        ui = ui_total(r) + r["ui"]["forgiven"]
        events.append({"ph": "X", "pid": pid, "tid": 1, "name": f"frame {r['frame']}", "ts": t0, "dur": ui / 1000,
                       "args": {"page": session.names.page(r["page"]), "causes": causes_text(r["cause_bits"]),
                                "detectors": detectors_text(r["detectors"]),
                                "jank": name_of(JANK, r["jank"]), "missed": r["missed_vblanks"],
                                "nested_us": {f: r["ui"][f] / 1000 for f in ("effects", "bindings", "shape")}}})
        by_box = defaultdict(list)
        for e in r["entries"]:
            res = resolve(session, e)
            by_box[entry_box(res, r["ui"])].append((res, e))
        cursor = t0
        for label, field in BOXES:
            dur = r["ui"][field] / 1000
            if not dur:
                continue
            events.append({"ph": "X", "pid": pid, "tid": 1, "name": label, "ts": cursor, "dur": dur})
            parts = by_box.get(field, [])
            total = sum(e["self_ns"] for _, e in parts) / 1000
            scale = min(1.0, dur / total) if total else 1.0
            inner = cursor
            for res, e in parts:  # first-touch order, durations from self time: synthetic placement
                if not e["self_ns"]:
                    continue
                d = e["self_ns"] / 1000 * scale
                events.append({"ph": "X", "pid": pid, "tid": 1, "name": f"{res['site'].split('>')[-1]}.{res['op']}",
                               "ts": inner, "dur": d, "args": {
                                   "site": res["site"], "why": res["why"], "op": res["op"], "count": e["count"],
                                   "unchanged": e["unchanged"], "self_ns": e["self_ns"], "worst_ns": e["max_ns"],
                                   "synthetic": True}})
                inner += d
            cursor += dur
        render_start = t0 + ui / 1000
        events.append({"ph": "X", "pid": pid, "tid": 2, "name": "render", "ts": render_start,
                       "dur": r["render_ns"] / 1000, "args": {"commit": r["commit"]}})
        inner = render_start
        for res, e in by_box.get("render", []):
            if e["self_ns"]:
                events.append({"ph": "X", "pid": pid, "tid": 2, "name": f"{res['op']}", "ts": inner,
                               "dur": e["self_ns"] / 1000, "args": {"site": res["site"], "synthetic": True}})
                inner += e["self_ns"] / 1000
        events.append({"ph": "X", "pid": pid, "tid": 3, "name": "gpu", "ts": render_start + r["render_ns"] / 1000,
                       "dur": r["gpu_ns"] / 1000, "args": {"commit": r["commit"]}})
        events.append({"ph": "i", "s": "t", "pid": pid, "tid": 2, "name": "shown", "ts": t0 + r["shown_ns"] / 1000,
                       "args": {"frame": r["frame"], "missed": r["missed_vblanks"]}})
    for a in actions:
        events.append({"ph": "i", "s": "t", "pid": pid, "tid": 1,
                       "name": f"input {action_kind(a)} #{dig(a, 'context.input_seq')}",
                       "ts": int(dig(a, "context.mono_ns") or 0) / 1000,
                       "args": {"target": dig(a, "action.target.name"), "latency_ms": dig(a, "context.latency_ms")}})
    for log in incidents:
        events.append({"ph": "i", "s": "p", "pid": pid, "tid": 1,
                       "name": f"incident {dig(log, 'incident.kind')} {dig(log, 'incident.detector') or ''}".strip(),
                       "ts": int(dig(log, "t0_ns") or 0) / 1000, "args": {"frame": dig(log, "frame")}})
    return {"traceEvents": events, "displayTimeUnit": "ms",
            "otherData": {"session": session.id, "service": session.service, "version": session.version,
                          "note": "per-site boxes are placed in first-touch order with self time (synthetic)"}}


# --------------------------------------------------------------------------------------------------------------
# diff


def scaled(samples, factor) -> list:
    return [(n, {k: (v if k == "max" else v * factor) for k, v in vals.items()}, l) for n, vals, l in samples]


def frames_in(sessions) -> int:
    return sum(s.frames for s in sessions)


def diff_samples(a_sessions, b_sessions, per_kframes=False):
    a = merge_samples([(n, v, {}) for n, v, _ in samples_from_profiles(a_sessions)])
    b = merge_samples([(n, v, {}) for n, v, _ in samples_from_profiles(b_sessions)])
    if per_kframes:
        a = scaled(a, 1000 / max(1, frames_in(a_sessions)))
        b = scaled(b, 1000 / max(1, frames_in(b_sessions)))
    return a, b


def movers(a, b, limit=15) -> list:
    keys = defaultdict(lambda: [dict.fromkeys(("ops", "self", "waste", "waste_time", "max"), 0) for _ in range(2)])
    for side, samples in ((0, a), (1, b)):
        for names, values, _ in samples:
            for k, v in values.items():
                side_values = keys[names][side]
                side_values[k] = max(side_values[k], v) if k == "max" else side_values[k] + v
    rows = []
    for names, (va, vb) in keys.items():
        rows.append({
            "stack": names, "site": ">".join(names[2:-1]), "why": names[0], "phase": names[1][6:], "op": names[-1][3:],
            "self_a": va["self"], "self_b": vb["self"], "d_self": vb["self"] - va["self"],
            "ops_a": va["ops"], "ops_b": vb["ops"], "d_waste_time": vb["waste_time"] - va["waste_time"],
            "worst_a": va["max"], "worst_b": vb["max"],
        })
    rows.sort(key=lambda r: (-abs(r["d_self"]), r["stack"]))
    return rows[:limit]


def to_pprof_diff(a, b, **kw) -> bytes:
    """One profile: B's samples plus A's negated and labelled `pprof::base` (what `-diff_base` builds)."""
    neg = [(n, {k: v if k == "max" else -v for k, v in vals.items()}, dict(l, **{"pprof::base": "true"}))
           for n, vals, l in a]
    return to_pprof(list(b) + neg, **kw)


def movers_text(rows, a_label, b_label, unit="") -> str:
    return f"top movers by self time{unit}: A = {a_label}, B = {b_label}\n" + table(
        [(f"{r['d_self'] / 1e6:+.2f}", ms(r["self_a"]), ms(r["self_b"]), num(r["ops_a"]), num(r["ops_b"]),
          f"{r['d_waste_time'] / 1e6:+.2f}", ms(r["worst_a"]), ms(r["worst_b"]), r["phase"], r["op"], r["why"],
          r["site"]) for r in rows],
        ("d self ms", "A ms", "B ms", "A ops", "B ops", "d waste ms", "A worst ms", "B worst ms", "phase", "op", "why",
         "site"),
    )


def num(value) -> str:
    return str(value) if isinstance(value, int) else f"{value:.1f}"
