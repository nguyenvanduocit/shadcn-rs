"""FIELD-ACCEPT oracle. Inputs are the four seeded edits and the intake capture."""
import base64
from collections import defaultdict
import gzip
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import zlib


FIELD = Path(__file__).resolve().parents[4] / "tools" / "field.py"

# Page, expected detector, site, cause, phase, operation.
SEEDS = (
    ("Scroll", "scroll-row-work", "app>content>Results>ResultRow", "Scroll(app>content>Results)", "Layout", "Shape"),
    ("Steady", "steady-redraw", "app>content>SteadyIndicator", "Unknown", "Paint", "Record"),
    ("Remount", "remount", "app>each>each>Details", "Signal(details.key)", "Build", "Remount"),
    ("Progress", "waste", "app>content>ProgressLayout", "Signal(progress)", "Layout", "LayoutRun"),
)


def take(stream, n):
    assert n <= len(stream.getbuffer()) - stream.tell(), "truncated data"
    return stream.read(n)


def uint(stream, width=8):
    """A ULEB128 in its one canonical form: a padded one (a last byte of 0 after the first) is an encoder fault."""
    value = 0
    for shift in range(0, width * 8, 7):
        byte = take(stream, 1)[0]
        value |= (byte & 127) << shift
        if byte < 128:
            assert byte != 0 or shift == 0, "non-canonical varint"
            assert value < 1 << (width * 8), "varint overflow"
            return value
    raise AssertionError("varint overflow")


FRAME_WIDTHS = (
    (1, 1, 2, 2, 2, 8, 8, 8, 4, 4)  # frame identity
    + (4,) * 14 + (2, 1) + (1,) * 5  # UI times, joined fields, reserved
    + (4,) * 40                      # counts, detectors, reserved
    + (4, 2, 2) * 8 + (4,) * 14     # top writes and pad
    + (1, 1, 2, 4)                  # attribution block header
)
PRESENT_WIDTHS = (1, 1, 2, 4) + (8,) * 6 + (4, 4)


def signed_delta(stream, width):
    magnitude, negative = divmod(uint(stream, width), 2)
    return -magnitude - 1 if negative else magnitude


def unpack_columns(stream, widths, count, frame=False):
    assert count * len(widths) <= len(stream.getbuffer()) - stream.tell(), "truncated columns"
    rows = [bytearray(sum(widths)) for _ in range(count)]
    offset = 0
    for width in widths:
        previous = step = 0
        modulus = 256 ** width
        for row in rows:
            change = signed_delta(stream, width)
            if frame and offset == 24:
                step = (step + change) % modulus
                change = step
            previous = (previous + change + (frame and offset == 8)) % modulus
            value = previous
            if not frame and 24 <= offset <= 48:
                value = (value + int.from_bytes(row[16:24], "little")) % modulus
            row[offset:offset + width] = value.to_bytes(width, "little")
        offset += width
    return rows


def decode_records(data):
    """Reconstruct records from the wire independently of the investigator."""
    stream = BytesIO(data)
    assert take(stream, 1) == b"\x03", "unsupported frames blob"
    frames = unpack_columns(stream, FRAME_WIDTHS, uint(stream), frame=True)
    assert all(row[0] == row[384] == 1 for row in frames), "unsupported record version"
    counts = [int.from_bytes(row[386:388], "little") for row in frames]
    assert all(n <= 256 for n in counts), "too many attribution entries"
    flags = take(stream, sum(counts))
    groups, previous = [], []
    cursor = iter(flags)
    for row, count in zip(frames, counts):
        group = []
        for slot in range(count):
            flag = next(cursor)
            assert flag in (0, 1) and (not flag or slot < len(previous)), "invalid same-key flag"
            base = previous[slot][0] if flag else bytes(28)
            key = base[:12] if flag else b"".join(
                uint(stream, width).to_bytes(width, "little") for width in (4, 4, 1, 1, 2))
            group.append((bytearray(key + bytes(16)), base))
        groups.append(group)
        previous = group
    for offset in range(12, 28, 4):
        for group in groups:
            for entry, base in group:
                value = (int.from_bytes(base[offset:offset + 4], "little") + signed_delta(stream, 4)) % 2**32
                entry[offset:offset + 4] = value.to_bytes(4, "little")
    for row, group in zip(frames, groups):
        row.extend(b"".join(entry for entry, _ in group))
    window = int.from_bytes(take(stream, 2), "little")
    presents = unpack_columns(stream, PRESENT_WIDTHS, uint(stream))
    assert len(presents) <= len(data) - stream.tell(), "truncated member counts"
    counts = [uint(stream) for _ in presents]
    total = sum(counts)
    assert total * 2 <= len(data) - stream.tell(), "truncated members"
    member_columns = []
    for width in (4, 8):
        previous = 0
        values = []
        for _ in range(total):
            previous = (previous + signed_delta(stream, width)) % 256**width
            values.append(previous)
        member_columns.append(values)
    assert not stream.read(1), "trailing bytes in frames blob"
    members = iter(zip(*member_columns))
    return frames, [(header, [next(members) for _ in range(n)]) for header, n in zip(presents, counts)], window


def frame_rows(data):
    frames, _, _ = decode_records(data)
    return [tuple(int.from_bytes(row[at:at + width], "little")
                  for at, width in ((4, 2), (2, 2), (8, 8), (256, 4))) for row in frames]


def captured_frames(cache, session):
    """Read frame identities and detector words directly from the intake capture."""
    batches = sorted(cache.glob("*.deflate"))
    if batches:
        logs = (row for batch in batches for row in json.loads(zlib.decompress(batch.read_bytes())))
    else:
        logs = (json.loads(line)["attributes"]["attributes"] for pull in cache.glob("*logs*.jsonl")
                for line in pull.read_text().splitlines())
    pages = {}
    records = set()
    for log in logs:
        if log.get("session_id") != session:
            continue
        pages.update((row[0], row[1]) for row in log.get("names", {}).get("pages", []))
        if log["kind"] != "frames":
            continue
        records.update(frame_rows(zlib.decompress(base64.b85decode(log["blob"]))))
    return [(pages.get(page), window, frame, bits) for page, window, frame, bits in records]


def protobuf(data):
    """Read the varint and byte fields used by the investigator's pprof export."""
    stream = BytesIO(data)
    fields = defaultdict(list)
    while stream.tell() < len(data):
        number, wire = divmod(uint(stream), 8)
        assert wire in (0, 2), "unsupported pprof wire type"
        fields[number].append(uint(stream) if wire == 0 else take(stream, uint(stream)))
    return fields


def packed_uints(data):
    stream = BytesIO(data)
    while stream.tell() < len(data):
        yield uint(stream)


def flame_samples(data):
    """Read the stack, self time and frame label used by this referee."""
    profile = protobuf(gzip.decompress(data))
    strings = [s.decode() for s in profile[6]]
    self_column = [strings[protobuf(t)[1][0]] for t in profile[1]].index("self")
    functions = {}
    for item in profile[5]:
        fn = protobuf(item)
        functions[fn[1][0]] = strings[fn[2][0]]
    locations = {}
    for item in profile[4]:
        loc = protobuf(item)
        locations[loc[1][0]] = [functions[protobuf(line)[1][0]] for line in loc[4]]
    for item in profile[2]:
        sample = protobuf(item)
        stack = [name for loc in reversed(list(packed_uints(sample[1][0]))) for name in locations[loc]]
        cost = list(packed_uints(sample[2][0]))[self_column]
        labels = [protobuf(label) for label in sample[3]]
        frame = next(label[3][0] for label in labels if strings[label[1][0]] == "frame")
        yield stack, cost, frame


def require_detector_frames(page, expected, actual):
    assert expected and actual == expected, ("detector frames", page, sorted(actual ^ expected))


def verify(cache, session, output, broken=False):
    def field(*args):
        return subprocess.check_output([sys.executable, FIELD, *args, "--data", cache], text=True)

    report = json.loads(field("explain", session, "--json"))
    assert not report["problems"], report["problems"]
    if broken:
        flagged = next(f for f in report["detector_frames"]
                       if f["page"] == "Scroll" and "scroll-row-work" in f["detectors"].split(","))
        flagged["frame"] -= 1
    records = captured_frames(cache, session)
    bits = {"scroll-row-work": 2, "steady-redraw": 1, "remount": 4, "waste": 32}
    for page, detector, site, why, phase, op in SEEDS:
        frames = [f for f in report["detector_frames"]
                  if f["page"] == page and detector in f["detectors"].split(",")]
        expected = {(w, f) for p, w, f, flags in records if p == page and flags & bits[detector]}
        actual = {(f["window"], f["frame"]) for f in frames}
        require_detector_frames(page, expected, actual)
        rows = [e for f in frames for e in f["top"]]
        rows.extend(e for e in report["findings"] if page in e["pages"])
        assert any((e["site"], e["why"], e["phase"], e["op"]) == (site, why, phase, op)
                   for e in rows), (site, why, phase, op)
        prefix = output / page
        field("flame", session, "--page", page, "--frames", "--format", "pprof", "--out", prefix)
        frame = min(f for _, f in expected)
        phase_ns = site_ns = 0
        for stack, cost, sample_frame in flame_samples(prefix.with_suffix(".pb.gz").read_bytes()):
            if sample_frame != frame or stack[1] != f"phase:{phase}":
                continue
            if page != "Remount" and stack[0] != why:
                continue
            phase_ns += cost
            path = ">".join(stack[2:-1])
            if path == site or path.startswith(site + ">"):
                site_ns += cost
        assert phase_ns and 2 * site_ns >= phase_ns, (page, site_ns, phase_ns)
        print(f"{detector} f{frame} {site} {why} {phase}.{op} {site_ns}/{phase_ns} ns")


def selftest_v3():
    def specimen(frame, base=0):
        # One frame, with window 7, page 8 and scroll-row-work; all other fields zero
        # except the two record versions and the biased frame delta.
        columns = bytearray(113)
        for column, value in ((0, 1), (2, 7), (3, 8), (5, frame - base - 1), (69, 2), (109, 1)):
            columns[column] = 2 * value
        return b"\x03\x01" + columns + bytes(3)

    first, second = 19, 31
    expected = [(8, 7, first, 2), (8, 7, second, 2)]
    good = frame_rows(specimen(first)) + frame_rows(specimen(second))
    broken = frame_rows(specimen(first)) + frame_rows(specimen(second, base=first))
    assert good == expected, good
    assert broken[-1] == (8, 7, second - first, 2), broken
    try:
        require_detector_frames("Scroll", {(7, first), (7, second)}, {(w, f) for _, w, f, _ in broken})
    except AssertionError as error:
        assert "detector frames" in str(error), error
    else:
        raise AssertionError("referee accepted a blob encoded with a carried base")
    print("v3 referee decodes each blob from zero and detects a carried frame base")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        selftest_v3()
    elif sys.argv[1:] == ["--decode-blobs"]:
        answer = []
        for text in json.load(sys.stdin):
            frames, presents, window = decode_records(zlib.decompress(base64.b85decode(text)))
            answer.append([[row.hex() for row in frames], [[h.hex(), members] for h, members in presents], window])
        json.dump(answer, sys.stdout)
    else:
        verify(Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]), "--broken" in sys.argv[4:])
