#!/usr/bin/env python3
"""Capture, compare and reduce trusted headless Session scripts. See docs/incidents.md."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys

ACTIONS = set("click hover leave down up drag wheel type press activate focus setvalue set frame wait rest size insets reveal".split())
QUERIES = set("observe node at tree a11y find components signal signals graph diagnose why why-not explain inspect verify what-if minimize bisect history rewind diff".split())
OBS = re.compile(r"^observation (frame=\d+ size=\d+x\d+ rgba=[0-9a-f]{16} tree=[0-9a-f]{16} signals=[0-9a-f]{16} writes=\d+ chunks=\d+ damage=\d+)$", re.M)


def command(line, allowed):
    if (not isinstance(line, str) or len(line) > 4096 or not line.isprintable()
            or line.partition(" ")[0] not in allowed or line != line.strip()):
        raise ValueError("unsupported command or malformed single line")
    return line


def validate(doc):
    if not isinstance(doc, dict) or doc.get("version") != 1:
        raise ValueError("unknown incident format")
    if not isinstance(doc.get("page"), str) or not re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_.-]*", doc["page"]):
        raise ValueError("invalid page")
    if not isinstance(doc.get("steps"), list) or len(doc["steps"]) > 256:
        raise ValueError("use up to 256 actions")
    for step in doc["steps"]:
        command(step, ACTIONS)
    return command(doc.get("query"), QUERIES)


def read(path, summary=False):
    if path.stat().st_size > 16 * 1024 * 1024:
        raise ValueError("incident too large")
    doc = json.loads(path.read_text())
    if not isinstance(doc, dict) or not isinstance(doc.get("samples"), list) or not all(
            isinstance(s, dict) for s in doc["samples"]):
        raise ValueError("invalid incident samples")
    if doc.get("redacted") is True:
        if summary:
            return doc
        raise ValueError("fingerprints only, no script to replay")
    validate(doc)
    if not isinstance(doc.get("answer"), str) or not isinstance(doc.get("samples"), list) or len(doc["samples"]) != len(doc["steps"]) + 1:
        raise ValueError("missing incident evidence")
    return doc


def save(path, doc):
    data = json.dumps(doc, ensure_ascii=False, indent=2).encode()
    if len(data) > 16 * 1024 * 1024:
        raise ValueError("incident too large")
    path.parent.mkdir(parents=True, exist_ok=True)
    with os.fdopen(os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "wb") as out:
        out.write(data)


def run(program, doc):
    query = validate(doc)
    lines = ["observe", "checkpoint", "flight start 120"]
    for step in doc["steps"]:
        lines.extend((step, "observe"))
    lines.append(query)
    # Never execute a path from the artifact. Input goes through the same
    # command parser as interactive inspection, with no shell or file verbs.
    result = subprocess.run([program.resolve(strict=True), "--inspect", doc["page"]],
                            input="\n".join(lines) + "\n", capture_output=True,
                            text=True, timeout=90, env={**os.environ, "GUI_COLD_CHECK": "1"})
    before, marker, answer = result.stdout.rpartition("> " + query + "\n")
    if not marker:
        raise RuntimeError(f"inspector stopped ({result.returncode}): {result.stderr[-400:]}")
    samples = [dict(token.split("=", 1) for token in row.split()) for row in OBS.findall(before)]
    if len(samples) != len(doc["steps"]) + 1:
        raise RuntimeError("missing or ambiguous observations")
    # A failed diagnostic is useful evidence. A rejected action invalidates
    # the prefix, even if the final query would have returned the same text.
    if re.search(r"^error: ", before, re.M):
        raise Rejected("an action was rejected")
    if result.returncode and not (result.returncode == 1 and answer.startswith("error: ")):
        raise RuntimeError(f"inspector stopped ({result.returncode}): {result.stderr[-400:]}")
    return dict(version=1, page=doc["page"], steps=doc["steps"], query=query,
                samples=samples, answer=answer.rstrip(), host=platform.platform())


class Rejected(ValueError):
    """A candidate lost an input precondition."""


def compare(a, b):
    for i, (old, new) in enumerate(zip(a["samples"], b["samples"])):
        if old != new:
            return f"first differing observation at step {i}: {old} -> {new}"
    if len(a["samples"]) != len(b["samples"]):
        return "different observation counts"
    if a["answer"] != b["answer"]:
        return f"query differs: {a['answer']} -> {b['answer']}"
    return None


def reduce_case(doc, execute, budget):
    # A deletion can invalidate an earlier failed deletion. Restart the
    # single-event pass on every success. Timeouts and crashes are not hits.
    best = execute(doc)
    mismatch = compare(doc, best)
    if mismatch:
        raise ValueError("unstable baseline: " + mismatch)
    trials = 0
    width = len(best["steps"])
    while width:
        steps = best["steps"]
        for start in range(0, len(steps), width):
            if trials >= budget:
                raise ValueError("trial budget reached, minimality unverified")
            trials += 1
            try:
                candidate = execute(dict(best, steps=steps[:start] + steps[start + width:]))
            except Rejected:
                continue
            except (RuntimeError, subprocess.TimeoutExpired) as error:
                raise ValueError(f"unresolved trial {trials} with {len(steps)} actions remaining: {error}") from error
            if candidate["answer"] == doc["answer"]:
                best = candidate
                width = min(width, len(best["steps"]))
                break
        else:
            width //= 2
    if compare(best, execute(best)):
        raise ValueError("reduced case is unstable")
    return best, trials


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--program", type=Path, help="trusted executable accepting --inspect PAGE")
    sub = p.add_subparsers(dest="action", required=True)
    for name in ("capture", "diagnose", "replay", "what-if", "minimize", "assert"):
        subp = sub.add_parser(name)
        subp.add_argument("incident", type=Path)
        if name == "assert":
            subp.add_argument("--expect", required=True, help="exact corrected query answer")
        if name == "capture":
            subp.add_argument("page")
            subp.add_argument("--query", required=True)
            subp.add_argument("--include-content", action="store_true")
        if name in ("capture", "what-if"):
            subp.add_argument("-e", dest="steps", action="append", default=[])
        if name == "what-if":
            subp.add_argument("--at", type=int)
            subp.add_argument("--query")
            subp.add_argument("--delay", type=int, help="advance virtual milliseconds before the inserted actions")
        if name == "minimize":
            subp.add_argument("output", type=Path)
            subp.add_argument("--budget", type=int, default=64)
    args = p.parse_args()
    if args.action == "diagnose":
        print(json.dumps(read(args.incident, summary=True), ensure_ascii=False, indent=2))
        return
    if not args.program:
        p.error("supply --program before the command")
    def execute(doc):
        return run(args.program, doc)
    if args.action == "capture":
        doc = execute(dict(version=1, page=args.page, steps=args.steps, query=args.query))
        if args.include_content:
            save(args.incident, doc)
            print(doc["answer"])
        else:
            save(args.incident, dict(version=1, redacted=True, samples=doc["samples"]))
            print("Saved fingerprints only. Replay requires --include-content.")
        return
    doc = read(args.incident)
    if args.action == "assert":
        if execute(doc)["answer"] != args.expect:
            raise ValueError("unexpected regression query answer")
        print("regression assertion passed")
        return
    if args.action == "minimize":
        best, trials = reduce_case(doc, execute, args.budget)
        save(args.output, best)
        print(f"{len(doc['steps'])} -> {len(best['steps'])} actions, {trials} deletion trials")
        return
    baseline = execute(doc)
    mismatch = compare(doc, baseline)
    if mismatch:
        raise ValueError(mismatch)
    if args.action == "replay":
        print("observations and exact answer matched")
        return
    steps = doc["steps"]
    i = len(steps) if args.at is None else args.at
    if not 0 <= i <= len(steps):
        p.error("--at must be a prefix length")
    extra = args.steps
    if args.delay is not None:
        if not 0 <= args.delay <= 30000:
            p.error("--delay must be 0..30000")
        extra = [f"wait {args.delay}", *extra]
    query = args.query or doc["query"]
    if query != doc["query"]:
        baseline = execute(dict(doc, query=query))
    branch = execute(dict(doc, steps=steps[:i] + extra + steps[i:], query=query))
    if baseline["samples"][:i+1] != branch["samples"][:i+1]:
        raise ValueError("prefix diverged before intervention")
    for name, result in (("baseline", baseline), ("branch", branch)):
        print(name, result["samples"][-1], result["answer"])


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, ValueError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
