"""FIELD-ACCEPT oracle. Inputs are the four seeded edits and the intake capture."""
import base64
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import struct
import subprocess
import sys
from unittest.mock import patch
import zlib


FIELD = Path(__file__).resolve().parents[4] / "tools" / "field.py"
sys.path.insert(0, str(FIELD.parent))
from field_profile import from_pprof

# Page, expected detector, site, cause, phase, operation.
SEEDS = (
    ("Scroll", "scroll-row-work", "app>content>Results>ResultRow", "Scroll(app>content>Results)", "Layout", "Shape"),
    ("Steady", "steady-redraw", "app>content>SteadyIndicator", "Unknown", "Paint", "Record"),
    ("Remount", "remount", "app>each>each>Details", "Signal(details.key)", "Build", "Remount"),
    ("Progress", "waste", "app>content>ProgressLayout", "Signal(progress)", "Layout", "LayoutRun"),
)


def captured_frames(cache, session):
    """Read only the identities and detector words from ADR-0051 §4.1 and §4.2."""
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
        pages.update(log.get("names", {}).get("pages", []))
        if log["kind"] != "frames":
            continue
        data = zlib.decompress(base64.b64decode(log["blob"], validate=True))
        assert data[0] == 2, "unsupported frames blob"
        count = 0
        for pos in range(1, 11):
            byte = data[pos]
            count |= (byte & 127) << (7 * (pos - 1))
            if byte < 128:
                break
        else:
            raise AssertionError("invalid frame count")
        pos += 1
        for _ in range(count):
            assert data[pos] == 1, "unsupported frame record"
            window, page = struct.unpack_from("<HH", data, pos + 2)
            frame, = struct.unpack_from("<Q", data, pos + 8)
            bits, = struct.unpack_from("<I", data, pos + 256)
            records.add((page, window, frame, bits))
            pos += 384
            assert data[pos] == 1, "unsupported attribution block"
            entries, = struct.unpack_from("<H", data, pos + 2)
            pos += 8 + entries * 28
            assert pos <= len(data), "truncated attribution block"
    return [(pages.get(page), window, frame, bits) for page, window, frame, bits in records]


def shifted_explain(*args):
    """Run the real CLI with a defect in its detector-to-frame mapping."""
    import field as cli

    explain = cli.fp.explain_detectors

    def misplaced(session, window):
        report = explain(session, window)
        flagged = next(f for f in report["detector_frames"]
                       if f["page"] == "Scroll" and "scroll-row-work" in f["detectors"].split(","))
        flagged["frame"] -= 1
        return report

    result = StringIO()
    with patch.object(cli.fp, "explain_detectors", misplaced), redirect_stdout(result):
        cli.main(args)
    return result.getvalue()


def verify(cache, session, output, broken=False):
    def field(*args):
        if broken and args[0] == "explain":
            return shifted_explain(*args, "--data", str(cache))
        return subprocess.check_output([sys.executable, FIELD, *args, "--data", cache], text=True)

    report = json.loads(field("explain", session, "--json"))
    assert not report["problems"], report["problems"]
    records = captured_frames(cache, session)
    bits = {"scroll-row-work": 2, "steady-redraw": 1, "remount": 4, "waste": 32}
    for page, detector, site, why, phase, op in SEEDS:
        frames = [f for f in report["detector_frames"]
                  if f["page"] == page and detector in f["detectors"].split(",")]
        expected = {(w, f) for p, w, f, flags in records if p == page and flags & bits[detector]}
        actual = {(f["window"], f["frame"]) for f in frames}
        assert expected and actual == expected, ("detector frames", page, sorted(actual ^ expected))
        rows = [e for f in frames for e in f["top"]]
        rows.extend(e for e in report["findings"] if page in e["pages"])
        assert any((e["site"], e["why"], e["phase"], e["op"]) == (site, why, phase, op)
                   for e in rows), (site, why, phase, op)
        prefix = output / page
        field("flame", session, "--page", page, "--frames", "--format", "pprof", "--out", prefix)
        flame = from_pprof(prefix.with_suffix(".pb.gz").read_bytes())
        frame = min(f for _, f in expected)
        phase_ns = site_ns = 0
        for stack, values, labels in flame["samples"]:
            if labels["frame"] != frame or stack[1] != f"phase:{phase}":
                continue
            if page != "Remount" and stack[0] != why:
                continue
            phase_ns += values["self"]
            path = ">".join(stack[2:-1])
            if path == site or path.startswith(site + ">"):
                site_ns += values["self"]
        assert phase_ns and 2 * site_ns >= phase_ns, (page, site_ns, phase_ns)
        print(f"{detector} f{frame} {site} {why} {phase}.{op} {site_ns}/{phase_ns} ns")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]), "--broken" in sys.argv[4:])
