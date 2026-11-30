#!/usr/bin/env python3
"""Merge local field-report indexes and retained report metadata."""

import argparse
import csv
from collections import defaultdict
from datetime import datetime, timezone
import hashlib
import io
import json
from pathlib import Path
import re
import shlex


ROOT = Path(__file__).resolve().parents[1]
COLUMNS = (
    "signature", "kind", "site", "phase", "file", "component path",
    "sessions", "occurrences", "apps", "builds", "first seen", "last seen",
    "status", "test", "issue", "fixed build", "source totals",
)
WEIGHT = {
    "abort": 8, "panic": 4, "mismatch": 4, "faulted": 4, "render-failed": 4,
    "hang": 2, "slow-input": 1, "duplicate-key": 1,
}
SIGNATURE = re.compile(r"^[0-9a-f]{16}$")
TEST_MARKER = re.compile(r"^\s*// field: ([0-9a-f]{16})\s*$", re.MULTILINE)
BRIDGE = {"shared mount", "Waiting", "exit ghost", "PathSeg", "motion::inert"}


def indexes(text):
    for line in text.splitlines():
        fields = line.split("\t")
        if len(fields) == 4 and fields[0] == "signature" and SIGNATURE.fullmatch(fields[1]):
            yield fields[1], int(fields[2]), int(fields[3])


def reports(stem, text):
    parts = stem.split("-")
    stamp = ""
    if parts[:2] == ["gui", "field"] and len(parts) >= 5 and parts[2].isdigit():
        seconds, nanos = divmod(int(parts[2]), 10**9)
        date = datetime.fromtimestamp(seconds, timezone.utc)
        stamp = f"{date:%Y-%m-%dT%H:%M:%S}.{nanos:09d}+00:00"
    app = build = guibuild = ""
    flags = set()
    incidents = []
    for line in text.splitlines():
        if line.startswith("build "):
            _, app, version, commit = shlex.split(line)
            build = f"{app}@{version}/{commit}"
        elif line.startswith("gui "):
            guibuild = line.removeprefix("gui ").replace(" ", "/")
        elif line in ("lossy", "truncated"):
            flags.add(line)
        elif line.split(maxsplit=2)[1:2] == ["incident"]:
            words = shlex.split(line)
            if len(words) < 6 or words[1] != "incident" or not SIGNATURE.fullmatch(words[3]):
                continue
            _, _, kind, sig, _, _, *detail = words
            site = phase = file = ""
            if len(detail) >= 6 and detail[:5:2] == ["site", "phase", "location"]:
                _, site, _, phase, _, file, *detail = detail
            if detail and detail[0] == "duration-ns":
                detail = detail[2:]
            incidents.append((sig, kind, site, phase, file, " / ".join(detail)))
    flag = "truncated" if "truncated" in flags else "lossy" if "lossy" in flags else ""
    for sig, kind, site, phase, file, components in incidents:
        report_flag = flag or ("unreplayable" if kind in {"abort", "render-failed", "hang", "slow-input", "frame-budget"} else "")
        yield sig, dict(zip(
            ("kind", "site", "phase", "file", "component path", "app", "build", "stamp", "flag"),
            (kind, site, phase, file, components, app, f"{build} gui@{guibuild}" if build else "", stamp, report_flag),
        ))


def build_version(build):
    identity = build.split("/", 1)[0]
    app, sep, version = identity.rpartition("@")
    if sep and re.fullmatch(r"[0-9]+(?:\.[0-9]+)*", version):
        parts = [int(part) for part in version.split(".")]
        while parts and parts[-1] == 0:
            parts.pop()
        return app, tuple(parts)
    return None


def follows_fix(build, fixed_build):
    version = build_version(build)
    if version is None:
        return False
    return any(
        evidence is not None and evidence[0] == version[0] and version[1] > evidence[1]
        for evidence in map(build_version, fixed_build.split("; "))
    )


def rows(index_texts, log_texts, tests, previous):
    counts = defaultdict(dict)
    for index, source in enumerate(index_texts):
        key, text = source if isinstance(source, tuple) else (str(index), source)
        for sig, sessions, occurrences in indexes(text):
            counts[sig][key] = [sessions, occurrences]
    details = defaultdict(list)
    for stem, text in log_texts:
        for sig, report in reports(stem, text):
            details[sig].append(report)
    output = []
    for sig in previous.keys() | counts.keys():
        old = previous.get(sig, {})
        found = sorted(details[sig], key=lambda report: report["stamp"])
        row = {column: old.get(column, "") for column in COLUMNS}
        source_totals = json.loads(row["source totals"] or "{}")
        for key, pair in counts[sig].items():
            source_totals[key] = [max(old_value, value) for old_value, value in zip(source_totals.get(key, [0, 0]), pair)]
        row["source totals"] = json.dumps(source_totals, sort_keys=True, separators=(",", ":"))
        sessions = max(int(row["sessions"] or 0), sum(pair[0] for pair in source_totals.values()))
        occurrences = max(int(row["occurrences"] or 0), sum(pair[1] for pair in source_totals.values()))
        if found and found[-1]["stamp"] >= row["last seen"]:
            for key in ("kind", "site", "phase", "file", "component path"):
                row[key] = found[-1][key]
        builds = {report["build"] for report in found if report["build"]}
        old_builds = set(filter(None, row["builds"].split("; ")))
        apps = {report["app"] for report in found if report["app"]}
        dates = [report["stamp"] for report in found if report["stamp"]]
        row["apps"] = "; ".join(sorted(apps | set(filter(None, row["apps"].split("; ")))))
        row["builds"] = "; ".join(sorted(builds | old_builds))
        row["first seen"] = min([*dates, *filter(None, [row["first seen"]])], default="")
        row["last seen"] = max([*dates, row["last seen"]], default="")
        row.update(signature=sig, sessions=sessions, occurrences=occurrences)
        status = row["status"]
        new_reports = [
            report for report in found
            if report["build"] not in old_builds or report["stamp"] > old.get("last seen", "")
        ]
        if status in {"fixed", "seen-again"}:
            if any(follows_fix(report["build"], row["fixed build"]) for report in new_reports):
                status = "regressed"
            elif new_reports:
                status = "seen-again"
        elif status not in {"regressed", "k8"}:
            if row["site"] in BRIDGE or any(part in BRIDGE for part in row["component path"].split(" / ")):
                status = "k8"
            elif sig in tests:
                status = "tested"
            elif status != "reproduced" and (found or not status):
                flags = {report["flag"] for report in found}
                if flags and "" not in flags:
                    status = next(iter(flags)) if len(flags) == 1 else "unreplayable"
                else:
                    status = "new"
        row["status"] = status
        row["test"] = "; ".join(sorted(tests[sig])) if sig in tests else row["test"]
        output.append(row)
    return sorted(output, key=lambda row: (-rank(row), row["signature"]))


def rank(row):
    return row["sessions"] * WEIGHT.get(row["kind"], 1)


def triage(directories, output):
    directories = sorted({p.resolve() for p in directories})
    tests = defaultdict(list)
    for path in (ROOT / "crates").rglob("*.rs"):
        for sig in set(TEST_MARKER.findall(path.read_text())):
            tests[sig].append(str(path.relative_to(ROOT)))
    previous = {}
    if output.exists():
        with output.open(newline="") as source:
            previous = {row["signature"]: row for row in csv.DictReader(source, delimiter="\t")}
    result = rows(
        [(hashlib.sha256(str(d).encode()).hexdigest(), (d / "index.tsv").read_text()) for d in directories],
        [(p.stem, p.read_text()) for d in directories for p in sorted(d.glob("gui-field-*.log"))],
        tests,
        previous,
    )
    encoded = io.StringIO()
    writer = csv.DictWriter(encoded, COLUMNS, delimiter="\t", lineterminator="\n")
    writer.writeheader()
    writer.writerows(result)
    pending = output.with_name(f".{output.name}.pending")
    pending.write_text(encoded.getvalue())
    pending.replace(output)
    for row in result[:10]:
        print(f'{rank(row):5} {row["signature"]} {row["kind"]} {row["status"]} ({row["sessions"]} sessions)')


def selftest():
    panic, hang, bridge = "0123456789abcdef", "fedcba9876543210", "0000000000000001"
    a = f"signature\t{panic}\t2\t30\nsignature\t{hang}\t3\t3"
    b = f"signature\t{panic}\t1\t1\nsignature\t{bridge}\t1\t1"
    first = "gui-field-01796000000000000000-1-0"
    latest = "gui-field-01796000010000000000-1-0"
    logs = [
        (first, f'build "alpha" "1" "a"\n0 incident panic {panic} frame 1\n0 incident hang {hang} frame 1'),
        (latest, f'build "beta" "1" "b"\n0 incident panic {panic} frame 1\n0 incident duplicate-key {bridge} frame 1 site Waiting phase layout location -'),
    ]
    test = dict.fromkeys(TEST_MARKER.findall(f"// field: {panic}\n"), ["test.rs"])
    result = rows([a, b], logs, test, {})
    top = result[0]
    assert [row["signature"] for row in result] == [panic, hang, bridge]
    assert (top["sessions"], top["occurrences"], rank(top)) == (3, 31, 12)
    assert top["status"] == "tested" and top["apps"] == "alpha; beta"
    assert result[2]["status"] == "k8"
    old = {panic: dict(top, status="fixed", **{"fixed build": "beta@2"})}
    assert rows([a, b], logs, test, old)[0]["status"] == "fixed"
    stale = ("gui-field-01796000010500000000-1-0", f'build "beta" "1" "b"\n0 incident panic {panic} frame 1')
    assert rows([a, b], [*logs, stale], test, old)[0]["status"] == "seen-again"
    newer = ("gui-field-01796000010900000000-1-0", f'build "beta" "3" "c"\n0 incident panic {panic} frame 1')
    regressed = rows([a, b], [*logs, newer], test, old)[0]
    assert regressed["status"] == "regressed"
    assert regressed["last seen"].endswith(".900000000+00:00")
    assert rows([a, b], [*logs, newer], test, {panic: dict(top, status="fixed")})[0]["status"] == "seen-again"
    disjoint = rows([("beta", b)], [], test, {hang: dict(result[1], status="fixed")})
    assert any(row["signature"] == hang and row["status"] == "fixed" for row in disjoint)
    prior = rows([("alpha", a)], logs, test, {})
    together = rows([("beta", b)], logs, test, {row["signature"]: row for row in prior})
    assert together[0]["sessions"] == 3 and together[0]["occurrences"] == 31
    damaged = [(first, logs[0][1] + "\nlossy"), (latest, logs[1][1] + "\ntruncated")]
    assert rows([a, b], damaged, {}, {})[0]["status"] == "unreplayable"
    print("field selftest passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    collect = sub.add_parser("triage")
    collect.add_argument("directories", type=Path, nargs="+")
    collect.add_argument("--output", type=Path, default=ROOT / "docs/field-issues.tsv")
    sub.add_parser("selftest")
    args = parser.parse_args()
    if args.command == "selftest":
        selftest()
    else:
        triage(args.directories, args.output)


if __name__ == "__main__":
    main()
