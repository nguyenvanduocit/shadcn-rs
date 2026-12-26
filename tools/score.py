#!/usr/bin/env python3
"""Release scoreboard (D111, D115): one command, one row per checkpoint, ratchets that only move one way.

    python3 tools/score.py                 # the board: static counts + latest verdict/bench files + readiness, ~1 s
    python3 tools/score.py --flows         # also run the composition flows (crates/shadcn/tests/flow_*.rs), plain + cold
    python3 tools/score.py --measure       # also run the measure harnesses in tools/measures.txt (release build)
    python3 tools/score.py --measure --only GUI-SPAN  # select by command's agent label, Cargo target or test name
    python3 tools/score.py --test-measure-parser      # run the measure parser and ratchet fixtures
    python3 tools/score.py --mono          # collect shadcn mono-stats for GATE, K8 or RELEASE
    python3 tools/score.py --test-mono     # run the mono parser and ratchet fixtures
    python3 tools/score.py --skip-shape REASON        # leave out the design shape test (tools/check.sh decides when)
    python3 tools/score.py --write --note "PORT-form done"   # append the row to docs/m10/score.tsv
    python3 tools/score.py --family form   # that family's legacy sites as file:line (a port task's to-do)

The criteria and why each exists are in docs/release-standard.md. In short:
  * legacy sites      only go down; a family is ported at 0; K8 starts at 0.
  * tests             the number of #[test] functions only goes up or stays (a port must not drop assertions).
  * flows             composition scenarios pass, plain and with GUI_COLD_CHECK=1 (only go up).
  * measures          deterministic counts per interaction from `<NAME>-MEASURE <case>: key value ...` lines.
                      setups/unmounts/bindings and layout_calls/layout_misses/overflow_walk going up is a REGRESS
                      (remount, lost state, per-row work); a key with no earlier row is recorded, not compared;
                      alloc/frame_alloc/bytes more than +20% is a WARN. Timings (instr) are recorded only.
  * verdict           never below crates/shadcn/verdict/floor.tsv (run.sh enforces per demo).
  * bench             p95/allocations from the latest bench.json, recorded; +20% is a WARN (D114), never a gate
                      until release; timings only count when taken on a quiet machine.
  * process           rounds and days per finished critical task, so a heavy process shows as a number.
It never runs bench or verdict itself (heavy, need a quiet machine); it reads their latest output and its age.
"""
from __future__ import annotations

import json
import os
import re
import shlex
import signal
import subprocess
import sys
import time
from decimal import Decimal
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TSV = ROOT / "docs" / "m10" / "score.tsv"
MEASURES_TSV = ROOT / "docs" / "m10" / "measures.tsv"
MEASURES_CMDS = ROOT / "tools" / "measures.txt"
# This agent's target directory (tools/bin/target-dir, D237), where verdict and bench write their reports.
TARGET = Path(os.environ.get("CARGO_TARGET_DIR") or subprocess.run(
    [str(ROOT / "tools" / "bin" / "target-dir")], capture_output=True, text=True, check=True).stdout.strip())
WARN = 0.20

# Family of each component file (crates/shadcn/src and crates/primitives/src), from the port plan (D113).
FAMILIES = {
    "slice": "tabs select listbox command",
    "base": "collection roving typeahead selection presence popper hover keymap direction context relation filter "
            "availability label separator visually_hidden aspect_ratio avatar progress button button_group badge "
            "card alert skeleton spinner kbd empty item marker shimmer design theme lib",
    "form": "checkbox switch radio_group slider toggle toggle_group number_field number_format input_otp pin_input "
            "tags_input combobox autocomplete form date date_field date_picker time_field input textarea field "
            "input_group native_select",
    "overlay": "dialog alert_dialog drawer popover hover_card tooltip toast sheet sonner",
    "menu": "menu dropdown_menu context_menu menubar navigation_menu toolbar",
    "data": "accordion collapsible calendar range_calendar carousel pagination stepper splitter scroll_area tree "
            "table sidebar breadcrumb resizable",
    "content": "chart code_block message message_scroller bubble attachment questionnaire trace",
}
FAMILY_OF = {stem: fam for fam, stems in FAMILIES.items() for stem in stems.split()}
# Test files of crates/{primitives,shadcn}/tests a family ports with its components; the rest go to PORT-rest.
FAMILY_TESTS = {"structure": "data", "blocks": "base", "form_controls": "form", "select_lists": "form", "form_time_field": "form",
                "overlays": "overlay", "menus": "menu", "menus_direction": "menu", "dates": "data", "slice": "slice"}

# The K8 deletion list (plan, K8 row) as call-site patterns. Definitions are skipped (SKIP).
LEGACY = [
    ("component(props, setup)", re.compile(r"(?<![\w:.])component\((?!\s*(move\s*)?\|\|)(?!\))")),
    ("gui::component(props,…)", re.compile(r"gui::component\((?!\s*(move\s*)?\|\|)")),
    ("use_model(props, …)", re.compile(r"(?<!once::)(?<![\w])use_model\(\s*[\w.]+\s*,")),
    ("UseModel<P, T>", re.compile(r"\bUseModel<\s*[\w:]+\s*,")),
    ("Ctx<P>", re.compile(r"\bCtx<")),
    ("PartProps/Part", re.compile(r"\bPartProps\b|\bimpl\s+Part\b")),
    ("on_updated", re.compile(r"\bon_updated\(")),
    ("Rendered/Why/take_rendered", re.compile(r"\btake_rendered\(|\bRendered\b|\bWhy::|\bis_cold_render\(")),
    ("Element::Component", re.compile(r"Element::Component\b")),
]
ONCE = re.compile(r"once::component\(|once::use_model\(")
TEST_ATTR = re.compile(r"^\s*#\[test\]")
SKIP = ("crates/gui/src/component.rs", "crates/gui/src/component/", "crates/shadcn/src/part.rs")
# Terse libtest output can put the previous test's progress dot on this line.
MEASURE_LINE = re.compile(r"^\.*([\w-]+)-MEASURE (.+?): (.*)$")
# Structural counts: any rise is a REGRESS. The layout keys (ADR-0042, D125) are schedule-independent by
# ADR-0039's invariant; a LAYOUT-MEASURE harness asserts that itself before it prints.
EXACT = (
    "setups", "unmounts", "bindings", "layout_calls", "layout_misses", "overflow_walk", "ui_frames", "sticky_writes",
    "owner_runs", "handle_visits", "list_steps", "plan_visits",
)
FRAME_EXACT = (
    "placed", "hit_visits", "walk_visits", "insert_walk_visits",
    "offset_writes", "access_sent", "rebases",
    "prop_writes", "chunks_recorded", "table_walks", "interest_moves", "resolve_visits", "anchored_placed",
)
MONO_EXACT = ("mounts", "store_calls")  # GUI-MONO-ROWS: store_calls = 1 + mounts
# FIELD-OBS-MEASURE (D300, D309), scoped to that harness: any rise of the zero keys is a REGRESS; the op
# counts are sized, and exact on the steady idle case, where SIZED's old > 0 guard would let 0 -> N through.
FIELD_EXACT = ("field_alloc", "idle_wakeups", "dropped_blocks")
FIELD_SIZED = ("timed_ops", "tally_touches")
MONO_KEYS = ("mono_inst", "mono_size", "mono_own", "mono_amp")
SIZED = ("alloc", "frame_alloc", "bytes", "resolve_us")  # noisy across code changes: +20% is a WARN


def sh(*cmd: str, env: dict | None = None) -> tuple[int, str]:
    p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, env={**os.environ, **(env or {})})
    return p.returncode, p.stdout + p.stderr


def bucket(rel: str) -> str:
    parts = rel.split("/")
    if len(parts) >= 4 and parts[0] == "crates" and parts[1] in ("shadcn", "primitives") and parts[2] == "src":
        return FAMILY_OF.get(Path(parts[-1]).stem if len(parts) == 4 else parts[3], "unassigned")
    if len(parts) == 4 and parts[1] in ("shadcn", "primitives") and parts[2] == "tests":
        if Path(parts[3]).stem in FAMILY_TESTS:
            return FAMILY_TESTS[Path(parts[3]).stem]
    if "/examples/docs/" in rel:
        return "docs-app"
    if "/examples/stress/" in rel:
        return "stress"
    if "/tests/" in rel or rel.endswith("tests.rs"):
        return "tests"
    return "gui-internal"


def scan() -> tuple[dict[str, list[str]], int, int]:
    sites: dict[str, list[str]] = {}
    once = tests = 0
    for path in sorted((ROOT / "crates").rglob("*.rs")):
        rel = str(path.relative_to(ROOT))
        if "/target/" in rel or path.name.startswith(("qa_", "poc_", "repro_")):
            continue  # reviewers' temporary check files (deleted after a review) do not count
        for n, line in enumerate(path.read_text(errors="replace").splitlines(), 1):
            if TEST_ATTR.match(line):
                tests += 1
            if rel.startswith(SKIP):
                continue
            code = line.split("//", 1)[0]
            if not code.strip():
                continue
            once += len(ONCE.findall(code))
            for name, rx in LEGACY:
                if rx.search(code):
                    sites.setdefault(bucket(rel), []).append(f"{rel}:{n} {name}")
                    break
    return sites, once, tests


def age(p: Path) -> str:
    h = (time.time() - p.stat().st_mtime) / 3600
    return f"{h:.0f}h old" if h >= 1 else f"{h * 60:.0f}m old"


def verdict() -> dict:
    out = TARGET / "shadcn-verdict" / "vega" / "all" / "verdict.txt"
    floor = ROOT / "crates" / "shadcn" / "verdict" / "floor.tsv"
    fl = next((ln.split("\t")[1] for ln in floor.read_text().splitlines()
               if ln.startswith("vega\t")), "?") if floor.exists() else "?"
    if not out.exists():
        return {"verdict": "", "verdict_floor": fl, "verdict_age": "none"}
    m = re.search(r"^score (\d+)/100 over (\d+) demos: (\d+) FAIL", out.read_text(), re.M)
    return {"verdict": m.group(1) if m else "?", "verdict_fail": m.group(3) if m else "?",
            "verdict_floor": fl, "verdict_age": age(out)}


def bench() -> dict:
    out = TARGET / "shadcn-bench" / "all" / "bench.json"
    if not out.exists():
        return {"bench_age": "none"}
    rows = json.loads(out.read_text())
    p95 = sorted(r.get("steady_p95_ms", 0.0) for r in rows)
    return {"bench_pages": str(len(rows)), "p95_max_ms": f"{p95[-1]:.3f}",
            "allocs_per_frame": str(sum(r.get("allocations", 0) for r in rows)),
            "commit_allocs": str(sum(r.get("commit_allocations", 0) for r in rows)),
            "bench_fail": str(sum(r.get("grade") not in ("PASS", None) for r in rows)),
            "bench_age": age(out)}


def flows(run: bool) -> dict:
    files = sorted((ROOT / "crates" / "shadcn" / "tests").glob("flow_*.rs"))
    res = {"flows": str(sum(len([ln for ln in f.read_text().splitlines() if TEST_ATTR.match(ln)])
                            for f in files))}
    if not run or not files:
        return res
    for label, env in (("flows_pass", {}), ("flows_cold_pass", {"GUI_COLD_CHECK": "1"})):
        passed = 0
        for f in files:
            _, txt = sh("cargo", "test", "-q", "--locked", "-p", "shadcn", "--test", f.stem, env=env)
            passed += sum(int(m) for m in re.findall(r"test result: \w+\. (\d+) passed", txt))
        res[label] = str(passed)
    return res


def measure_rows(output: str):
    for line in output.splitlines():
        match = MEASURE_LINE.match(line.strip())
        if not match:
            continue
        name, case, metrics = match.groups()
        fields = metrics.split()
        for key, value in zip(fields[::2], fields[1::2]):
            try:
                number = float(value)
            except ValueError:
                continue
            yield name, f"{name.lower()}/{case}", key, number


def test_measure_parser() -> None:
    output = """running tests
GUI-SPAN-MEASURE span_layers steady: setups 0 bindings 0
  SLICE-MEASURE select open n=100: setups 1 bindings 12
FRAME-MEASURE interior-window-shift: placed 4 invalid nope alloc 2.5 trailing
LAYER_POLICY-MEASURE four-flips: unmounts 0
"""
    assert list(measure_rows(output)) == [
        ("GUI-SPAN", "gui-span/span_layers steady", "setups", 0),
        ("GUI-SPAN", "gui-span/span_layers steady", "bindings", 0),
        ("SLICE", "slice/select open n=100", "setups", 1),
        ("SLICE", "slice/select open n=100", "bindings", 12),
        ("FRAME", "frame/interior-window-shift", "placed", 4),
        ("FRAME", "frame/interior-window-shift", "alloc", 2.5),
        ("LAYER_POLICY", "layer_policy/four-flips", "unmounts", 0),
    ]


def test_measure_ratchet() -> None:
    from contextlib import nullcontext, redirect_stdout, redirect_stderr
    from io import StringIO
    from unittest.mock import Mock, patch

    keys = ("setups", "unmounts", "bindings", "owner_runs", "handle_visits", "list_steps", "plan_visits")
    original = "date\tcommit\tcase\tkey\tvalue\tnote\n" + "".join(
        f"date\tcommit\tgui-span/steady\t{key}\t0\t\n" for key in keys
    )
    for args in (["--measure"], ["--measure", "--only", "GUI-SPAN"]):
        baseline = StringIO(original)
        baseline.seek(0, os.SEEK_END)
        manifest = Mock()
        manifest.read_text.return_value = "SHADCN_RS_AGENT=GUI-SPAN cargo test --test span_measure\n"
        tsv = Mock()
        tsv.read_text.side_effect = baseline.getvalue
        harness_result = (0, "GUI-SPAN-MEASURE steady: " + " ".join(f"{key} 1" for key in keys))

        def command(*args):
            return harness_result if args[0] == "bash" else (0, "fixture")

        with patch.multiple(sys.modules[__name__], MEASURES_TSV=tsv, MEASURES_CMDS=manifest,
                            sh=command, scan=lambda: ({}, 0, 0), design_shape=lambda: {
                                "design-leaves": "0", "parts-residual": "0", "parts-unread": "0",
                            }, last_row=dict, bench=lambda: {"bench_age": "-"}, process=dict,
                            verdict=lambda: {"verdict_floor": "0", "verdict_age": "-"}), \
                patch(f"{__name__}.open", return_value=nullcontext(baseline), create=True), \
                redirect_stdout(StringIO()), redirect_stderr(StringIO()):
            assert main(["--measure", "--only", "GUI-SPAN", "--write"]) == 2
            _, notes = measure(True, "fixture", "GUI-SPAN")
            assert notes == [f"REGRESS measure gui-span/steady {key} 0 -> 1" for key in keys], notes
            assert (main(args), main(args)) == (1, 1), args
            assert baseline.getvalue() == original, args
            harness_result = (1, "GUI-SPAN-MEASURE new: setups 0")
            assert main(args) == 1, args
            assert baseline.getvalue() == original, args
            harness_result = (0, "GUI-SPAN-MEASURE new: setups 0")
            assert main(args) == 0, args
            assert "\tgui-span/new\tsetups\t0\t\n" in baseline.getvalue(), args


def test_field_obs_ratchet() -> None:
    """D309: FIELD-OBS-MEASURE's keys are judged by that harness's rules, and only its."""
    from unittest.mock import Mock, patch

    baseline = Mock()
    baseline.read_text.return_value = (
        "date\tcommit\tcase\tkey\tvalue\tnote\n"
        "date\tcommit\tfield-obs/steady_idle\ttimed_ops\t0\t\n"
        "date\tcommit\tfield-obs/steady_idle\ttally_touches\t0\t\n"
        "date\tcommit\tfield-obs/app_data\ttimed_ops\t600\t\n"
        "date\tcommit\tfield-obs/app_data\ttally_touches\t1200\t\n"
        "date\tcommit\tfield-obs/app_data\tfield_alloc\t0\t\n"
        "date\tcommit\tother/steady_idle\ttimed_ops\t0\t\n"
    )
    manifest = Mock()
    manifest.read_text.return_value = "cargo test --test field_obs_measure\n"
    output = ("FIELD-OBS-MEASURE steady_idle: timed_ops 1 tally_touches 0\n"
              "FIELD-OBS-MEASURE app_data: timed_ops 900 tally_touches 1210 field_alloc 1\n"
              "OTHER-MEASURE steady_idle: timed_ops 1\n")
    with patch.multiple(sys.modules[__name__], MEASURES_TSV=baseline, MEASURES_CMDS=manifest,
                        sh=lambda *args: (0, output)), patch(f"{__name__}.open", create=True):
        _, notes = measure(True, "fixture", "field_obs_measure")
    assert notes == [
        "REGRESS measure field-obs/steady_idle timed_ops 0 -> 1",
        "WARN measure field-obs/app_data timed_ops 600 -> 900 (+50%)",
        "REGRESS measure field-obs/app_data field_alloc 0 -> 1",
    ], notes


def matches_harness(command: str, name: str) -> bool:
    words = shlex.split(command.partition(" -- ")[0])
    if words[0].startswith("SHADCN_RS_AGENT="):
        label = words.pop(0).split("=", 1)[1]
        if label == name:
            return True
    # Match exact Cargo target or test filter tokens, excluding the package name.
    return any(word == name and previous != "-p" for previous, word in zip(words[1:], words[2:]))


def test_mono() -> None:
    from unittest.mock import Mock, patch

    output = (".MONO_COST-MEASURE rows_same: mounts 1 store_calls 2\n"
              "OTHER-MEASURE rows_same: mounts 1 store_calls 2")
    baseline = Mock()
    baseline.read_text.return_value = (
        "date\tcommit\tcase\tkey\tvalue\tnote\n"
        "date\tcommit\tmono_cost/rows_same\tmounts\t0\t\n"
        "date\tcommit\tmono_cost/rows_same\tstore_calls\t1\t\n"
        "date\tcommit\tother/rows_same\tmounts\t0\t\n"
        "date\tcommit\tother/rows_same\tstore_calls\t1\t\n"
    )
    manifest = Mock()
    manifest.read_text.return_value = "cargo test --test mono_cost\n"
    with patch.multiple(sys.modules[__name__], MEASURES_TSV=baseline, MEASURES_CMDS=manifest,
                        sh=lambda *args: (0, output)), patch(f"{__name__}.open", create=True):
        _, notes = measure(True, "fixture", "mono_cost")
    assert notes == [
        "REGRESS measure mono_cost/rows_same mounts 0 -> 1",
        "REGRESS measure mono_cost/rows_same store_calls 1 -> 2",
    ], notes

    stats = """[
        {"name":"shadcn::a","instantiation_count":2,"size_estimate":20,"total_estimate":40},
        {"name":"<shadcn::B>::f","instantiation_count":3,"size_estimate":20,"total_estimate":60},
        {"name":"gui::c","instantiation_count":95,"size_estimate":1,"total_estimate":95}
    ]"""
    prev = {"mono_inst": "100", "mono_size": "195", "mono_own": "100", "mono_amp": "1.95"}
    cases = [
        ({"mono_amp": "2.01"}, ["RATCHET mono_amp 1.95 -> 2.01"]),
        ({"mono_inst": "104"}, ["RATCHET mono_inst 100 -> 104"]),
        ({"mono_size": "201"}, ["RATCHET mono_size 195 -> 201"]),
        ({"mono_size": "235", "mono_own": "130"}, ["WARN mono_size 195 -> 235"]),
        ({"mono_amp": "2.00", "mono_inst": "103", "mono_size": "200"}, []),
        ({"mono_inst": "104", "mono_size": "201", "mono_own": "101"}, []),
    ]
    assert [ratchets(prev | change, prev) for change, _ in cases] == [
        expected for _, expected in cases
    ], [ratchets(prev | change, prev) for change, _ in cases]
    assert parse_mono(stats) == prev

    history = Mock()
    history.read_text.return_value = (
        "tests\tmono_inst\tmono_size\tmono_own\tmono_amp\n"
        "10\t100\t195\t100\t1.95\n"
        "11\t\t\t\t\n"
        "12\n"
    )
    with patch(f"{__name__}.TSV", history):
        assert last_row() == prev | {"tests": "12"}

    test_mono_cleanup(stats, prev)
    test_mono_write(prev)


def test_mono_write(prev: dict) -> None:
    from contextlib import nullcontext, redirect_stdout
    from io import StringIO
    from unittest.mock import Mock, patch

    tsv = Mock()
    original = "\t".join(prev) + "\n" + "\t".join(prev.values()) + "\n"
    baseline = StringIO(original)
    baseline.seek(0, os.SEEK_END)
    tsv.read_text.side_effect = baseline.getvalue
    append = Mock(return_value=nullcontext(baseline))
    fixture = {
        "TSV": tsv,
        "sh": lambda *args: (0, "fixture"),
        "scan": lambda: ({}, 0, 0),
        "design_shape": lambda: {"design-leaves": "0", "parts-residual": "0", "parts-unread": "0"},
        "bench": lambda: {"bench_age": "-"},
        "verdict": lambda: {"verdict_floor": "0", "verdict_age": "-"},
        "process": dict,
        "collect_mono": lambda: (prev | {"mono_inst": "104"}, []),
    }
    with patch.multiple(sys.modules[__name__], **fixture), \
            patch(f"{__name__}.open", append, create=True), redirect_stdout(StringIO()):
        runs = (main(["--mono", "--write"]), main(["--mono", "--write"]))
        assert runs == (1, 1), (runs, baseline.getvalue())
    assert baseline.getvalue() == original
    append.assert_not_called()
    tsv.write_text.assert_not_called()


def test_mono_cleanup(stats: str, prev: dict) -> None:
    from unittest.mock import Mock, patch

    stats_file = Mock()
    stats_file.stat.return_value.st_size = len(stats)
    directory = Mock()
    directory.__truediv__ = Mock(return_value=stats_file)
    target = Mock()
    target.__truediv__ = Mock(return_value=directory)
    cargo = Mock(pid=42)
    pending = subprocess.TimeoutExpired("cargo", 5)
    empty = dict.fromkeys(MONO_KEYS, "")
    for statuses, reads, expected, interrupted in (
        ([pending, pending], [stats], prev, False),
        ([pending, pending, pending], [stats[:-1], stats], prev, False),
        ([0], [stats], prev, False),
        ([pending, 1], [], empty, False),
        ([OSError("fixture wait error")], [], empty, False),
        ([KeyboardInterrupt()], [], None, True),
    ):
        cargo.reset_mock()
        status = statuses[-1]
        cargo.wait.side_effect = [*statuses, 0]
        cargo.poll.return_value = status if isinstance(status, int) else None
        stats_file.reset_mock()
        stats_file.read_text.side_effect = reads
        with patch(f"{__name__}.Path", return_value=target), \
                patch.object(subprocess, "check_output", return_value="/agent/target\n"), \
                patch.object(subprocess, "Popen") as spawn, patch.object(os, "killpg") as kill:
            spawn.return_value = cargo
            try:
                values, errors = collect_mono()
            except KeyboardInterrupt:
                assert interrupted
            else:
                assert not interrupted
                assert values == expected
                assert bool(errors) == (expected == empty)
        assert spawn.call_args.kwargs["start_new_session"]
        stats_file.unlink.assert_called_once_with(missing_ok=True)
        kill.assert_called_once_with(cargo.pid, signal.SIGKILL)
        cargo.wait.assert_called_with()
        assert stats_file.read_text.call_count == len(reads)


def measure(run: bool, commit: str, only: str | None = None) -> tuple[dict, list[str]]:
    """Run each harness in tools/measures.txt; keep `<NAME>-MEASURE case: k v ...` lines in measures.tsv."""
    if not run:
        return {}, []
    if not MEASURES_CMDS.exists():
        return {}, ["ERROR measure command file missing"] if only is not None else []
    prev: dict[tuple[str, str], float] = {}
    if MEASURES_TSV.exists():
        for ln in MEASURES_TSV.read_text().splitlines()[1:]:
            f = ln.split("\t")
            if len(f) == 6:
                prev[(f[2], f[3])] = float(f[4])
    rows, notes, failed = [], [], 0
    commands = [line.strip() for line in MEASURES_CMDS.read_text().splitlines()
                if line.strip() and not line.lstrip().startswith("#")]
    if only is not None:
        commands = [cmd for cmd in commands if matches_harness(cmd, only)]
        if not commands:
            return {}, [f"ERROR no measure commands match {only!r}"]
    for cmd in commands:
        # An explicit caller label takes precedence over a harness's default build slot.
        if only is not None and os.environ.get("SHADCN_RS_AGENT") and cmd.startswith("SHADCN_RS_AGENT="):
            _, cmd = cmd.split(maxsplit=1)
        code, txt = sh("bash", "-c", cmd)
        failed += code != 0
        if only is not None and code:
            print(txt, file=sys.stderr)
        for name, case, k, val in measure_rows(txt):
            rows.append((case, k, val))
            old = prev.get((case, k))
            if old is None:
                continue
            exact = (k in EXACT or (name == "FRAME" and k in FRAME_EXACT)
                     or (name == "MONO_COST" and k in MONO_EXACT)
                     or (name == "FIELD-OBS" and (k in FIELD_EXACT
                                                  or (k in FIELD_SIZED and case.endswith("/steady_idle")))))
            if exact and val > old:
                notes.append(f"REGRESS measure {case} {k} {old:g} -> {val:g}")
            elif (k in SIZED or (name == "FIELD-OBS" and k in FIELD_SIZED)) and old > 0 and val > old * (1 + WARN):
                notes.append(f"WARN measure {case} {k} {old:g} -> {val:g} (+{(val / old - 1) * 100:.0f}%)")
    if only is not None and not rows and not failed:
        return {}, ["ERROR filtered measure run produced no measurement rows"]
    regressions = sum(n.startswith("REGRESS") for n in notes)
    if rows and not failed and not regressions:
        new = not MEASURES_TSV.exists()
        with open(MEASURES_TSV, "a") as f:
            if new:
                f.write("date\tcommit\tcase\tkey\tvalue\tnote\n")
            stamp = time.strftime("%Y-%m-%d %H:%M")
            for case, k, v in rows:
                f.write(f"{stamp}\t{commit}\t{case}\t{k}\t{v:g}\t\n")
    return {"measure_cases": str(len({c for c, _, _ in rows})), "measure_failed_cmds": str(failed),
            "measure_regress": str(regressions)}, notes


def process() -> dict:
    # A checkout from before the board was committed has none. One that exists must read cleanly.
    if not (ROOT / ".kanban").exists():
        print("process: skipped, no .kanban directory in this checkout (task and issue counts are left blank)")
        return {}
    from kanban import read
    tasks, issues = read(ROOT)
    crit = {k: t for k, t in tasks.items() if t["lane"] == "critical" and t["status"] != "parked"}
    done = [t for t in crit.values() if t["status"] == "done"]
    last = sorted(done, key=lambda t: t.get("finished", ""))[-5:]
    days = []
    for t in last:
        try:
            a = time.mktime(time.strptime(t["started"], "%Y-%m-%d %H:%M"))
            b = time.mktime(time.strptime(t["finished"], "%Y-%m-%d %H:%M"))
            days.append((b - a) / 86400)
        except (KeyError, ValueError):
            pass
    blocking = engine_debt = 0
    for r in issues.values():
        if r.get("status") != "open":
            continue
        if r.get("owner_milestone") in crit and crit[r["owner_milestone"]]["status"] != "done":
            blocking += 1
        # Engine debt: systemic/architectural findings no port task will settle (a PORT-* owner fixes
        # component API gaps as part of its family, which is port work, not engine debt).
        if r.get("class") in ("systemic", "architectural") and not r.get("owner_milestone", "").startswith("PORT-"):
            engine_debt += 1
    return {"critical_done": f"{len(done)}/{len(crit)}",
            "critical_left": " ".join(k for k, t in crit.items() if t["status"] != "done"),
            "rounds_last5": f"{sum(t['round'] for t in last) / max(len(last), 1):.1f}",
            "days_last5": f"{sum(days) / len(days):.1f}" if days else "",
            "issues_on_path": str(blocking), "engine_debt": str(engine_debt)}


def reads_part(source: str, group: str, members: list[str]) -> bool:
    """Match a component accessor, including a group or subfield bound to a local name."""
    if f".{group}()" not in source and f".parts.{group}" not in source:
        return False
    receiver = rf"(?:\.\s*{group}\(\)|\.parts\.{group}\b)"
    for name in members:
        if not re.search(receiver, source):
            return False
        aliases = re.findall(rf"\blet\s+(\w+)\s*=\s*[\w.]*{receiver}\s*;", source)
        if aliases:
            receiver = rf"(?:{receiver}|\b(?:{'|'.join(aliases)}))"
        # Size/variant selectors must read the individual cell in a production match arm.
        receiver += rf"\s*\.{name}\b(?!\s*\()"
    return re.search(receiver, source) is not None


def reader_source(file: Path) -> str:
    source = re.split(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]+\]\s*)*mod tests\b", file.read_text())[0]
    source = re.sub(r"//[^\n]*", "", source)
    # Local tuple bindings, e.g. (xs, sm) = (parts.button_xs, parts.button_sm).
    def bindings(match):
        names, values = (side.split(",") for side in match.groups())
        return " ".join(f"let {name.strip()} = {value.strip()};" for name, value in zip(names, values))
    return re.sub(r"\blet \(([\w, ]+)\)\s*=\s*\(([\w., ]+)\);", bindings, source)


def design_shape() -> dict:
    code, output = sh("cargo", "test", "--locked", "-p", "shadcn", "--lib", "design::tests::shape",
                      "--", "--exact", "--nocapture")
    if code:
        raise SystemExit(output)
    count = re.search(r"^design-leaves (\d+)$", output, re.MULTILINE)
    if count is None:
        raise SystemExit("Design shape test produced no inventory")
    paths = re.findall(r"^residual parts\.(\S+)$", output, re.MULTILINE)
    root = ROOT / "crates/shadcn/src"
    readers = [reader_source(file) for file in root.rglob("*.rs")
               if file != root / "design.rs" and root / "design" not in file.parents]
    # Private DesignHandle projections and presets are also read through component accessors.
    handle = (root / "design/handle.rs").read_text()
    parts = (root / "design/parts.rs").read_text()
    unread = []
    for path in paths:
        group, *members = path.split(".")
        direct = any(reads_part(source, group, members) for source in readers)
        projected = re.search(rf"(\w+): [^\n]*d\.parts\.{group}\.{members[0]}\b", handle)
        preset = re.search(rf"(\w+) = Preset::new\([^;]*?{group}\.get\(\)\.{members[0]}\b", handle)
        part_type = re.search(rf"\b{group}: (?:super::)?(\w+) = parts\.{group};", handle)
        impl = "\n".join(re.findall(rf"impl {part_type[1]} \{{(.*?)\n\}}", parts, re.S)) if part_type else ""
        helper = re.search(rf"pub fn (\w+)\(self[^}}]*self\.{members[0]}\b", impl)
        indirect = len(members) == 1 and any(match and any(f".{match[1]}(" in source for source in readers)
                       for match in (projected, preset, helper))
        if not direct and not indirect:
            unread.append(path)
    if unread:
        print("  parts without a reader:", ", ".join(unread))
    return {"design-leaves": count[1], "parts-residual": str(len(paths)), "parts-unread": str(len(unread))}


def parse_mono(source: str) -> dict[str, str]:
    items = json.loads(source)
    if not isinstance(items, list):
        raise ValueError("expected a mono-stats JSON list")
    instances = sum(item["instantiation_count"] for item in items)
    size = sum(item["total_estimate"] for item in items)
    own = sum(item["total_estimate"] for item in items if item["name"].startswith(("shadcn::", "<shadcn::")))
    if own == 0:
        raise ValueError("mono-stats contains no shadcn size estimate")
    return {"mono_inst": str(instances), "mono_size": str(size), "mono_own": str(own),
            "mono_amp": f"{size / own:.2f}"}


def collect_mono() -> tuple[dict[str, str], list[str]]:
    try:
        target = subprocess.check_output([ROOT / "tools/bin/target-dir"], cwd=ROOT, text=True)
        directory = Path(target.strip()) / "mono-stats"
        directory.mkdir(parents=True, exist_ok=True)
        stats = directory / "shadcn.mono_items.json"
        stats.unlink(missing_ok=True)
        command = ["cargo", "rustc", "-q", "--locked", "-p", "shadcn", "--lib",
                   "--", f"-Zdump-mono-stats={directory}", "-Zdump-mono-stats-format=json"]
        cargo = subprocess.Popen(command, cwd=ROOT, env={**os.environ, "RUSTC_BOOTSTRAP": "1"},
                                 start_new_session=True)
        last_size = None
        try:
            while True:
                try:
                    status = cargo.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    try:
                        size = stats.stat().st_size
                    except FileNotFoundError:
                        last_size = None
                        continue
                    if size == last_size:
                        try:
                            result = parse_mono(stats.read_text())
                        except (FileNotFoundError, ValueError, TypeError, KeyError, AttributeError):
                            pass  # rustc can still be writing the file
                        else:
                            if stats.stat().st_size == size:
                                status = cargo.poll()
                                if status is None or status == 0:
                                    return result, []
                                raise ValueError(f"cargo exited with status {status}")
                    last_size = size
                    continue
                if status:
                    raise ValueError(f"cargo exited with status {status}")
                return parse_mono(stats.read_text()), []
        finally:
            # A rustc worker can remain in the group after cargo exits.
            try:
                os.killpg(cargo.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            finally:
                cargo.wait()
    except (OSError, subprocess.CalledProcessError, ValueError, TypeError, KeyError, AttributeError) as error:
        return dict.fromkeys(MONO_KEYS, ""), [f"FAIL mono-stats: {error}"]


def last_row() -> dict:
    if not TSV.exists():
        return {}
    lines = [ln for ln in TSV.read_text().splitlines() if ln and not ln.startswith("#")]
    if len(lines) < 2:
        return {}
    header = lines[0].split("\t")
    prev = dict(zip(header, lines[-1].split("\t")))
    mono_columns = [(header.index(key), key) for key in MONO_KEYS if key in header]
    for line in reversed(lines[1:]):
        if not mono_columns:
            break
        fields = line.split("\t")
        for index, key in mono_columns[:]:
            if index < len(fields) and fields[index]:
                prev[key] = fields[index]
                mono_columns.remove((index, key))
    return prev


def ratchets(row: dict, prev: dict) -> list[str]:
    out = []
    if re.search(r"\b(?:PORT-\S+|family)\s+done\b", row.get("note", ""), re.I) and row.get("parts-unread") != "0":
        out.append(f"RATCHET parts-unread {row.get('parts-unread')} (must be 0 at family done)")
    for key, up in (("legacy_total", False), ("tests", True), ("flows_pass", True), ("flows_cold_pass", True)):
        a, b = prev.get(key, ""), row.get(key, "")
        if a.isdigit() and b.isdigit() and (int(b) < int(a) if up else int(b) > int(a)):
            out.append(f"RATCHET {key} {a} -> {b} (must only go {'up' if up else 'down'})")
    for key in ("p95_max_ms", "allocs_per_frame", "commit_allocs"):
        try:
            a, b = float(prev[key]), float(row[key])
        except (KeyError, ValueError):
            continue
        if a > 0 and b > a * (1 + WARN):
            out.append(f"WARN bench {key} {a:g} -> {b:g} (+{(b / a - 1) * 100:.0f}%, recorded, not gated)")
    old_own, new_own = prev.get("mono_own", ""), row.get("mono_own", "")
    own_grew_less_than_one_percent = (bool(old_own and new_own)
                                     and Decimal(new_own) < Decimal(old_own) * Decimal("1.01"))
    for key in ("mono_amp", "mono_inst", "mono_size"):
        a, b = prev.get(key, ""), row.get(key, "")
        if not a or not b:
            continue
        old, new = Decimal(a), Decimal(b)
        if new > old * Decimal("1.03") and (key == "mono_amp" or own_grew_less_than_one_percent):
            out.append(f"RATCHET {key} {a} -> {b}")
        if key == "mono_size" and new > old * Decimal("1.20"):
            out.append(f"WARN {key} {a} -> {b}")
    a, b = prev.get("engine_debt", ""), row.get("engine_debt", "")
    if a.isdigit() and b.isdigit() and int(b) > int(a) + 2:
        out.append(f"WARN engine_debt {a} -> {b} open systemic/architectural issues (+3 or more since the last "
                   "row): the engineering-manager schedules an engine-lane task before more ports (D115)")
    return out


def readiness(row: dict) -> list[tuple[str, bool, str]]:
    """docs/release-standard.md, R1-R8, as far as this run can see."""
    num = lambda k: int(row[k]) if row.get(k, "").isdigit() else None  # noqa: E731
    fl, vd = num("verdict_floor"), num("verdict")
    return [
        ("R1 legacy path gone", num("legacy_total") == 0, f"{row['legacy_total']} sites"),
        ("R2 critical path done", row.get("critical_left", "x") == "", row.get("critical_left", "?") or "all done"),
        ("R3 tests not dropped", True, f"{row['tests']} #[test]"),
        ("R4 flows pass plain and cold", bool(num("flows")) and num("flows") == num("flows_pass")
         == num("flows_cold_pass"), f"{row.get('flows', 0)} flows, run --flows to check"),
        ("R5 verdict at floor", vd is not None and fl is not None and vd >= fl, f"{vd}/{fl}, {row['verdict_age']}"),
        ("R6 no measure regress", row.get("measure_regress") == row.get("measure_failed_cmds") == "0",
         f"{row.get('measure_cases', '?')} cases, run --measure to check, mono_amp {row.get('mono_amp') or '-'}"),
        ("R7 no open issue on the path", row.get("issues_on_path") == "0", f"{row.get('issues_on_path', '?')} open"),
        ("R8 build, fmt, clippy, docs", False, "checked by the RELEASE task, not here"),
    ]


def main(argv: list[str]) -> int:
    if argv == ["--test-mono"]:
        test_mono()
        print("mono parser and ratchet fixtures: PASS")
        return 0
    if "--test-measure-parser" in argv:
        test_measure_parser()
        test_measure_ratchet()
        test_field_obs_ratchet()
        print("measure parser and ratchet fixtures: PASS")
        return 0
    if "--only" in argv:
        index = argv.index("--only") + 1
        if len(argv) != 3 or "--measure" not in argv or index == len(argv) or argv[index].startswith("-"):
            print("usage: score.py --measure --only HARNESS", file=sys.stderr)
            return 2
        _, commit = sh("git", "rev-parse", "--short", "HEAD")
        result, notes = measure(True, commit.strip(), argv[index])
        for note in notes:
            print(note)
        if result:
            print(f"{result['measure_cases']} measure cases, {result['measure_regress']} regress, "
                  f"{result['measure_failed_cmds']} failed commands")
        return 0 if result and result["measure_regress"] == result["measure_failed_cmds"] == "0" else 1
    skip_shape = next(iter(argv[argv.index("--skip-shape") + 1:]), "") if "--skip-shape" in argv else None
    if skip_shape is not None and (not skip_shape or skip_shape.startswith("-") or "--write" in argv):
        print("usage: score.py --skip-shape REASON, never with --write: a row records the shape", file=sys.stderr)
        return 2
    fam = argv[argv.index("--family") + 1] if "--family" in argv else None
    note = argv[argv.index("--note") + 1] if "--note" in argv else ""
    sites, once, tests = scan()
    if fam:
        rows = sites.get(fam, [])
        print(f"{fam}: {len(rows)} legacy site(s)")
        print("\n".join(f"  {r}" for r in rows))
        return 0
    _, commit = sh("git", "rev-parse", "--short", "HEAD")
    commit = commit.strip()
    _, dirty = sh("git", "status", "--porcelain", "--untracked-files=no")
    row = {"date": time.strftime("%Y-%m-%d %H:%M"), "commit": commit, "dirty": str(len(dirty.splitlines())),
           "legacy_total": str(sum(len(v) for v in sites.values())), "once_sites": str(once), "tests": str(tests)}
    for f in [*FAMILIES, "docs-app", "stress", "tests", "gui-internal", "unassigned"]:
        row[f"legacy_{f}"] = str(len(sites.get(f, [])))
    if skip_shape is None:
        row.update(design_shape())
    row.update(flows("--flows" in argv))
    m, mnotes = measure("--measure" in argv, commit)
    row.update(m)
    mono, mono_notes = collect_mono() if "--mono" in argv else ({}, [])
    row.update(mono)
    row.update(verdict())
    row.update(bench())
    row.update(process())
    row["note"] = note
    prev = last_row()

    print(f"Score @ {commit} ({row['dirty']} files dirty)")
    print(f"  port      legacy sites {row['legacy_total']} (0 = K8 may start), run-once sites {once}, "
          f"tests {tests}")
    print("            " + "  ".join(f"{f} {row[f'legacy_{f}']}" for f in FAMILIES))
    print("            " + "  ".join(f"{f} {row[f'legacy_{f}']}" for f in
                                      ("docs-app", "stress", "tests", "gui-internal", "unassigned")))
    print(f"  design    skipped: {skip_shape}" if skip_shape is not None else
          f"  design    {row['design-leaves']} leaves, {row['parts-residual']} residuals, {row['parts-unread']} unread")
    print(f"  flows     {row['flows']}" + (f", pass {row['flows_pass']} plain / {row['flows_cold_pass']} cold"
                                          if "flows_pass" in row else " (--flows to run)"))
    print(f"  measures  " + (f"{row['measure_cases']} cases, {row['measure_regress']} regress, "
                             f"{row['measure_failed_cmds']} failed commands" if m else "(--measure to run)"))
    if mono:
        print("  mono      " + ", ".join(f"{key} {value or '-'}" for key, value in mono.items()))
    print(f"  verdict   vega {row.get('verdict') or '-'}/100 (floor {row['verdict_floor']}), "
          f"{row.get('verdict_fail', '-')} FAIL, file {row['verdict_age']}")
    print(f"  bench     p95 max {row.get('p95_max_ms', '-')} ms, allocs/frame {row.get('allocs_per_frame', '-')}, "
          f"commit allocs {row.get('commit_allocs', '-')}, file {row['bench_age']}")
    print(f"  process   critical {row.get('critical_done', '-')}, last 5 done: {row.get('rounds_last5', '-')} rounds, "
          f"{row.get('days_last5', '-')} days; open issues on the path {row.get('issues_on_path', '-')}, "
          f"engine debt {row.get('engine_debt', '-')}")
    problems = ratchets(row, prev)
    for w in [*problems, *mnotes, *mono_notes]:
        print("  " + w)
    print("  release   " + "  ".join(f"{'✓' if ok else '·'} {name.split()[0]}" for name, ok, _ in readiness(row)))
    if "--release" in argv:
        comparison = subprocess.run([sys.executable, ROOT / "tools/public_api.py"], cwd=ROOT)
        print(f"    {'PASS' if comparison.returncode == 0 else 'FAIL'}  R8 public API snapshots")
        for name, ok, why in readiness(row):
            print(f"    {'PASS' if ok else 'open'}  {name}: {why}")
        if comparison.returncode:
            return 1

    regression = any(n.startswith(("RATCHET", "REGRESS")) for n in [*problems, *mnotes])
    if "--write" in argv and not regression:
        head = list(row)
        new = not TSV.exists()
        if not new:
            old_head = TSV.read_text().splitlines()[0].split("\t")
            head = old_head + [k for k in row if k not in old_head]
            if head != old_head:
                body = TSV.read_text().splitlines()[1:]
                TSV.write_text("\t".join(head) + "\n" + "".join(ln + "\n" for ln in body))
        with open(TSV, "a") as f:
            if new:
                f.write("\t".join(head) + "\n")
            f.write("\t".join(row.get(k, "").replace("\t", " ") for k in head) + "\n")
        print(f"appended to {TSV.relative_to(ROOT)}")
    failed = m.get("measure_failed_cmds", "0") != "0" or bool(mono_notes)
    return 1 if failed or regression else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
