#!/usr/bin/env python3
"""Field data tools.

ADR-0040 field reports: `triage`, `selftest`.
ADR-0051 field telemetry (investigator): `pull`, `sessions`, `timeline`, `rank`, `flame`, `diff`, `interaction`,
`explain`, `make-fixtures`, `selftest-obs`. They read `field-cache/` (filled by `pull`) or `--data PATH`; the
payload formats are in tools/fixtures/field/README.md.
"""

import argparse
import base64
import contextlib
import csv
from collections import Counter, defaultdict
from datetime import datetime, timezone
import hashlib
import importlib
import importlib.util
import io
import json
from pathlib import Path
import random
import re
import shlex
import shutil
import struct
import subprocess
import sys
import types
from urllib.parse import quote
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import field_profile as fp  # noqa: E402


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
        (first, f'build "alpha" "1" "a"\n0 incident panic {panic} frame 1\n0 incident hang {hang} frame 1\nbackground\nforeground'),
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


# ----------------------------------------------------------------------------------------------------------------
# ADR-0051 investigator commands.


class Failure(Exception):
    """A command that cannot run; the message says why."""


def fixture_maker():
    spec = importlib.util.spec_from_file_location("field_fixture_make", fp.FIXTURES / "make.py")
    module = importlib.util.module_from_spec(spec)
    keep, sys.dont_write_bytecode = sys.dont_write_bytecode, True  # no __pycache__ among the fixtures
    try:
        spec.loader.exec_module(module)
    finally:
        sys.dont_write_bytecode = keep
    return module


def store_of(args):
    paths = args.data or [fp.CACHE]
    missing = [p for p in paths if not Path(p).exists()]
    if missing:
        raise Failure(f"no field data at {', '.join(map(str, missing))}: run `field.py pull` or pass --data "
                      f"tools/fixtures/field")
    store = fp.Store.load(paths)
    if not store.sessions:
        raise Failure(f"no ADR-0051 sessions in {', '.join(map(str, paths))}")
    return store


def emit(args, data, text):
    print(json.dumps(data, indent=1, default=list) if getattr(args, "json", False) else text)


def out_prefix(args, label):
    if args.out:
        prefix = Path(args.out)
    else:
        prefix = fp.CACHE / "out" / label
    prefix.parent.mkdir(parents=True, exist_ok=True)
    return prefix


def cmd_pull(args):
    try:
        field_dd = importlib.import_module("field_dd")
    except ImportError as error:
        raise Failure(f"pull needs tools/field_dd.py (FIELD-SPIKE): {error}") from None
    for name in ("Client", "pull", "DatadogError"):
        if not hasattr(field_dd, name):
            raise Failure(f"tools/field_dd.py has no `{name}` yet (FIELD-SPIKE is writing it)")
    stamp_text = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S")
    query = f"service:{args.service}" + (f" {args.query}" if args.query else "")
    try:
        client = field_dd.Client.from_env()
        for kind in ("logs", "rum"):
            path, count = field_dd.pull(client, kind, query, args.start, args.end, f"{args.service}-{kind}-{stamp_text}",
                                        args.application if kind == "rum" else None, args.max)
            print(f"{count} {kind} events -> {path}")
    except field_dd.DatadogError as error:  # field_dd redacts the token from every error text
        raise Failure(f"pull failed: {error}") from None


def cmd_sessions(args):
    store = store_of(args)
    emit(args, fp.sessions_rows(store), fp.sessions_text(store))


def cmd_timeline(args):
    session = store_of(args).find(args.session)
    rows = fp.timeline_rows(session, args.start, args.end)
    if args.kinds:
        rows = [r for r in rows if r["kind"] in args.kinds.split(",")]
    emit(args, rows, fp.timeline_text(session, rows))


def cmd_rank(args):
    rows = fp.rank_rows(store_of(args).select(args.sessions), args.by, args.page, args.limit)
    emit(args, rows, fp.rank_text(rows, args.by))


def flame_samples(args, sessions, pages):
    if args.interaction:
        samples = []
        for session in sessions:
            for label, records in fp.interaction_records(session, args.interaction):
                samples += fp.samples_from_records(session, records, label, pages)
        return samples
    if args.frames:
        return [x for s in sessions for x in fp.samples_from_records(s, s.sorted_records(), page=pages)]
    return fp.samples_from_profiles(sessions, pages, args.window)


def trace_records(args, session, pages):
    records = session.sorted_records()
    if args.interaction:
        selected = {(r["window"], r["frame"]) for _, recs in fp.interaction_records(session, args.interaction)
                    for r in recs}
        records = [r for r in records if (r["window"], r["frame"]) in selected]
    if pages is not None:
        records = [r for r in records if session.names.page(r["page"]) in pages]
    if args.window is not None:
        records = [r for r in records if r["t0_ns"] // 10**10 == args.window]
    return records


def cmd_flame(args):
    sessions = store_of(args).select(args.sessions)
    pages = fp.select_pages(sessions, args.page)
    samples = flame_samples(args, sessions, pages)
    if not samples:
        raise Failure("no samples match (check --page, --interaction, --window)")
    label = "-".join(filter(None, [sessions[0].id[:8] if len(sessions) == 1 else f"{len(sessions)}sessions",
                                   args.page and quote(args.page, safe="")[:100], args.interaction and f"i{args.interaction}",
                                   args.frames and "frames", args.window is not None and f"w{args.window}"]))
    prefix = out_prefix(args, label)
    formats = ("pprof", "speedscope", "trace") if args.format == "all" else (args.format,)
    written = []
    first = sessions[0]
    if "pprof" in formats:
        path = prefix.with_name(prefix.name + ".pb.gz")
        path.write_bytes(fp.to_pprof(samples, time_nanos=first.anchor_ms * 1_000_000,
                                     duration_nanos=max(s.duration_ns for s in sessions),
                                     comments=[f"ADR-0051 field profile: {s.service} {s.version} {s.id}"
                                               for s in sessions]))
        written.append((path, f"go tool pprof -http=: {path}  (-tagfocus page=..., -sample_index=waste_time)"))
    if "speedscope" in formats:
        path = prefix.with_name(prefix.name + ".speedscope.json")
        profiles = [(label, samples)] if len(sessions) == 1 else [
            (f"{s.service} {s.version} {s.id[:8]}", flame_samples(args, [s], pages)) for s in sessions]
        doc = fp.to_speedscope(profiles, args.type, label)
        path.write_text(json.dumps(doc))
        written.append((path, "open in https://www.speedscope.app"))
    if "trace" in formats:
        path = prefix.with_name(prefix.name + ".trace.json")
        events = []
        for pid, session in enumerate(sessions, 1):
            doc = fp.to_trace(session, trace_records(args, session, pages), session.actions, session.incidents, pid)
            events += doc["traceEvents"]
        path.write_text(json.dumps({"traceEvents": events, "displayTimeUnit": "ms",
                                    "otherData": {"note": "per-site boxes are synthetic: first-touch order, self time"}}))
        written.append((path, "open in chrome://tracing or https://ui.perfetto.dev"))
    total = fp.totals(samples)
    print(f"{len(samples)} stacks: {total.get('ops', 0)} ops, {fp.ms(total.get('self', 0))} ms self, "
          f"{total.get('waste', 0)} unchanged, {fp.ms(total.get('waste_time', 0))} ms waste")
    for path, hint in written:
        print(f"{path}  # {hint}")
    return written


def cmd_diff(args):
    store = store_of(args)
    a, b = store.select([args.a]), store.select([args.b])
    base, new = fp.diff_samples(a, b, args.per_kframes)
    rows = fp.movers(base, new, args.limit)
    prefix = out_prefix(args, f"diff-{args.a.replace('@', '_')}-{args.b.replace('@', '_')}")
    paths = {
        "base": prefix.with_name(prefix.name + ".base.pb.gz"), "new": prefix.with_name(prefix.name + ".new.pb.gz"),
        "diff": prefix.with_name(prefix.name + ".diff.pb.gz"),
        "speedscope": prefix.with_name(prefix.name + ".speedscope.json"),
    }
    paths["base"].write_bytes(fp.to_pprof(base))
    paths["new"].write_bytes(fp.to_pprof(new))
    paths["diff"].write_bytes(fp.to_pprof_diff(base, new))
    paths["speedscope"].write_text(json.dumps(fp.to_speedscope([(f"A {args.a}", base), (f"B {args.b}", new)],
                                                               args.type, f"{args.a} vs {args.b}")))
    unit = " per 1,000 frames" if args.per_kframes else ""
    emit(args, rows, fp.movers_text(rows, args.a, args.b, unit))
    if not args.json:
        print(f"go tool pprof -http=: -diff_base {paths['base']} {paths['new']}")
        print(f"{paths['diff']}  # one profile, base negated with label pprof::base=true")
        print(f"{paths['speedscope']}  # A and B as two profiles")
    return paths, rows


def cmd_interaction(args):
    sessions = store_of(args).select(args.sessions)
    rows = fp.interaction_rows(sessions)
    emit(args, {"summary": fp.interaction_summary(rows), "inputs": rows}, fp.interaction_text(rows, sessions))


def cmd_explain(args):
    session = store_of(args).find(args.session)
    at = None
    if args.at is not None:
        if args.at.startswith("f"):
            frame = int(args.at[1:])
            hits = [r for r in session.records.values() if r["frame"] == frame]
            if not hits:
                raise Failure(f"frame {frame} was not sent; pass a time in seconds")
            at = hits[0]["t0_ns"] / 1e9
        else:
            at = float(args.at)
    if args.json:
        window = int(at // 10) if at is not None else None
        print(json.dumps({"session": session.id, **fp.explain_detectors(session, window),
                          "findings": fp.findings(session, window), "problems": session.problems}, indent=1))
    else:
        print(fp.explain_text(session, at, args.limit))


def cmd_make_fixtures(_args):
    for name, text in fixture_maker().build().items():
        path = fp.FIXTURES / name
        path.write_text(text)
        print(f"{path.relative_to(ROOT)} {len(text)} bytes")


# ----------------------------------------------------------------------------------------------------------------
# selftest-obs: every investigator command on the fixtures, offline.


def referee(store, seed):
    """Seed metadata (where each defect was planted) against the findings; independent of the attribution path."""
    failures = []
    for defect in seed["defects"]:
        session = store.find(seed["sessions"][defect["session"]]["id"])
        keys = {(f["kind"], f["site"], f["why"], f["phase"], f["op"]) for f in fp.findings(session)}
        want = (defect["finding"], defect["site"], defect["why"], defect["phase"], defect["op"])
        if want not in keys:
            failures.append(f"{defect['session']}: {defect['name']} not named as {want}")
    for defect in seed["absent"]:
        session = store.find(seed["sessions"][defect["session"]]["id"])
        if any(f["kind"] == defect["finding"] and f["site"] == defect["site"] for f in fp.findings(session)):
            failures.append(f"{defect['session']}: {defect['name']} reported but was not planted")
    return failures


GUI_PROFILE = ROOT / "crates/gui/src/profile.rs"
GUI_PROFILE_DIR = ROOT / "crates/gui/src/profile"


def struct_offsets(fmt):
    """Offset and width in bits of each value of a little-endian struct format (pad bytes skipped)."""
    out, pos = [], 0
    for count, code in re.findall(r"(\d*)([BHIQx])", fmt):
        n, size = int(count or 1), {"B": 1, "H": 2, "I": 4, "Q": 8, "x": 1}[code]
        if code == "x":
            pos += n
            continue
        for _ in range(n):
            out.append((pos, 8 * size))
            pos += size
    return out


def conformance():
    """The decoder's layouts against gui::profile's source (FIELD-TYPES): offsets, widths and enum orders.

    Reads the Rust text, not this tool's tables, so a layout change on either side fails here. Returns
    (name, ok, detail) checks, including a failure when layout sources are absent."""
    missing = [p for p in (GUI_PROFILE, *(GUI_PROFILE_DIR / name for name in ("record.rs", "detect.rs", "site.rs",
                                                                             "fold.rs"))) if not p.is_file()]
    if missing:
        return [("gui::profile layout sources are available", False, ", ".join(map(str, missing)))]
    profile = GUI_PROFILE.read_text()
    record = (GUI_PROFILE_DIR / "record.rs").read_text()
    detect = (GUI_PROFILE_DIR / "detect.rs").read_text()
    site = (GUI_PROFILE_DIR / "site.rs").read_text()
    fold = (GUI_PROFILE_DIR / "fold.rs").read_text()
    checks = []

    def snake(name):
        return re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()

    def array(text, const):
        m = re.search(rf"const {const}: \[\w+; \d+\] = \[(.*?)\];", text, re.S)
        return [v.split("::")[1] for v in re.findall(r"\w+::\w+", m.group(1))] if m else None

    def codes(text, impl, fn="code"):
        m = re.search(rf"impl {impl} \{{(.*?)\n\}}", text, re.S)
        f = m and re.search(rf"fn {fn}\(self\)[^{{]*\{{(.*?)\n    \}}", m.group(1), re.S)
        return [name for name, _ in sorted(re.findall(r"Self::(\w+) => (\d+)", f.group(1)), key=lambda x: int(x[1]))] \
            if f else None

    def same(name, theirs, ours):
        checks.append((f"conforms to gui::profile: {name}", theirs == ours, f"gui {theirs} vs tool {ours}"))

    same("CauseKind codes", array(profile, "CAUSE_KINDS"), list(fp.WHY_KINDS))
    same("InputKind codes", [snake(n) for n in codes(profile, "InputKind") or []], list(fp.INPUT_KINDS))
    same("EngineReason codes", [snake(n).replace("_", "-") for n in codes(profile, "EngineReason") or []],
         [fp.ENGINE_REASONS[k] for k in sorted(fp.ENGINE_REASONS)])
    same("Op codes", codes(profile, "Op"), list(fp.OPS))
    same("Phase codes", codes(profile, "Phase"), list(fp.PHASES))
    same("entry flags", {k: int(v) for k, v in re.findall(r"pub\(crate\) const (RESIDENT|ENTERING|SATURATED|FOLDED):"
                                                         r" u16 = (\d+);", profile)},
         {"RESIDENT": fp.ENTRY_RESIDENT, "ENTERING": fp.ENTRY_ENTERING, "SATURATED": fp.ENTRY_SATURATED,
          "FOLDED": fp.ENTRY_FOLDED})
    same("UI times", [snake(n) for n in array(record, "UI_TIMES") or []], list(fp.UI_FIELDS))
    work = re.search(r"fn is_work\(self\) -> bool \{.*?matches!\(\s*self,(.*?)\)", record, re.S)
    same("UI work (the outer phases ui sums, D389)",
         [snake(n) for n in re.findall(r"Self::(\w+)", work.group(1))] if work else None, list(fp.UI_WORK))
    same("counts", [snake(n) for n in array(record, "COUNTS") or []], list(fp.COUNT_FIELDS))
    same("jank codes", [snake(n).replace("_", "-") for n in array(record, "JANKS") or []], list(fp.JANK))
    same("detector bits", [snake(n).replace("_", "-") for n in array(detect, "DETECTORS") or []], list(fp.DETECTORS))
    at = re.search(r"mod at \{(.*?)\n\}", record, re.S)
    theirs = {k.lower(): int(v) for k, v in re.findall(r"const (\w+): usize = (\d+);", at.group(1))} if at else None
    same("FrameRecord offsets (at)", theirs, fp.RECORD_AT)
    offsets = [o for o, _ in struct_offsets(fp.RECORD.format)]
    index = {"version": 0, "flags": 1, "window": 2, "page": 3, "cause": 4, "frame": 5, "commit": 6, "t0": 7,
             "first_input": 8, "inputs": 9, "times": 10, "shown": 20, "gpu": 21, "render": 22, "input_to_shown": 23,
             "missed": 24, "jank": 25, "counts": 26, "detectors": 64, "top_writes": 65}
    mine = {k: offsets[i] for k, i in index.items()}
    mine["end"] = offsets[-1] + 4
    same("FrameRecord struct matches its offsets", mine, fp.RECORD_AT)
    sizes = {k: int(v) for k, v in re.findall(r"const (\w+_BYTES|BLOCK_ENTRIES): usize = (\d+)", record)}
    same("record sizes", {k: sizes.get(k) for k in ("FRAME_RECORD_BYTES", "PRESENT_RECORD_BYTES", "BLOCK_ENTRY_BYTES",
                                                     "BLOCK_HEADER_BYTES", "BLOCK_ENTRIES")},
         {"FRAME_RECORD_BYTES": fp.RECORD.size, "PRESENT_RECORD_BYTES": fp.PRESENT.size,
          "BLOCK_ENTRY_BYTES": fp.ENTRY.size, "BLOCK_HEADER_BYTES": fp.BLOCK.size, "BLOCK_ENTRIES": 256})
    def field(expr):
        """`self.page.raw()` -> page, `e.key.site.raw()` -> site, `VERSION` -> version."""
        expr = re.sub(r"\.(raw|code)\(\)$", "", expr.strip())
        return expr.split(".")[-1].lower()

    entry = re.search(r"fn write_entry\(.*?\n\}", record, re.S)
    theirs = [(int(o or 0), int(w), field(x)) for w, o, x in
              re.findall(r"w\.u(\d+)\(at(?:\.saturating_add\((\d+)\))?, ([^;]+)\);", entry.group(0))] if entry else None
    same("attribution entry layout and field names",
         theirs, [(o, w, n) for (o, w), n in zip(struct_offsets(fp.ENTRY.format), fp.ENTRY_KEYS)])
    writer = re.search(r"impl FrameRecord \{.*?fn encode\(&self, out: &mut \[u8; FRAME_RECORD_BYTES\]\)(.*?)\n    \}",
                       record, re.S)
    theirs = sorted((fp.RECORD_AT[a.lower()], int(w), field(x)) for w, a, x in
                    re.findall(r"w\.u(\d+)\(at::(\w+), ([^;]+)\);", writer.group(1))) if writer else None
    record_offsets = struct_offsets(fp.RECORD.format)
    ours = sorted((record_offsets[i][0], record_offsets[i][1], n) for i, n in
                  [*enumerate(fp.RECORD_KEYS), *((20 + i, n) for i, n in enumerate(fp.JOINED_KEYS)), (64, "detectors")])
    same("FrameRecord scalar fields: offsets, widths, names", theirs, ours)
    block = re.search(r"fn encode_block\(.*?\n\}", record, re.S)
    theirs = [(int(o), int(w)) for w, o in re.findall(r"w\.u(\d+)\((\d+),", block.group(0))] if block else None
    same("attribution block header", theirs, struct_offsets(fp.BLOCK.format))
    present = re.search(r"impl PresentRecord \{.*?fn encode\(.*?\n    \}", record, re.S)
    theirs = sorted((int(o), int(w), n) for w, o, n in re.findall(r"w\.u(\d+)\((\d+), (?:self\.(\w+)|PRESENT_VERSION)",
                                                                   present.group(0))) if present else None
    ours = sorted((o, w, n if n != "version" else "") for (o, w), n in zip(struct_offsets(fp.PRESENT.format),
                                                                            fp.PRESENT_KEYS))
    same("PresentRecord layout", theirs, ours)
    same("site, name and page ids", sorted(re.findall(r"pub\(crate\) const (ROOT|OTHER|NONE): Self = Self\(([\w:]+)\);",
                                                site)),
         sorted([("ROOT", str(fp.ROOT_SITE)), ("OTHER", str(fp.OTHER_SITE)), ("OTHER", "0"), ("NONE", str(fp.PAGE_NONE)),
                 ("OTHER", "u16::MAX")]))
    fields = re.search(r"fn stack_fields\(.*?\[(.*?)\]\s*\n\}", fold, re.S)
    theirs = [re.search(r"(?:stack|cost)\.(\w+)", line).group(1) for line in fields.group(1).split(",")
              if line.strip()] if fields else None
    same("profile stack fields", theirs, list(fp.PROFILE_FIELDS))
    header = re.search(r"put_varint\(out, VERSION\);\s*put_varint\(out, [^;]*\bfolded\b[^;]*\);\s*"
                       r"put_varint\(out, as_u64\(stacks\.len\(\)\)\);", fold)
    checks.append(("conforms to gui::profile: profile header is version, folded, stacks", bool(header), "fold.rs"))
    same("block header flags and bound",
         {**{k: int(v) for k, v in re.findall(r"pub\(crate\) const (BLOCK_FOLDED|BLOCK_SATURATED): u8 = (\d+);",
                                              record)},
          "BLOCK_ENTRIES": sizes.get("BLOCK_ENTRIES"),
          "bounds": bool(re.search(r"if n > BLOCK_ENTRIES \{\s*return Err\(DecodeError::Bounds\)", record))},
         {"BLOCK_FOLDED": fp.BLOCK_FOLDED, "BLOCK_SATURATED": fp.BLOCK_SATURATED,
          "BLOCK_ENTRIES": fp.BLOCK_ENTRIES, "bounds": True})
    return checks


def leb128(values):
    """Unsigned LEB128, written here rather than through field_profile, for the hand-packed checks."""
    out = bytearray()
    for v in values:
        while True:
            byte, v = v & 0x7F, v >> 7
            out.append(byte | (0x80 if v else 0))
            if not v:
                break
    return bytes(out)


def delta_test_blob(entry_counts, flags, keys=(), values=()):
    """Small v3 wire specimen with zero-filled frame columns and no presents."""
    n = len(entry_counts)
    counts = [count - last for count, last in zip(entry_counts, (0, *entry_counts))]
    columns = (b"\x02" + bytes(n - 1) + bytes(4 * n) + b"\x01" * n + bytes(103 * n)
               + b"\x02" + bytes(n - 1) + bytes(n)
               + leb128(2 * d if d >= 0 else -2 * d - 1 for d in counts) + bytes(n))
    return b"\x03" + leb128([n]) + columns + bytes(flags) + leb128(keys) + leb128(values) + bytes(3)


def frame_delta_checks(check):
    """Seeded byte referee and independent v3 wire specimens."""
    rng = random.Random(329)
    mask = (1 << 64) - 1
    inputs = []
    presents = []
    t0 = mask - 17
    for n in range(257):
        t0 = (t0 + (9 if n == 0 else 30 if n == 1 else rng.randrange(1, 40))) & mask
        r = bytearray(rng.randbytes(384))
        r[0], r[98] = 1, rng.randrange(6)
        struct.pack_into("<Q", r, 8, (mask + n) & mask)
        struct.pack_into("<Q", r, 24, t0)
        r += struct.pack("<BBHI", 1, rng.getrandbits(8), n, rng.getrandbits(32))
        for i in range(n):
            # Stable slots exercise matched deltas, with occasional key changes.
            site = i if rng.randrange(4) else rng.getrandbits(32)
            r += struct.pack("<IIBBHIIII", site, 0, 3, 13, 0, *(rng.getrandbits(32) for _ in range(4)))
        inputs.append(bytes(r))
        zero_shown = n % 3 == 0
        header = struct.pack("<BBHIQQQQQQII", 2, rng.getrandbits(8), n, rng.getrandbits(32),
                             rng.getrandbits(64), t0, (t0 + 9) & mask, (t0 - 7) & mask,
                             rng.getrandbits(64), 0 if zero_shown else (t0 or 1), n + 1, rng.getrandbits(32))
        members = () if zero_shown else ((2**32 - 1, t0), (1, (t0 - 3) & mask))
        presents.append((header, members))
    try:
        for start in range(0, len(inputs), 47):
            records, shown = inputs[start:start + 47], presents[start:start + 47]
            raw = fp.encode_frame_bytes(records, shown, 7)
            assert fp.decode_frame_bytes(raw) == (records, shown, 7), f"first entry count {start}"
            parsed_frames, parsed_presents, _ = fp.decode_frames(raw)
            assert [p["shown_ns"] for p in parsed_presents] == [
                struct.unpack_from("<Q", header, 48)[0] for header, _ in shown]
            assert [len(r["entries"]) for r in parsed_frames] == list(range(start, start + len(records)))
    except (AttributeError, AssertionError, fp.FormatError) as error:
        check("v3 seeded byte round trip", False, error)
    else:
        check("v3 seeded byte round trip", True)

    # Slot 0 changes site, then repeats the new key. Its count goes 5, 2, 3.
    changed = delta_test_blob([1, 1, 1], [0, 0, 1], [7, 0, 3, 13, 0, 9, 0, 3, 13, 0],
                              [10, 4, 2] + [0] * 9)
    # Slot 0 disappears, then returns with the same key but a fresh value base.
    reset = delta_test_blob([1, 0, 1], [0, 0], [7, 0, 3, 13, 0] * 2, [10, 4] + [0] * 6)
    for name, wire, expected in (
            ("v3 class 41 clears reused positions", reset, [[(7, 5)], [], [(7, 2)]]),
            ("v3 class 9 changes key at the same position", changed, [[(7, 5)], [(9, 2)], [(9, 3)]])):
        try:
            rows, _, window = fp.decode_frames(wire)
            actual = [[(e["site"], e["count"]) for e in row["entries"]] for row in rows]
            check(name, actual == expected and fp.encode_frames(rows, window=window) == wire, actual)
        except fp.FormatError as error:
            check(name, False, error)

    def rejection(raw, reason):
        try:
            fp.decode_frames(raw)
        except fp.FormatError as error:
            return reason in str(error)
        return False

    check("v3 rejects a truncated blob", rejection(changed[:-1] + b"\x80", "truncated"))
    check("v3 rejects counts beyond bytes left", all(rejection(raw, "count exceeds bytes left") for raw in (
        b"\x03\x02" + bytes(113 + 3), b"\x03\x00\x00\x00\x02" + bytes(13),
        delta_test_blob([2], [], [], []), b"\x03\x00\x00\x00\x01" + bytes(12) + b"\x02" + bytes(2))))
    check("v3 rejects varints over ten bytes", rejection(b"\x03" + b"\x80" * 10 + b"\x00", "varint exceeds u64"))
    check("v3 rejects trailing bytes", rejection(changed + b"\x00", "trailing bytes"))
    check("v3 rejects a same-key flag without a preceding slot",
          rejection(delta_test_blob([1, 0, 1], [0, 1], [7, 0, 3, 13, 0], [0] * 8), "same-key"))
    check("v3 rejects an undefined same-key flag",
          rejection(delta_test_blob([1], [2], [], [0] * 4), "same-key"))

    r = dict(frame=0, t0_ns=0, ui={}, counts={})
    # Independent one-frame wire vector with a frame delta of zero, stored as -1.
    expected_wire = delta_test_blob([0], [])
    expected = base64.b85encode(zlib.compress(expected_wire, 6), pad=False).decode("ascii")
    first = fp.blob_out(fp.encode_frames([r]))
    fp.encode_frames([dict(r, frame=82, t0_ns=15)])
    second = fp.blob_out(fp.encode_frames([dict(reversed(list(r.items())))]))
    check("v3 class 42 gives the same frames the same blob text", first == second == expected, (first, second, expected))


def single_present_blob(values, members, window=7):
    """Independent wire specimen for exactly one present and no frames."""
    present = list(values)
    for i in range(6, 10):
        present[i] -= present[5]
    deltas = []
    for column in zip(*members):
        deltas.extend(value - last for value, last in zip(column, (0, *column)))
    zigzag = lambda value: 2 * value if value >= 0 else -2 * value - 1
    return (b"\x03\x00" + struct.pack("<H", window) + b"\x01" + leb128(map(zigzag, present))
            + leb128([len(members)]) + leb128(map(zigzag, deltas)))


def review_r2(check, store, seed, a, b, samples, decoded):
    """Cases from FIELD-TOOL review r1, each failing without its fix."""
    single = fp.Store.load([fp.FIXTURES / "a-logs.json"]).find(a.id)
    twice = fp.Store.load([fp.FIXTURES / "a-logs.json", fp.FIXTURES / "a-logs.json", fp.FIXTURES])
    again = twice.find(a.id)
    check("dedupe: a-logs.json loaded twice keeps 505 frames and its self time",
          (again.frames, sum(s["self_ns"] for s in again.stacks), len(again.records), len(again.incidents)) ==
          (single.frames, sum(s["self_ns"] for s in single.stacks), len(single.records), len(single.incidents))
          and single.frames == seed["sessions"]["a"]["frames"],
          (again.frames, single.frames, sum(s["self_ns"] for s in again.stacks)))
    pulled = fp.Store.load([fp.FIXTURES / "b-logs-api.jsonl", fp.FIXTURES / "b-logs-api.jsonl",
                            fp.FIXTURES / "b-rum-api.jsonl", fp.FIXTURES / "b-rum-api.jsonl"]).find(b.id)
    check("dedupe: overlapping pulls (same Datadog ids) keep one copy",
          (pulled.frames, len(pulled.actions), len(pulled.views)) == (b.frames, len(b.actions), len(b.views)),
          (pulled.frames, len(pulled.actions), len(pulled.views)))

    raw_rum = [json.loads(line) for line in (fp.FIXTURES / "b-rum-api.jsonl").read_text().splitlines()]
    check("b-rum-api.jsonl has the real pull shape: no event date", raw_rum and
          all("date" not in item["attributes"]["attributes"] for item in raw_rum))
    views = [round(b.mono_of_date(fp.dig(v, "date")) / 1e9, 1) for v in b.views]
    check("RUM time: a pulled event's date comes from the item timestamp", views == [0.0, 12.0] and
          len({fp.dig(x, "date") for x in b.actions}) == len(b.actions), views)

    def entry_bytes(*values):  # gui::profile::record::write_entry order: site, why, phase, op, flags, count,
        return struct.pack("<IIBBHIIII", *values)  # unchanged, self_ns, max_ns
    why = fp.why("Scroll", 9)
    block = struct.pack("<BBHI", 1, 0, 1, 0) + entry_bytes(10, why, 3, 13, 1, 240, 230, 7_000_000, 40_000)
    entries, _head, end = fp.decode_block(block, 0)
    check("hand-packed attribution entry decodes field by field", end == len(block) and entries == [{
        "site": 10, "why": why, "phase": 3, "op": 13, "flags": 1, "count": 240, "unchanged": 230,
        "self_ns": 7_000_000, "max_ns": 40_000}], entries)
    rec = bytearray(384)
    for fmt, at, values in (("<BBHHH", 0, (1, 0, 7, 2, 8)), ("<QQQII", 8, (1234, 1235, 5_000_000_000, 77, 2)),
                            ("<10I", 40, range(1, 11)), ("<IIIIHB", 80, (11, 12, 13, 14, 15, 3)),
                            ("<38I", 104, range(100, 138)), ("<I", 256, (34,)), ("<IH", 264, (5, 9))):
        struct.pack_into(fmt, rec, at, *values)
    r = fp.unpack_record(bytes(rec))
    want = {"window": 7, "page": 2, "cause_bits": 8, "frame": 1234, "commit": 1235, "t0_ns": 5_000_000_000,
            "first_input_seq": 77, "inputs": 2, "shown_ns": 11, "gpu_ns": 12, "render_ns": 13,
            "input_to_shown_us": 14, "missed_vblanks": 15, "jank": 3, "detectors": 34}
    check("hand-packed FrameRecord decodes field by field", {k: r[k] for k in want} == want and
          r["ui"]["input"] == 1 and r["ui"]["forgiven"] == 10 and r["counts"]["writes"] == 100 and
          r["counts"]["late_writes"] == 137 and r["top_writes"] == [(5, 9)], r)
    present = bytearray(64)
    for offset, width, value in ((0, 1, 2), (1, 1, 65), (2, 2, 128), (4, 4, 700), (8, 8, 99), (16, 8, 10),
                                 (24, 8, 20), (32, 8, 30), (40, 8, 40), (48, 8, 50000), (56, 4, 4242), (60, 4, 49)):
        present[offset:offset + width] = value.to_bytes(width, "little")
    members = tuple((2 * i + 1, 1000 + i) for i in range(128))
    present_values = struct.unpack("<BBHIQQQQQQII", present)
    present_wire = single_present_blob(present_values, members)
    _, presents, window = fp.decode_frames(present_wire)
    check("hand-packed PresentRecord decodes field by field", presents and {k: presents[0][k] for k in (
        "flags", "inputs", "gpu_ns", "commit", "vblank_ns", "target_ns", "drawing_ns", "submitted_ns", "shown_ns",
        "present_seq", "input_to_shown_us", "members", "window")} ==
          {"flags": 65, "inputs": 128, "gpu_ns": 700, "commit": 99, "vblank_ns": 10, "target_ns": 20,
           "drawing_ns": 30, "submitted_ns": 40, "shown_ns": 50000, "present_seq": 4242, "input_to_shown_us": 49,
           "members": members, "window": 7} and window == 7, presents)
    stacks = fp.decode_profile(leb128([1, 0, 1, 2, why, 3, 10, 13, 240, 230, 7_000_000, 40_000]))
    check("hand-packed profile decodes field by field", stacks == [{
        "page": 2, "why": why, "phase": 3, "site": 10, "op": 13, "count": 240, "unchanged": 230,
        "self_ns": 7_000_000, "max_ns": 40_000}], stacks)

    gesture = [r for r in fp.interaction_rows([a]) if r["input_seq"] == seed["sessions"]["a"]["gesture"]["first_input"]]
    check("interaction joins a compositor-only scroll to its present record", len(gesture) == 1 and
          gesture[0]["record"] == "present" and gesture[0]["ui_ms"] == 0.0 and gesture[0]["gpu_ms"] > 0 and
          gesture[0]["queue_ms"] > 0 and
          gesture[0]["input_to_shown_ms"] > gesture[0]["queue_ms"], gesture)

    steady = [f for f in fp.findings(a) if f["kind"] == "steady-redraw"]
    check("steady-redraw names only redraw work (not the cache-hit ask in the same frames)", steady and
          all((f["phase"], f["op"]) in fp.REDRAW_WORK for f in steady) and
          any(f["site"] == "App>Sidebar>Nav>Item" and f["op"] == "Record" for f in steady), steady)

    check("pprof: worst op is a worst_ns label, not a summed sample column",
          "max" not in [t for t, _ in decoded["types"]] and len(decoded["samples"]) == len(samples) and
          all(d[1].get("max") == s[1]["max"] for d, s in zip(decoded["samples"], samples)), decoded["types"])

    bad = []
    empty_block = struct.pack("<BBHI", 1, 0, 0, 0)
    invalid_op = struct.pack("<BBHI", 1, 0, 1, 0) + entry_bytes(10, why, 3, 99, 0, 1, 0, 0, 0)
    present_no_members = single_present_blob(present_values, ())
    for label, raw, reason in (
            ("FrameRecord", fp.encode_frame_bytes([b"\x02" + bytes(rec[1:]) + empty_block]), "frame record version"),
            ("PresentRecord", single_present_blob((1, *present_values[1:]), ()), "present record version"),
            ("attribution block", fp.encode_frame_bytes([rec + b"\x02" + bytes(7)]), "attribution block version"),
            ("attribution code", fp.encode_frame_bytes([rec + invalid_op]), "undefined code"),
            ("frames blob v2", b"\x02\x00\x00\x00\x00", "frames blob version"),
            ("present window", b"\x03\x00\x07", "count exceeds bytes left"),
            ("present member count overflow", present_no_members[:-1] + b"\x80" * 9 + b"\x02", "varint exceeds u64"),
            ("present membership", single_present_blob((*present_values[:9], 0, *present_values[10:]), members),
             "present membership requires"),
            ("zero present sequence", single_present_blob((*present_values[:10], 0, 49), ()), "zero present sequence"),
            ("truncated present membership", present_wire[:-1], "truncated")):
        try:
            fp.decode_frames(raw)
            bad.append(label)
        except fp.FormatError as error:
            if reason not in str(error):
                bad.append((label, str(error)))
    try:
        fp.decode_profile(leb128([2, 0, 0]))
        bad.append("profile")
    except fp.FormatError:
        pass
    check("unsupported versions and codes are rejected (record, present, block, profile)", not bad, bad)

    try:
        fp.blob_in(fp.blob_out(bytes(1001)), cap=1000)
        capped = False
    except fp.FormatError:
        capped = True
    check("blob inflate is capped", capped and fp.blob_in(fp.blob_out(bytes(1000)), cap=1000) == bytes(1000) and
          fp.BLOB_CAP == 64 << 20)

    third = fp.scaled([(("x",), {"ops": 1, "self": 1, "max": 5}, {})], 1 / 3)[0][1]
    check("per-1,000-frame scaling keeps fractions", abs(third["ops"] - 1 / 3) < 1e-12 and third["max"] == 5, third)

    # FIELD-TYPES r2 meanings.
    def entry(count, flags):
        return {"site": 10, "why": why, "phase": 3, "op": 13, "flags": flags, "count": count, "unchanged": 0,
                "self_ns": 0, "max_ns": 0}
    plain = fp.encode_block([entry(5, 0), entry(7, fp.ENTRY_FOLDED), entry(3, fp.ENTRY_FOLDED)])
    huge = fp.encode_block([entry(0xFFFFFFFF, fp.ENTRY_FOLDED), entry(5, fp.ENTRY_FOLDED)])
    _, head, _ = fp.decode_block(huge, 0)
    check("block header: folded = sum of FOLDED entry counts; bit 1 when clipped",
          struct.unpack_from("<BBHI", plain) == (1, 1, 3, 10) and
          struct.unpack_from("<BBHI", huge) == (1, 3, 2, 0xFFFFFFFF) and head["folded_clipped"],
          (struct.unpack_from("<BBHI", plain), struct.unpack_from("<BBHI", huge), head))
    many = struct.pack("<BBHI", 1, 0, 257, 0) + entry_bytes(10, why, 3, 13, 0, 1, 0, 0, 0) * 257
    try:
        fp.decode_block(many, 0)
        bounded = False
    except fp.FormatError:
        bounded = True
    check("a block of more than 256 entries is rejected (DecodeError::Bounds)", bounded)
    late = fp.Store()
    session_log = next(e for e in fp.read_events(fp.FIXTURES / "a-logs.json") if e["kind"] == "session")
    window_log = dict(next(e for e in fp.read_events(fp.FIXTURES / "a-logs.json") if e["kind"] == "window"),
                      window_index=70_000, t0_ns=700_000 * 10**9)
    for event in (session_log, window_log):
        late.add(event)
    for session in late.sessions.values():
        session.finish()
    late_text = fp.explain_text(late.find(a.id), at_s=700_005)
    check("a 10 s window index past u16 (8 days in) loads and scopes",
          "scope: window 70000" in late_text and "Mount(App)" in late_text and
          fp.timeline_rows(late.find(a.id))[0]["window"] == 70_000, late_text[:300])


def run(argv):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        result = main(argv)
    return out.getvalue(), result


def present_referee(run_command, data, session, expected):
    """Compare the CLI to facts from the fixture plan, independently of the wire reader."""
    select = [session, *data, "--json"]
    timeline = json.loads(run_command(["timeline", *select])[0])
    actions = json.loads(run_command(["interaction", *select])[0])["inputs"]
    explanation = json.loads(run_command(["explain", *select])[0])
    sparse = expected["sparse"]
    window, frame = sparse["window"], sparse["frame"]
    ui, wheel = sparse["ui_present"], sparse["wheel_present"]
    gesture = expected["gesture"]
    out = []

    def check(name, ok):
        out.append((name, bool(ok)))

    presents = {r["present_seq"]: r for r in timeline if r["kind"] == "present"}
    check("timeline present preserves estimated shown-by", {seq for seq, p in presents.items() if p["estimated"]}
          == {sparse["estimated_present"]})
    check("present identities survive shared commits and repeated captures",
          len(presents) == expected["presents"] and sum(r["kind"] == "present" for r in timeline) == len(presents) and
          ui in presents and wheel in presents and presents[ui]["commit"] == presents[wheel]["commit"])
    frame_row = next((r for r in timeline if r["kind"] == "frame" and r["frame"] == frame), {})
    check("sparse UI frame joins only its keyed actions", frame_row.get("actions") == ["key#1", "key#3"] and
          frame_row.get("present_seq") == ui and frame_row.get("window") == window)
    check("sparse present members come from entries", [m["input_seq"] for m in presents.get(ui, {}).get("members", [])]
          == [1, 3] and [m["input_seq"] for m in presents.get(wheel, {}).get("members", [])] == [2])
    for command, rows in (("interaction", actions), ("timeline", [r for r in timeline if r["kind"] == "action"])):
        inputs = {r["input_seq"]: r for r in rows}
        check(f"{command} action preserves estimated shown-by", inputs[2].get("shown_estimated") is True and
              inputs[1].get("shown_estimated") is False)
        check(f"{command} reports queue, render and GPU timings",
              [inputs[2].get(k) for k in ("queue_ms", "render_ms", "gpu_ms")] ==
              [round(v, 3) for v in sparse["wheel_timings_ms"]])
        check(f"{command} reports sparse action joins and exact nanosecond latency",
              all(seq in inputs and
                  (inputs[seq]["window"], inputs[seq]["frame"], inputs[seq]["present_seq"],
                   inputs[seq]["shown_ns"], inputs[seq]["input_to_shown_ns"]) ==
                  (window, None if seq == 2 else frame, wheel if seq == 2 else ui, sparse["shown_ns"][str(seq)],
                   sparse["shown_ns"][str(seq)] - sparse["arrivals"][str(seq)]) for seq in (1, 2, 3)))
        g = inputs.get(gesture["first_input"], {})
        check(f"{command} reports one action with gesture metrics and first-present join",
              sum(r["input_seq"] == gesture["first_input"] for r in rows) == 1 and
              (g.get("input"), g.get("present_seq"), g.get("frames"), g.get("missed"), g.get("distance_px"),
               g.get("gesture_p95_ms")) == ("scroll", gesture["first_present"], gesture["frames"],
                                           gesture["missed"], gesture["distance_px"], gesture["latency_ms"]))
    check("view snapshots collapse to two visits with stable view IDs",
          [r["view"] for r in timeline if r["kind"] == "view"] == expected["view_ids"] and
          [r["view"] for r in actions if r["input_seq"] in (1, gesture["first_input"])] == expected["view_ids"])
    for command, rows in (("explain", explanation["incidents"]),
                          ("timeline", [r for r in timeline if r["kind"] == "incident"])):
        incidents = [r for r in rows if r["input_seq"] == gesture["first_input"]]
        check(f"{command} joins a gesture incident by window, input and optional ending present",
              len(incidents) == 1 and
              (incidents[0]["frame"], incidents[0]["window"], incidents[0]["present_seq"],
               incidents[0]["rum_errors"], incidents[0]["rum_only"]) ==
              (None, window, gesture["incident_present"], [gesture["error_id"]], False))
    flagged = [r["present_seq"] for r in timeline if r["kind"] == "present" and r["detector"] == "input-latency"]
    wanted = [gesture["incident_present"]] if gesture["incident_present"] is not None else []
    check("flag 64 reports gesture latency through timeline and explain", flagged == wanted and
          [p["present_seq"] for p in explanation["detector_presents"]] == wanted)
    check("frame detector incidents keep attribution and join RUM", any(
        r["detector"] == "waste" and r["frame"] and r["top"] and r["rum_errors"] and not r["rum_only"]
        for r in explanation["incidents"]) and any(
        "waste" in r["detectors"].split(",") for r in explanation["detector_frames"]))
    window_row = next(r for r in timeline if r["kind"] == "window")
    check("sender counters, process usage and spilled name cuts survive both JSON shapes",
          window_row["dropped"] == {"spool": 1, "cut": 2, "messages": 3, "volume": 4, "volume_frames": 5,
                                    "rejected": 6, "lost_frames": 7, "unreadable": 8, "lost_presents": 9, "rum": 10}
          and (window_row["names_cut"], window_row["incidents_unsent"], window_row["resident_bytes"],
               window_row["cpu_us"]) == (3, 5, 26_214_400, 1_250_000)
          and window_row["frames_sent"] + window_row["frames_unsent"] == window_row["frames"])
    return out


def present_rejections(check):
    def capture(window, present, seq, arrival):
        return single_present_blob((2, 0, 1, 1, 9, 10, 20, 30, 40, 50, present, 0), ((seq, arrival),), window)

    store = fp.Store()
    for i, raw in enumerate((capture(7, 3, 5, 12), capture(7, 3, 5, 12), capture(8, 3, 5, 13),
                             capture(7, 4, 5, 14), capture(7, 3, 5, 15))):
        store.add({"session_id": "isolated", "kind": "frames", "window_index": i, "blob": fp.blob_out(raw)})
    s = store.find("isolated")
    s.finish()
    check("dedupes repeated captures across log windows, rejects conflicting captures and membership",
          s.present_membership == {(7, 5): (3, 12), (8, 5): (3, 13)} and
          set(s.presents_by_id) == {(7, 3), (8, 3)} and len(s.problems) == 2 and
          "conflicting membership" in s.problems[0] and "conflicting present capture" in s.problems[1], s.problems)
    s.actions = [{"context": {"window": 8, "frame": 99, "input_seq": 5, "mono_ns": 44}},
                 {"context": {"window": 7, "input_seq": 6, "mono_ns": 49}},
                 {"context": {"input_seq": 5, "mono_ns": 12}},
                 {"context": {"window": 7, "input_seq": 5, "present_seq": 88, "mono_ns": 12}}]
    rows = fp.interaction_rows([s])
    check("missing or unmatched join keys leave captures unresolved; membership overrides rounded RUM arrival",
          (rows[0]["present_seq"], rows[0]["record"], rows[0]["input_to_shown_ns"]) == (3, "present", 37) and
          [r["record"] for r in rows[1:]] == [None, None, None] and rows[-1]["present_seq"] == 88, rows)


def round2_repros(check):
    def present(seq, commit, flags, shown, gpu):
        header = struct.pack("<BBHIQQQQQQII", 2, flags, int(bool(shown)), gpu, commit, 1, 2, 3, 4, shown, seq, 0)
        return header, ((seq, 1),) if shown else ()

    for label, shown, duration, keyed in (("tie", 500, 499, None), ("clipped", 5_000_000_001, 0xFFFFFFFF, None),
                                         ("keyed", 5_000_000_001, 0xFFFFFFFF, 4)):
        store = fp.Store()
        record = bytearray(384)
        struct.pack_into("<BBHHHQQQII", record, 0, 1, 1, 7, 0, 0, 10, 4, 1, 1, 1)
        struct.pack_into("<I", record, 80, duration)
        # Captures can arrive out of order. The failed present cannot show the frame.
        raw = fp.encode_frame_bytes([record + b"\x01" + bytes(7)], [
            present(4, 6, 16, shown, 12_000_000), present(2, 4, 16, 0, 0),
            present(3, 5, 32, shown, 0), present(1, 3, 16, shown, 0)], 7)
        store.add(dict(kind="frames", session_id="s", window_index=0, blob=fp.blob_out(raw)))
        for seq in (3, 1, 4):
            store.add(dict(type="action", session={"id": "s"}, action={"id": str(seq), "type": "click"},
                           context={"window": 7, "frame": 10 if seq == keyed else None,
                                    "input_seq": seq, "present_seq": seq}))
        for window in (7, 8):
            store.add(dict(type="long_task", session={"id": "s"}, date=0,
                           long_task={"id": str(window), "duration": 50_000_000}, context={"window": window, "frame": 10}))
        s = store.find("s")
        s.finish()
        rows = fp.timeline_rows(s)
        frame = next(r for r in rows if r["kind"] == "frame")
        if keyed:
            action = next(r for r in rows if r["kind"] == "action" and r["frame"] == 10)
            check("clipped frame agrees with keyed RUM action even when an earlier capture covers its commit",
                  (frame["present_seq"], frame["shown_ns"]) == (action["present_seq"], action["shown_ns"]) ==
                  (keyed, shown), frame)
        else:
            check(f"{label} frame uses the first covering present and its shown time",
                  (frame["present_seq"], frame["shown_ns"]) == (3, shown), frame)
        if label == "clipped":
            actions = fp.interaction_rows([s])
            check("lost GPU time is excluded while measured zero contributes to the mean",
                  [r["gpu_ms"] for r in actions] == [None, 0.0, 12.0] and
                  fp.interaction_summary(actions)[0]["gpu_ms"] == 6.0 and "gpu lost" in fp.interaction_text(actions, [s]),
                  actions)
            tasks = [r for r in rows if r["kind"] == "long_task"]
            check("long-task window survives JSON row and text output",
                  [(r.get("window"), r["frame"]) for r in tasks] == [(7, 10), (8, 10)] and
                  all(f"LONGTASK window {w} frame 10" in fp.timeline_text(s, tasks) for w in (7, 8)), tasks)

    s = fp.Session("incidents")
    s.meta["mono0_epoch_ms"] = 1000
    keys = {"window": 7, "input_seq": 5}
    s.incidents = [dict({"incident.signature": "sig", "incident.detector": "input-latency"}, t0_ns=t, **keys)
                   for t in (10_000_001, 10_000_002, 20_000_001)]
    s.errors = [{"date": 1000 + date, "error": {"id": ident}, "context": {
        "signature": "sig", "detector": "input-latency", **keys, "window": window}}
        for ident, date, window in (("later", 20, 7), ("first", 10, 7), ("second", 10, 7), ("other window", 10, 8))]
    incidents = fp.incident_rows(s)
    check("repeated incident identities match one error per log by keys and RUM timestamp",
          [(r["rum_only"], r["rum_errors"]) for r in incidents] ==
          [(False, ["first"]), (False, ["second"]), (False, ["later"]), (True, ["other window"])], incidents)

    # R3: after a system sleep the sender re-anchors its dates (the session's clock stopped, the wall clock did
    # not), so a date no longer maps back through the session anchor; every event's context.mono_ns does.
    hour = 3_600_000
    s = fp.Session("slept")
    s.meta["mono0_epoch_ms"] = 1000
    s.incidents = [{"incident.kind": "perf", "incident.signature": "sig", "incident.detector": "remount",
                    "window": 7, "frame": 3, "t0_ns": 20_000_000, "rules_version": 1}]
    s.errors = [{"date": 1000 + 20 + hour, "error": {"id": "after sleep"}, "context": {
        "signature": "sig", "detector": "remount", "window": 7, "frame": 3, "mono_ns": 20_000_000}}]
    s.views = [{"date": 1000 + 5, "view": {"id": "v1", "name": "Home"}, "context": {"mono_ns": 5_000_000}},
               {"date": 1000 + 15 + hour, "view": {"id": "v2", "name": "Settings"}, "context": {"mono_ns": 15_000_000}}]
    s.long_tasks = [{"date": 1000 + 20 + hour, "context": {"window": 7, "frame": 3, "mono_ns": 20_000_000},
                     "long_task": {"duration": 60_000_000}}]
    joined = fp.incident_rows(s)
    rows = {r["kind"]: r["t_ns"] for r in fp.timeline_rows(s) if r["kind"] in ("long_task",)}
    views = [r["t_ns"] for r in fp.timeline_rows(s) if r["kind"] == "view"]
    check("after a sleep RUM events join and order on context.mono_ns, not on a re-anchored date",
          [(r["rum_only"], r["rum_errors"]) for r in joined] == [(False, ["after sleep"])] and
          views == [5_000_000, 15_000_000] and rows == {"long_task": 20_000_000} and
          s.duration_ns == 20_000_000, (joined, views, rows, s.duration_ns))
    # Review r1 (Codex 2, D3): a backward wall-clock step must not reverse pages or inputs; the order is the
    # session's own time (context.mono_ns), the date only for events sent without it.
    store = fp.Store()
    epoch = 1_796_000_000_000
    for kind in ("view", "action"):
        for i, date in ((1, epoch + 1000), (2, epoch - 8000)):
            store.add({"type": kind, "session": {"id": "stepped"}, "date": date,
                       kind: {"id": f"{kind}-{i}", "name": f"page-{i}", "type": "click"},
                       "context": {"mono_ns": i * 1_000_000_000, "input_seq": i}})
    stepped = store.find("stepped")
    stepped.finish()
    got = (stepped.page_names(), [r["input_seq"] for r in fp.interaction_rows([stepped])])
    check("views and actions keep session order across a backward wall-clock step", got == (["page-1", "page-2"], [1, 2]),
          got)
    # Claude NIT (D3): a log with no t0_ns maps its date through the session's first anchor, so after a sleep its
    # time is approximate, and the row says so.
    row = [r for r in fp.incident_rows(_dated_only_incident()) if r["incident"] == "hang"]
    check("an incident placed by its date alone is marked approximate",
          len(row) == 1 and row[0].get("approximate") is True and
          "~3600.000s" in fp.timeline_text(_dated_only_incident(), row) and
          all(r.get("approximate") is not True for r in fp.incident_rows(s)), row)
    check("rules_version is read from window logs and perf incidents (R4); unversioned logs read as 0",
          s.rules_versions == [1] and fp.Session("old").rules_versions == [] and
          (lambda o: (o.windows.append({"t0_ns": 0}), o.rules_versions)[1])(fp.Session("old")) == [0])


def _dated_only_incident():
    s = fp.Session("dated")
    s.meta["mono0_epoch_ms"] = 1000
    s.incidents = [{"incident.kind": "hang", "incident.signature": "h", "date": 1000 + 3_600_000}]
    return s


def phase_lower_bounds(records):
    """Where a record's outer phase holds less than the self time of the ops it ran, or a nested metric less than
    its ops' (review F3). From the decoded records alone: an op's self time is part of the one outer phase that ran
    it (a binding or shape in its phase's, a timer run or mail answer in timers and mail, an effect in build, input
    or timers and mail, which its entry does not tell apart)."""
    outer = {"Input": "input", "Build": "build", "Layout": "layout", "Paint": "paint", "Commit": "commit"}
    out = []
    for r in records:
        need, nested = defaultdict(int), defaultdict(int)
        for e in r["entries"]:
            phase, op = fp.PHASES[e["phase"]], fp.OPS[e["op"]]
            if op in ("TimerRun", "MailAnswer"):
                need["timers_mail"] += e["self_ns"]
            elif phase == "Effects":
                need["build+input+timers_mail"] += e["self_ns"]
            elif phase in outer:
                need[outer[phase]] += e["self_ns"]
            metric = {"Effect": "effects", "Binding": "bindings", "Shape": "shape"}.get(op)
            if metric:
                nested[metric] += e["self_ns"]
        for field, n in [*need.items(), *nested.items()]:
            have = sum(r["ui"][f] for f in field.split("+"))
            if have < n:
                out.append((r["frame"], field, have, n))
    return out


def trace_outside_frames(events, slack_us=1e-6):
    """The UI boxes of a Chrome trace that fall outside their frame's slice, and the renders that do not start
    at its end (review F2). Read from the trace alone: a frame slice opens each frame's run of UI-track boxes."""
    out, frame = [], None
    for e in events:
        if e.get("ph") != "X":
            continue
        if e.get("tid") == 1 and e["name"].startswith("frame "):
            frame = e
            continue
        if frame is None:
            continue
        start, end = frame["ts"], frame["ts"] + frame["dur"]
        if e.get("tid") == 1 and (e["ts"] < start - slack_us or e["ts"] + e["dur"] > end + slack_us):
            out.append((frame["name"], e["name"], e["ts"], e["ts"] + e["dur"], end))
        if e.get("tid") == 2 and e["name"] == "render" and abs(e["ts"] - end) > slack_us:
            out.append((frame["name"], "render", e["ts"], end))
    return out


def frames_resend_referee():
    store = fp.Store()
    for blob, names in (("batch A", None), ("batch B", None), ("empty", {"names": [[1, "first"]]}),
                        ("empty", {"names": [[2, "second"]]})):
        log = {"session_id": "resend", "window_index": 0, "kind": "frames", "blob": blob, "names": names}
        store.add(log)
        store.add(dict(log, _dd_id=blob + str(names)))
    return len(store.find("resend").frames_logs) == 4 and store.duplicates == 4


def names_collide_checks(check):
    """D392, D395 (review r1 finding 2): sites whose names print alike stay apart in every aggregation, because a
    path is keyed by its codes: a name holding `>`, two names clipped to one text, two bodies of one short name. A
    body is one row across sessions that numbered its site apart (class 47)."""
    def hx(n):
        return f"{n:016x}"

    s = fp.Session("collide")
    s.names.merge({"sites": [
        [2, 0, "A", hx(1), hx(11), "src/a.rs:1:1"], [3, 2, "B", hx(2), hx(12), "src/a.rs:2:1"],
        [4, 3, "C", hx(3), hx(13), "src/a.rs:3:1"], [5, 2, "B>C", hx(4), hx(14), "src/a.rs:4:1"],
        [6, 2, "x" * 253 + "…", hx(5), hx(15), "src/a.rs:5:1"], [7, 2, "x" * 253 + "…", hx(6), hx(16), "src/a.rs:6:1"],
        [8, 2, "card", hx(7), hx(17), "src/a.rs:7:1"], [9, 2, "card", hx(7), hx(18), "src/a.rs:8:1"],
        [10, 2, "row", hx(8), hx(19), "src/a.rs:9:1"], [11, 2, "row", hx(8), hx(20), "src/a.rs:9:1"]]})
    s.stacks = [{"page": fp.PAGE_NONE, "why": fp.why("Mount", 2), "phase": fp.PHASE["Build"], "op": fp.OP["Setup"],
                 "site": site, "count": 1, "unchanged": 0, "self_ns": 10, "max_ns": 10} for site in range(4, 12)]
    agg = fp.aggregate_stacks([s])
    check("sites printed alike stay apart: joined by >, clipped, one short name, one loop",
          len(agg) == 8 and all(a.count == 1 for a in agg.values()) and len({k[0] for k in agg}) == 8,
          sorted((str(k[0])[:12], a.count) for k, a in agg.items()))
    check("their printed paths still collide (the keys part them, not the text)",
          s.names.site(4) == "A>B>C" == str(s.names.site(5)) and s.names.site(4) != s.names.site(5))
    samples = fp.merge_samples(fp.samples_from_profiles([s]))
    check("flame stacks keep them apart too", len(samples) == 8, len(samples))
    check("bodies grouped in signatures: one kind with several codes",
          s.names.grouped_bodies() == [("card", hx(7), 2, ["src/a.rs:7:1", "src/a.rs:8:1"]),
                                       ("row", hx(8), 2, ["src/a.rs:9:1"])], s.names.grouped_bodies())
    old = fp.Names()
    old.merge({"sites": [[2, 0, "App"], [3, 2, "Row"], [4, 2, "Row"]]})
    check("a v3 row (no kind, no code) reads by its name", old.site(3) == old.site(4) == "App>Row")
    # Class 47 (D395): a session numbers its sites in mount order, a code is the same in every session. Two sessions
    # that mounted a router's two pages in swapped orders give one row per page.
    swapped = []
    for sid, (home, settings) in (("one", (2, 3)), ("two", (3, 2))):
        t = fp.Session(sid)
        t.names.merge({"sites": [[home, 0, "page", hx(30), hx(31), "src/r.rs:4:5"],
                                 [settings, 0, "page", hx(30), hx(32), "src/r.rs:4:5"]]})
        t.stacks = [{"page": fp.PAGE_NONE, "why": fp.why("Mount", site), "phase": fp.PHASE["Build"],
                     "op": fp.OP["Setup"], "site": site, "count": count, "unchanged": 0, "self_ns": 10,
                     "max_ns": 10} for site, count in ((home, 1), (settings, 5))]
        swapped.append(t)
    agg = fp.aggregate_stacks(swapped)
    check("one row per body across sessions that numbered its sites in swapped orders (class 47)",
          sorted(a.count for a in agg.values()) == [2, 10], sorted((str(k[0]), a.count) for k, a in agg.items()))


def selftest_obs():
    checks = []

    def check(name, ok, detail=""):
        checks.append((name, bool(ok), detail))

    frame_delta_checks(check)
    names_collide_checks(check)
    files = fixture_maker().build()
    stale = [name for name, text in files.items()
             if not (fp.FIXTURES / name).exists() or (fp.FIXTURES / name).read_text() != text]
    check("fixtures match the generator (deterministic)", not stale, f"stale: {stale}; run make-fixtures")
    seed = json.loads(files["seed.json"])
    data = ["--data", str(fp.FIXTURES)]
    store = fp.Store.load([fp.FIXTURES])
    a = store.find(seed["sessions"]["a"]["id"])
    b = store.find(seed["sessions"]["b"]["id"])
    check("two sessions, intake and API shapes", len(store.sessions) == 2)
    check("no decode problems", not a.problems and not b.problems, a.problems + b.problems)
    check("frames joined across logs", len(a.records) > 100 and len(b.records) > 50, (len(a.records), len(b.records)))
    short = [(s.id[:8], *v) for s in (a, b) for v in phase_lower_bounds(s.records.values())]
    check("each frame's outer phases and nested metrics hold at least their ops' self time (F3)", not short,
          short[:3])
    check("session meta from the session log", a.anchor_ms and b.os == "windows" and a.interval_ns == 16_666_667)
    rules = fixture_maker().RULES_VERSION
    check("window logs and perf incidents name one rules version (R4), in both shapes",
          a.rules_versions == [rules] and b.rules_versions == [rules] and
          all(r["rules_versions"] == [rules] for r in fp.sessions_rows(store)), (a.rules_versions, b.rules_versions))
    lines = fp.sessions_text(store).splitlines()
    check("sessions text always shows each session's rules version (Codex NIT)",
          "rules" in lines[0].split() and all(line.split()[-1] == str(rules) for line in lines[2:4]), lines[:4])
    rust_rules = re.search(r"RULES_VERSION: u64 = (\d+);", (ROOT / "crates/gui-telemetry/src/incidents.rs").read_text())
    check("the fixtures' rules version is gui-telemetry's",
          rust_rules and int(rust_rules[1]) == fixture_maker().RULES_VERSION == a.rules_versions[-1], rust_rules)

    # Byte round trips of the wire formats.
    ok = True
    for session in (a, b):
        for log in session.frames_logs + session.windows:
            for key, decode, encode in (("blob", fp.decode_frames, lambda x: fp.encode_frames(*x)),
                                        ("profile", fp.decode_profile, fp.encode_profile)):
                if fp.dig(log, key) is None:
                    continue
                raw = fp.blob_in(fp.dig(log, key))
                ok &= encode(decode(raw)) == raw
    check("frames and profile blobs re-encode byte for byte", ok)
    for name, wire in (("truncated", zlib.compress(b"\x01\x00")[:-1]),
                       ("trailing", zlib.compress(b"\x01\x00") + b"\x00")):
        try:
            fp.blob_in(base64.b85encode(wire, pad=False).decode("ascii"))
            rejected = False
        except fp.FormatError as error:
            rejected = name in str(error)
        check(f"blob rejects {name} zlib bytes", rejected)

    text, _ = run(["sessions", *data])
    check("sessions lists both", a.id[:8] in text and b.id[:8] in text and "perf:scroll-row-work" in text, text)

    text, _ = run(["timeline", a.id[:8], *data, "--from", "29", "--to", "33"])
    check("timeline joins an action to its frame record", "ACTION  scroll" in text and "(frame)" in text, text[:400])
    check("timeline shows the incident and the detector bit", "INCIDENT perf scroll-row-work" in text and
          "DETECT scroll-row-work" in text)
    rows = fp.timeline_rows(a)
    check("timeline has views per page", [r["page"] for r in rows if r["kind"] == "view"] ==
          ["App>Sidebar>HomePage", "App>Sidebar>AppDataPage"])

    def key(row):
        return row["site"], row["why"], row["phase"], row["op"]
    text, _ = run(["rank", *data, "--limit", "5"])
    scroll = next(d for d in seed["defects"] if d["key"] == "scroll")
    relayout = next(d for d in seed["defects"] if d["key"] == "relayout")
    top = fp.rank_rows([a], "waste", limit=1)[0]
    check("rank of session a puts the per-row reshape first", key(top) == key(scroll), top)
    top = fp.rank_rows(store.select([]), "waste", limit=1)[0]
    check("rank across sessions puts the relayout (in both) first", key(top) == key(relayout) and
          top["sessions"] == 2, top)
    check("rank prints shares", "waste%" in text and scroll["site"] in text)

    for label, session in (("a", a), ("b", b)):
        text, _ = run(["explain", session.id[:8], *data])
        for defect in [d for d in seed["defects"] if d["session"] == label]:
            line = (f"DEFECT {defect['finding']}: {defect['site']} | why {defect['why']} | phase {defect['phase']}"
                    f" | op {defect['op']}")
            check(f"explain {label} names {defect['name']}", line in text, line)
        for defect in [d for d in seed["absent"] if d["session"] == label]:
            check(f"explain {label} does not invent {defect['name']}",
                  f"DEFECT {defect['finding']}: {defect['site']}" not in text)
        check(f"explain {label} has every section", all(h in text for h in (
            "== Detector incidents", "== Findings", "== What ran, by why", "== Did it change anything",
            "== Top waste with component paths", "== Pages")))
    text, _ = run(["explain", a.id[:8], *data, "--at", "31"])
    check("explain --at scopes to the scroll window", "scope: window 3" in text and
          f"DEFECT per-row-scroll: {scroll['site']}" in text and "DEFECT remount" not in text, text[:600])

    check("referee passes on the fixtures", not referee(store, seed), referee(store, seed))
    broken = fp.Store.load([fp.FIXTURES])
    for session in broken.sessions.values():
        whys = [s["why"] for s in session.stacks]
        for s, w in zip(session.stacks, whys[1:] + whys[:1]):
            s["why"] = w
        for r in session.records.values():
            for e in r["entries"]:
                e["why"] = fp.why("Engine", 9)
    check("referee fails with whys scrambled", referee(broken, seed))
    zeroed = fp.Store.load([fp.FIXTURES])
    for session in zeroed.sessions.values():
        for s in session.stacks:
            s["site"] = 0
        for r in session.records.values():
            for e in r["entries"]:
                e["site"] = 0
    check("referee fails with sites zeroed", referee(zeroed, seed))

    out = fp.CACHE / "selftest"
    text, written = run(["flame", a.id[:8], *data, "--format", "all", "--out", str(out / "a")])
    paths = {p.name.split(".", 1)[1]: p for p, _ in written}
    samples = fp.samples_from_profiles([a])
    decoded = fp.from_pprof(paths["pb.gz"].read_bytes())
    check("pprof sample types", [t for t, _ in decoded["types"]] == [t for t, _ in fp.SAMPLE_TYPES])
    check("pprof round trip keeps totals", fp.totals(decoded["samples"]) == fp.totals(samples),
          (fp.totals(decoded["samples"]), fp.totals(samples)))
    check("pprof round trip keeps every stack and label",
          sorted((n, tuple(sorted(v.items())), tuple(sorted(lb.items()))) for n, v, lb in decoded["samples"]) ==
          sorted((n, tuple(sorted(v.items())), tuple(sorted(lb.items()))) for n, v, lb in samples))
    for defect in [d for d in seed["defects"] if d["session"] == "a"]:
        kind = "self" if defect["op"] in fp.TIMED_OPS else "ops"
        under = [(n, v) for n, v, _ in decoded["samples"]
                 if n[0] == defect["why"] and n[1] == f"phase:{defect['phase']}"]
        mine = sum(v[kind] for n, v in under if ">".join(n[2:-1]) == defect["site"])
        whole = sum(v[kind] for _, v in under)
        check(f"flame: {defect['name']} box holds >= 50% of its phase", whole and 2 * mine >= whole,
              (mine, whole))
    doc = json.loads(paths["speedscope.json"].read_text())
    frames = len(doc["shared"]["frames"])
    check("speedscope is well formed", all(0 <= i < frames for p in doc["profiles"] for st in p["samples"] for i in st)
          and sum(doc["profiles"][0]["weights"]) == fp.totals(samples)["self"])
    trace = json.loads(paths["trace.json"].read_text())["traceEvents"]
    check("trace has UI, render and GPU tracks, inputs and incidents", {e.get("tid") for e in trace} >= {1, 2, 3} and
          any(e["name"].startswith("input scroll") for e in trace) and
          any(e["name"].startswith("incident perf") for e in trace) and
          any(e.get("args", {}).get("synthetic") for e in trace))
    check("trace: every UI box ends inside its frame slice, and render starts at its end",
          not trace_outside_frames(trace), trace_outside_frames(trace)[:3])
    # Review F2: a binding nested in build lies inside build, not after it (build 10 us, bindings 4, commit 1).
    nested = dict(frame=1, commit=1, page=1, cause_bits=0, detectors=0, jank=0, missed_vblanks=0, t0_ns=0,
                  render_ns=1000, gpu_ns=0, shown_ns=0, entries=[], ui=dict.fromkeys(fp.UI_FIELDS, 0))
    nested["ui"].update(build=10_000, bindings=4_000, effects=2_000, shape=1_000, layout=3_000, commit=1_000)
    plain = types.SimpleNamespace(id="selftest", service="app", version="1", names=types.SimpleNamespace(page=str))
    nested_trace = fp.to_trace(plain, [nested])["traceEvents"]
    check("trace: nested effects, bindings and shape take no time of their own on the UI track",
          not trace_outside_frames(nested_trace), trace_outside_frames(nested_trace))
    text, written = run(["flame", a.id[:8], *data, "--page", "AppDataPage", "--interaction", "click",
                         "--format", "pprof", "--out", str(out / "a-click")])
    clicked = fp.from_pprof(written[0][0].read_bytes())
    check("per-interaction flame labels frames with the input",
          clicked["samples"] and all(lb.get("interaction", "").startswith("click#") and "frame" in lb
                                     for _, _, lb in clicked["samples"]))
    if shutil.which("go"):
        result = subprocess.run(["go", "tool", "pprof", "-top", "-symbolize=none", "-sample_index=self",
                                 str(paths["pb.gz"])], capture_output=True, text=True, timeout=300)
        check("go tool pprof opens the profile", result.returncode == 0 and "op:Shape" in result.stdout,
              result.stderr[-400:])
        result = subprocess.run(["go", "tool", "pprof", "-top", "-symbolize=none", "-tagfocus", "page=App>Sidebar>HomePage",
                                 str(paths["pb.gz"])], capture_output=True, text=True, timeout=300)
        check("go tool pprof filters by page tag", result.returncode == 0 and "Card" in result.stdout
              and "FileList" not in result.stdout, result.stdout[-400:] + result.stderr[-400:])
    else:
        check("go tool pprof opens the profile (skipped: no go)", True)

    text, (paths, rows) = run(["diff", "diskcleaner@0.3.0", "diskcleaner@0.3.1", *data, "--out", str(out / "ab")])
    check("diff: the fixed per-row reshape is the top mover", rows and rows[0]["site"] == scroll["site"] and
          rows[0]["op"] == "op:Shape"[3:] and rows[0]["d_self"] < 0, rows[:1])
    neg = fp.from_pprof(paths["diff"].read_bytes())
    check("diff pprof carries the negated base", any(lb.get("pprof::base") == "true" and v["self"] < 0
                                                     for _, v, lb in neg["samples"]))
    if shutil.which("go"):
        result = subprocess.run(["go", "tool", "pprof", "-top", "-symbolize=none", "-diff_base", str(paths["base"]),
                                 str(paths["new"])], capture_output=True, text=True, timeout=300)
        check("go tool pprof -diff_base opens the pair", result.returncode == 0, result.stderr[-400:])

    text, _ = run(["interaction", *data])
    summary = {r["input"]: r for r in fp.interaction_summary(fp.interaction_rows(store.select([])))}
    check("interaction covers click, key and scroll", {"click", "key", "scroll"} <= set(summary), summary.keys())
    check("interaction breaks down a recorded click", "queue" in text and "input-to-shown" in text and
          summary["click"]["with_record"] >= 1, text[:500])

    review_r2(check, store, seed, a, b, samples, decoded)
    for spec in seed["sessions"].values():
        for name, ok in present_referee(run, data, spec["id"], spec):
            check(f"{spec['id'][:8]} {name}", ok)
    present_rejections(check)
    round2_repros(check)
    check("resent frames batches and name spills dedupe by both payload digests", frames_resend_referee())
    adr = ROOT / "docs/adr/0051-field-data-explains-every-frame.md"
    check("ADR specifies the frames resend key including both payload digests",
          "(`session_id`, `kind`, `window_index`, digest of `blob`, digest of `names`)" in adr.read_text())
    _, trace_files = run(["flame", a.id, *data, "--interaction", "key", "--format", "trace",
                          "--out", str(out / "a-key")])
    slices = json.loads(trace_files[0][0].read_text())["traceEvents"]
    counts = Counter((e["name"], e["ts"]) for e in slices if e["name"].startswith("frame "))
    check("interaction trace emits one slice per frame, even for two matching inputs",
          sum(counts.values()) == len(counts) and any(name == f"frame {seed['sessions']['a']['sparse']['frame']}"
                                                     for name, _ in counts), counts)

    from unittest.mock import patch

    decode_frames = fp.decode_frames

    def drop_gesture_flag(raw):
        records, presents, window = decode_frames(raw)
        for p in presents:
            p["flags"] &= ~64
        return records, presents, window

    with patch.object(fp, "decode_frames", drop_gesture_flag):
        answers = present_referee(run, data, a.id, seed["sessions"]["a"])
    check("CLI referee fails when the decoder drops present flag 64",
          [name for name, ok in answers if not ok] == ["flag 64 reports gesture latency through timeline and explain"],
          answers)
    with patch.object(fp, "PRESENT_ESTIMATED", 0):
        answers = present_referee(run, data, a.id, seed["sessions"]["a"])
    check("CLI referee fails when the reader drops present flag 8",
          [name for name, ok in answers if not ok] == [
              "timeline present preserves estimated shown-by", "interaction action preserves estimated shown-by",
              "timeline action preserves estimated shown-by"], answers)

    import field_dd as dd

    configured = "b4c374e4-fe70-4168-adae-e26563ef9138"
    config = {"env": {dd.RUM_APPLICATION_KEY: configured}, "dotenv": {}}
    try:
        dd.rum_query("*", dd.SHARED_RUM_APPLICATION, **config)
    except dd.DatadogError as error:
        check("RUM query itself enforces the configured application", dd.RUM_APPLICATION_KEY in str(error) and
              dd.rum_query("*", **config) == f"@application.id:{configured}")
    else:
        check("RUM query itself enforces the configured application", False)
    with patch.object(dd, "SHARED_RUM_APPLICATION", None):
        try:
            dd.rum_query("*", env={}, dotenv={})
        except dd.DatadogError as error:
            check("RUM query refuses cleanly with no configured application", dd.RUM_APPLICATION_KEY in str(error))
        else:
            check("RUM query refuses cleanly with no configured application", False)

    checks += conformance()
    with patch(__name__ + ".GUI_PROFILE", fp.FIXTURES / "absent-profile.rs"):
        missing_layout = conformance()
    check("layout conformance fails when its Rust source is missing", any(not ok for _, ok, _ in missing_layout))

    failed = [c for c in checks if not c[1]]
    for name, ok, detail in checks:
        print(f"{'ok  ' if ok else 'FAIL'} {name}" + ("" if ok else f"\n     {str(detail)[:800]}"))
    print(f"selftest-obs: {len(checks) - len(failed)}/{len(checks)} passed")
    return 1 if failed else 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    collect = sub.add_parser("triage", help="ADR-0040: merge field-report indexes")
    collect.add_argument("directories", type=Path, nargs="+")
    collect.add_argument("--output", type=Path, default=ROOT / "docs/field-issues.tsv")
    sub.add_parser("selftest", help="ADR-0040 triage self-test")

    def data(p, json_flag=True):
        p.add_argument("--data", action="append", type=Path, help="files or directories (default field-cache/)")
        if json_flag:
            p.add_argument("--json", action="store_true", help="machine-readable output")
        return p

    p = sub.add_parser("pull", help="Datadog logs and RUM for a service into field-cache/ (tools/field_dd.py)")
    p.add_argument("--service", required=True)
    p.add_argument("--query", default="", help="extra Datadog query terms")
    p.add_argument("--from", dest="start", default="now-1d")
    p.add_argument("--to", dest="end", default="now")
    p.add_argument("--max", type=int, default=None)
    p.add_argument("--application", default=None, help="RUM application id (default from the environment)")
    data(sub.add_parser("sessions", help="sessions with app, version, OS, duration, frames, pages, incidents"))
    p = data(sub.add_parser("timeline", help="views, windows, frames, presents, actions and incidents of one session, joined"))
    p.add_argument("session")
    p.add_argument("--from", dest="start", type=float, help="seconds since session start")
    p.add_argument("--to", dest="end", type=float)
    p.add_argument("--kinds", help="comma list of view,window,frame,present,action,incident,long_task")
    p = data(sub.add_parser("rank", help="site x why x phase x op ranked across sessions"))
    p.add_argument("sessions", nargs="*", help="session id prefixes, service or service@version (default all)")
    p.add_argument("--by", choices=sorted(fp.RANK_KEYS), default="waste")
    page_help = "declared page label or full identity (use =IDENTITY for an exact selection)"
    p.add_argument("--page", help=page_help)
    p.add_argument("--limit", type=int, default=20)
    p = data(sub.add_parser("flame", help="pprof, speedscope and Chrome trace exports"), json_flag=False)
    p.add_argument("sessions", nargs="*")
    p.add_argument("--page", help=page_help)
    p.add_argument("--interaction", help="an input_seq or an input kind (click, key, scroll, ...)")
    p.add_argument("--frames", action="store_true", help="from the sent frame records instead of window profiles")
    p.add_argument("--window", type=int, help="one 10 s window")
    p.add_argument("--type", choices=sorted(fp.TYPE_ALIASES), default="time", help="speedscope sample type")
    p.add_argument("--format", choices=("pprof", "speedscope", "trace", "all"), default="all")
    p.add_argument("--out", help="output path prefix (default field-cache/out/<label>)")
    p = data(sub.add_parser("diff", help="differential profile A -> B and the top movers"))
    p.add_argument("a", help="session id prefix or service@version")
    p.add_argument("b")
    p.add_argument("--per-kframes", action="store_true", help="normalise both sides to 1,000 frames")
    p.add_argument("--type", choices=sorted(fp.TYPE_ALIASES), default="time")
    p.add_argument("--limit", type=int, default=15)
    p.add_argument("--out")
    p = data(sub.add_parser("interaction", help="input-to-shown breakdown per input kind"))
    p.add_argument("sessions", nargs="*")
    p = data(sub.add_parser("explain", help="the report an agent reads"))
    p.add_argument("session")
    p.add_argument("--at", help="seconds since session start, or f<frame>")
    p.add_argument("--limit", type=int, default=10)
    sub.add_parser("make-fixtures", help="regenerate tools/fixtures/field/")
    sub.add_parser("selftest-obs", help="every investigator command on the fixtures, offline")
    args = parser.parse_args(argv)
    commands = {
        "pull": cmd_pull, "sessions": cmd_sessions, "timeline": cmd_timeline, "rank": cmd_rank, "flame": cmd_flame,
        "diff": cmd_diff, "interaction": cmd_interaction, "explain": cmd_explain, "make-fixtures": cmd_make_fixtures,
    }
    if args.command == "selftest":
        selftest()
    elif args.command == "triage":
        triage(args.directories, args.output)
    elif args.command == "selftest-obs":
        return selftest_obs()
    else:
        try:
            return commands[args.command](args)
        except (Failure, LookupError, fp.FormatError) as error:
            if argv is not None:
                raise
            print(f"error: {error}", file=sys.stderr)
            return 2
    return 0


if __name__ == "__main__":
    status = main()
    sys.exit(status if isinstance(status, int) else 0)
