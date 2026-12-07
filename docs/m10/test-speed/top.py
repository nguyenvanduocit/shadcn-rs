"""Slowest tests and totals from a libtest `--format json --report-time` log.

Usage: python3 -I top.py <log.json> [N]
"""

import json
import sys

path = sys.argv[1]
n = int(sys.argv[2]) if len(sys.argv) > 2 else 30
times = {}
results = {}
for line in open(path, encoding="utf-8", errors="replace"):
    line = line.strip()
    if not line.startswith("{"):
        continue
    try:
        ev = json.loads(line)
    except json.JSONDecodeError:
        continue
    if ev.get("type") == "test" and ev.get("event") in ("ok", "failed", "ignored", "timeout"):
        results[ev["name"]] = ev["event"]
        if "exec_time" in ev:
            times[ev["name"]] = float(ev["exec_time"])
    if ev.get("type") == "suite" and ev.get("event") in ("ok", "failed"):
        print(f"suite {ev['event']}: passed={ev.get('passed')} failed={ev.get('failed')} "
              f"ignored={ev.get('ignored')} exec_time={ev.get('exec_time')}")
total = sum(times.values())
print(f"tests={len(results)} sum_of_test_time={total:.1f}s")
counts = {}
for v in results.values():
    counts[v] = counts.get(v, 0) + 1
print("events:", counts)
print("failed:", sorted(k for k, v in results.items() if v == "failed"))
top = sorted(times.items(), key=lambda kv: -kv[1])[:n]
share = sum(t for _, t in top)
print(f"top {n} take {share:.1f}s ({100 * share / max(total, 1e-9):.0f}% of the sum)")
for name, t in top:
    print(f"{t:8.2f}s  {name}")
