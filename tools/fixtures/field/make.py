"""Synthesize the ADR-0051 field fixtures (FIELD-TOOL). Run through `python3 tools/field.py make-fixtures`.

Two sessions of an App Data-like page, built frame by frame and encoded with tools/field_profile.py's writers into
the payloads gui-telemetry sends (README.md). The defects are planted by the scenario below and listed in seed.json,
which is the referee for `selftest-obs`: it is written from the plan, not from decoding the payloads.

- a: diskcleaner 0.3.0, macos, intake bodies (logs JSON array, RUM NDJSON). Four defects.
- b: diskcleaner 0.3.1, windows, Datadog API pull shape (JSON lines of search items, dotted keys nested). The
  per-row reshape on scroll is fixed; the other three remain.
"""

from __future__ import annotations

import hashlib
import json
import math
import random
from collections import defaultdict
from datetime import datetime, timezone

import field_profile as fp

SITES = (  # key, parent key, name; ids are 1.. in this order
    ("App", None, "App"), ("Sidebar", "App", "Sidebar"), ("Nav", "Sidebar", "Nav"), ("NavItem", "Nav", "Item"),
    ("Home", "Sidebar", "HomePage"), ("Summary", "Home", "Summary"), ("Card", "Summary", "Card"),
    ("AppData", "Sidebar", "AppDataPage"), ("Toolbar", "AppData", "Toolbar"), ("Search", "Toolbar", "SearchField"),
    ("Progress", "AppData", "ScanProgress"), ("Bar", "Progress", "Bar"), ("List", "AppData", "FileList"),
    ("Scrollbar", "List", "gui::Scrollbar"), ("Row", "List", "Row"), ("Cell", "Row", "Cell"), ("Text", "Cell", "Text"),
    ("Details", "AppData", "Details"), ("Panel", "Details", "Panel"),
)
SIGNALS = ("page", "scan.progress", "selected", "details.key", "query", "src/app_data.rs:212:9")
PAGES = ("App>Sidebar>HomePage", "App>Sidebar>AppDataPage")
COST = {"Setup": 60_000, "Body": 25_000, "Binding": 3_000, "Effect": 8_000, "Handler": 40_000, "TimerRun": 5_000,
        "MailAnswer": 10_000, "LayoutRun": 12_000, "Shape": 70_000, "Record": 15_000, "Encode": 300_000,
        "Upload": 120_000}
ROWS = 80  # resident rows on screen
# The outer phase an op's self time is part of, by its phase. An effect runs in the resolve of a frame's build here.
UI_BOX = {"Input": "input", "Effects": "build", "Build": "build", "Layout": "layout", "Paint": "paint",
          "Commit": "commit"}
INTERVAL = 16_666_667
END_NS = 60_000_000_000
RULES_VERSION = 4  # gui-telemetry's incidents::RULES_VERSION: window logs and perf incidents name it (R4)
WINDOW = 7
WINDOW_TELEMETRY = {
    "frames_dropped": 2, "presents_dropped": 3, "gpu_times_lost": 4, "incidents_unsent": 5,
    "resident_bytes": 26_214_400, "cpu_us": 1_250_000, "names_cut": 1,
    **{f"dropped.{key}": i for i, key in enumerate((
        "spool", "cut", "messages", "volume", "volume_frames", "rejected", "lost_frames",
        "unreadable", "lost_presents", "rum"), 1)},
}

DEFECTS = {
    "scroll": {"name": "per-row reshape on scroll", "finding": "per-row-scroll", "detector": "scroll-row-work",
               "site": "App>Sidebar>AppDataPage>FileList>Row>Cell>Text", "why": "Scroll(App>Sidebar>AppDataPage>FileList)",
               "phase": "Layout", "op": "Shape"},
    "relayout": {"name": "wasted relayout on a progress tick", "finding": "wasted-relayout", "detector": "waste",
                 "site": "App>Sidebar>AppDataPage>FileList>Row", "why": "Signal(scan.progress)", "phase": "Layout",
                 "op": "LayoutRun"},
    "remount": {"name": "remount on a key change", "finding": "remount", "detector": "remount",
                "site": "App>Sidebar>AppDataPage>Details>Panel", "why": "Signal(details.key)", "phase": "Build",
                "op": "Remount"},
    "steady": {"name": "redraw in a steady frame", "finding": "steady-redraw", "detector": "steady-redraw",
               "site": "App>Sidebar>Nav>Item", "why": "Engine(evicted)", "phase": "Paint", "op": "Record"},
}
SESSIONS = {
    "a": {"seed": 51, "service": "diskcleaner", "version": "0.3.0", "commit": "a1b2c3d", "os": "macos",
          "arch": "aarch64", "anchor_ms": 1_796_000_000_000, "defects": ("scroll", "relayout", "remount", "steady")},
    "b": {"seed": 52, "service": "diskcleaner", "version": "0.3.1", "commit": "e4f5a6b", "os": "windows",
          "arch": "x86_64", "anchor_ms": 1_796_090_000_000, "defects": ("relayout", "remount", "steady")},
}


def uuid_of(text: str) -> str:
    h = hashlib.sha256(text.encode()).hexdigest()
    return f"{h[:8]}-{h[8:12]}-{h[12:16]}-{h[16:20]}-{h[20:32]}"


def fnv(data: bytes, state: int = 0xcbf29ce484222325) -> int:
    for byte in data:
        state = ((state ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return state


def site_identity(i: int, name: str) -> tuple:
    """A site's `kind`, `code` and `at` in gui::profile::SiteName's shape (D395): an engine site (`gui::...`) has
    its engine kind for both and no call site; a body is the closure of `demo::<name>`, made at line `i` of
    `src/demo.rs`. The kind hashes the type name and file; the code hashes a stand-in for the body's `TypeId` (the
    type name: a script has no `TypeId`), the file, line and column. No order takes part (class 47)."""
    if name.startswith("gui::"):
        kind = f"{fnv(b'engine' + bytes(1) + name.encode()):016x}"
        return kind, kind, None
    ty = f"demo::{name.lower()}::{{{{closure}}}}".encode()
    at = ("src/demo.rs", i, 5)
    kind = fnv(bytes(1) + b"file" + bytes(1) + at[0].encode(), fnv(b"body" + bytes(1) + ty))
    code = fnv(bytes(1) + b"file" + bytes(1) + at[0].encode(), fnv(b"code" + bytes(1) + ty))
    code = fnv(i.to_bytes(4, "little") + (5).to_bytes(4, "little"), code)
    return f"{kind:016x}", f"{code:016x}", f"{at[0]}:{at[1]}:{at[2]}"


class Sim:
    def __init__(self, label: str, spec: dict):
        self.label, self.spec = label, spec
        self.rng = random.Random(spec["seed"])
        self.defects = set(spec["defects"])
        self.session = uuid_of(f"field-fixture-{label}-{spec['seed']}")
        # Site 0 is the root and 1 `<other>` (gui::profile::site), so interned sites start at 2.
        self.site = {key: i for i, (key, _, _) in enumerate(SITES, 2)}
        # Wire v4 rows (D392, D395): `[id, parent, name, kind, code, at]`.
        self.site_table = [(i, self.site[parent] if parent else fp.ROOT_SITE, name, *site_identity(i, name))
                           for i, (_, parent, name) in enumerate(SITES, 2)]
        self.signal = {name: i for i, name in enumerate(SIGNALS, 1)}
        self.page = 1
        self.events = []
        self.seq = 0
        self.frames = []
        self.actions = []
        self.views = [(0, 1)]

    # ---- scenario ------------------------------------------------------------------------------------------
    def e(self, site, why, phase, op, count=1, unchanged=0, mean=None, flags=0):
        return (self.site[site], why, fp.PHASE[phase], fp.OP[op], flags, count, unchanged,
                (mean or COST.get(op)) if op in fp.TIMED_OPS else None)

    def input(self, kind, t_ns):
        self.seq += 1
        return (self.seq, kind, t_ns - self.rng.randint(1_000_000, 4_000_000))

    def at(self, t_s, **contribution):
        self.events.append((int(t_s * 1e9), len(self.events), contribution))

    def script(self):
        W, S = fp.why, self.site
        mount_app = W("Mount", S["App"])
        home = [self.e(k, mount_app, "Build", "Setup", n) for k, n in
                (("App", 1), ("Sidebar", 1), ("Nav", 1), ("NavItem", 6), ("Home", 1), ("Summary", 1), ("Card", 4))]
        home += [self.e("Card", mount_app, "Layout", "Shape", 4), self.e("App", mount_app, "Layout", "LayoutRun", 15),
                 self.e("NavItem", mount_app, "Paint", "Record", 6), self.e("Card", mount_app, "Paint", "Record", 4)]
        self.at(0.0, entries=home, causes=("Mount",), damage=1_200_000, upload=380_000)
        anim = W("Animation", S["Card"])
        for i in range(12):
            self.at(4.0 + i * INTERVAL / 1e9, entries=[self.e("Card", anim, "Paint", "Record", 1),
                                                     self.e("Card", anim, "Layout", "LayoutAsk", 1)],
                    causes=("Animation",), damage=24_000, upload=2_000)
        self.at(4.0, sparse=True)
        self.at(12.0, navigate=True)
        t = 12.5
        while t < 50.0:
            self.at(t, tick=True)
            t = round(t + 0.1, 3)
        for i in range(120):
            self.at(30.0 + i * INTERVAL / 1e9, scroll=i)
        self.at(45.0, select=True)
        for i in range(5):
            self.at(47.0 + 0.2 * i, key=i)
        if "steady" in self.defects:
            t = 52.0
            while t < 60.0:
                self.at(t, steady=True)
                t += 0.5

    def expand(self, t_ns, c):
        """A contribution as entries, causes, inputs and effects on the page."""
        W, S = fp.why, self.site
        out = {"entries": list(c.get("entries", ())), "causes": set(c.get("causes", ())), "inputs": [],
               "writes": defaultdict(int), "damage": c.get("damage", 0), "upload": c.get("upload", 0), "gpu": 0,
               "actions": []}
        if c.get("sparse"):
            first = (1, "key", t_ns - 3_123_456)
            self.sparse_wheel = (2, "scroll", t_ns - 2_234_567)
            last = (3, "key", t_ns - 1_345_678)
            self.seq = 3
            out["inputs"] += [first, last]
            out["actions"] += [("key", item, "App>Sidebar>HomePage") for item in (first, last)]
            out["causes"].add("Input")
        if c.get("navigate"):
            seq = self.input("click", t_ns)
            out["inputs"].append(seq)
            mount = W("Mount", S["AppData"])
            page_write = W("Signal", self.signal["page"])
            out["entries"] += [
                self.e("NavItem", fp.input_why("pointer", seq[0]), "Input", "Handler"),
                self.e("NavItem", page_write, "Build", "Binding", 6, 4),
                self.e("Home", page_write, "Build", "Unmount", 1),
            ]
            for key, n, mean in (("AppData", 1, 90_000), ("Toolbar", 1, 0), ("Search", 1, 0), ("Progress", 1, 0),
                                 ("Bar", 1, 0), ("List", 1, 0), ("Scrollbar", 1, 0), ("Row", ROWS, 200_000),
                                 ("Cell", 3 * ROWS, 20_000), ("Text", 3 * ROWS, 15_000), ("Details", 1, 0),
                                 ("Panel", 1, 0)):
                out["entries"].append(self.e(key, mount, "Build", "Setup", n, 0, mean or None))
            out["entries"] += [self.e("Text", mount, "Layout", "Shape", 3 * ROWS, 0, 55_000),
                               self.e("Row", mount, "Layout", "LayoutRun", ROWS, 0, 8_000),
                               self.e("List", mount, "Layout", "LayoutRun", 1),
                               self.e("Row", mount, "Paint", "Record", ROWS, 0, 10_000),
                               self.e("Bar", mount, "Paint", "Record", 1)]
            out["causes"] |= {"Input", "Signal"}
            out["writes"]["page"] += 1
            out["damage"], out["upload"], out["gpu"] = 1_200_000, 420_000, 3_000_000
            out["page"] = 2
            out["actions"].append(("click", seq, "App>Sidebar>Nav>Item"))
        if c.get("tick"):
            tick = W("Signal", self.signal["scan.progress"])
            out["entries"] += [self.e("Bar", tick, "Build", "Binding"), self.e("Bar", tick, "Layout", "LayoutRun"),
                               self.e("List", tick, "Layout", "LayoutAsk", ROWS + 1)]
            if "relayout" in self.defects:
                out["entries"].append(self.e("Row", tick, "Layout", "LayoutRun", ROWS, ROWS, 14_000))
            out["entries"].append(self.e("Bar", tick, "Paint", "Record"))
            out["causes"].add("Signal")
            out["writes"]["scan.progress"] += 1
            out["damage"] += 3_200
            out["upload"] += 4_000
        if c.get("scroll") is not None:
            seq = self.input("wheel", t_ns)
            out["inputs"].append(seq)
            scroll, mount = W("Scroll", S["List"]), W("Mount", S["List"])
            out["entries"] += [self.e("List", scroll, "Paint", "PropertyMove"),
                               self.e("Row", scroll, "Build", "Unmount", 2)]
            out["entries"] += [self.e(k, mount, "Build", "Setup", n, 0, mean, fp.ENTRY_ENTERING)
                               for k, n, mean in (("Row", 2, 200_000), ("Cell", 6, 20_000), ("Text", 6, 15_000))]
            out["entries"] += [self.e("Text", mount, "Layout", "Shape", 6, 0, 55_000, fp.ENTRY_ENTERING),
                               self.e("Row", mount, "Layout", "LayoutRun", 2, 0, 8_000, fp.ENTRY_ENTERING)]
            if "scroll" in self.defects:
                resident = 3 * ROWS - 6
                out["entries"] += [
                    self.e("Text", scroll, "Layout", "Shape", resident, resident, 28_000, fp.ENTRY_RESIDENT),
                    self.e("Row", scroll, "Paint", "Record", ROWS - 2, ROWS - 2, 9_000, fp.ENTRY_RESIDENT),
                ]
            out["entries"] += [self.e("Row", mount, "Paint", "Record", 2, 0, 10_000, fp.ENTRY_ENTERING),
                               self.e("Scrollbar", scroll, "Paint", "Record")]
            out["causes"].add("Scroll")
            out["damage"], out["upload"], out["gpu"] = 480_000, 60_000, 4_000_000
            if c["scroll"] == 0:
                out["actions"].append(("scroll", seq, "App>Sidebar>AppDataPage>FileList"))
        if c.get("select"):
            seq = self.input("click", t_ns)
            out["inputs"].append(seq)
            selected, key = W("Signal", self.signal["selected"]), W("Signal", self.signal["details.key"])
            out["entries"] += [self.e("Row", fp.input_why("pointer", seq[0]), "Input", "Handler"),
                               self.e("Row", selected, "Build", "Binding", 2)]
            if "remount" in self.defects:
                out["entries"] += [self.e("Panel", key, "Build", "Remount"), self.e("Panel", key, "Build", "Unmount"),
                                   self.e("Panel", key, "Build", "Setup", 1, 0, 2_400_000),
                                   self.e("Panel", key, "Layout", "LayoutRun", 1, 0, 300_000)]
            else:
                out["entries"] += [self.e("Panel", key, "Build", "Binding", 4),
                                   self.e("Panel", key, "Layout", "LayoutRun", 1, 0, 300_000)]
            out["entries"] += [self.e("Row", selected, "Paint", "Record", 2), self.e("Panel", key, "Paint", "Record")]
            out["causes"] |= {"Input", "Signal"}
            out["writes"]["selected"] += 1
            out["writes"]["details.key"] += 1
            out["damage"] += 90_000
            out["upload"] += 30_000
            out["actions"].append(("click", seq, "App>Sidebar>AppDataPage>FileList>Row"))
        if c.get("key") is not None:
            seq = self.input("key", t_ns)
            out["inputs"].append(seq)
            query = W("Signal", self.signal["query"])
            out["entries"] += [self.e("Search", fp.input_why("key", seq[0]), "Input", "Handler"),
                               self.e("Search", query, "Build", "Binding"),
                               self.e("List", query, "Effects", "Effect", 1, 0, 500_000),
                               self.e("List", query, "Layout", "LayoutRun"),
                               self.e("Search", query, "Paint", "Record")]
            out["causes"] |= {"Input", "Signal"}
            out["writes"]["query"] += 1
            out["damage"] += 40_000
            out["upload"] += 8_000
            out["actions"].append(("key", seq, "App>Sidebar>AppDataPage>Toolbar>SearchField"))
        if c.get("steady"):
            engine = fp.engine_why("evicted")
            # A cache-hit ask is not the redraw: explain must not name it (FIELD-TOOL r2, item 5).
            out["entries"] += [self.e("Nav", engine, "Layout", "LayoutAsk", 1),
                               self.e("NavItem", engine, "Paint", "Record", 6, 6, 20_000)]
            out["upload"] += 12_000
        return out

    # ---- frames ---------------------------------------------------------------------------------------------
    def run(self):
        self.script()
        self.events.sort(key=lambda e: (e[0], e[1]))
        pending, slot, next_free = None, None, 0
        for t_ns, _, c in self.events:
            desired = max(math.ceil(t_ns / INTERVAL), next_free)
            if pending is not None and desired > slot:
                next_free = self.finish(slot, pending)
                desired = max(desired, next_free)
                pending = None
            if pending is None:
                pending, slot = [], desired
            pending.append((t_ns, c))
        if pending:
            self.finish(slot, pending)
        self.detect()
        self.compositor_gesture()

    def compositor_gesture(self):
        """A wheel gesture at 58.0-58.5 s that the render thread applies alone: present records flagged without UI,
        no UI frame. Its own random stream, so the UI frames above do not change."""
        rng = random.Random(self.spec["seed"] * 1000 + 7)
        self.gesture = []
        self.gesture_presents = []
        for i in range(30):
            t = 58_000_000_000 + i * INTERVAL
            vblank = math.ceil(t / INTERVAL) * INTERVAL
            self.seq += 1
            mono = vblank - 43_000_000 - rng.randint(1_000_000, 4_000_000)
            shown_ui = [f for f in self.frames if f["t0_ns"] <= vblank]
            drawing = vblank + rng.randint(200_000, 500_000)
            submitted = drawing + rng.randint(300_000, 700_000)
            self.gesture_presents.append({
                "flags": fp.PRESENT_NO_UI | fp.PRESENT_GPU_TIMED, "inputs": 1, "gpu_ns": rng.randint(500_000, 900_000),
                "commit": shown_ui[-1]["commit"], "vblank_ns": vblank, "target_ns": vblank + INTERVAL,
                "drawing_ns": drawing, "submitted_ns": submitted, "shown_ns": vblank + INTERVAL,
                "members": [(self.seq, mono)],
            })
            self.gesture.append((self.seq, mono))
        self.sparse_frame = next(f for f in self.frames if f["first_input_seq"] == 1)
        target = self.sparse_frame["t0_ns"] + self.sparse_frame["shown_ns"] + INTERVAL
        seq, _, arrival = self.sparse_wheel
        self.sparse_present = {
            "flags": fp.PRESENT_NO_UI | fp.PRESENT_ESTIMATED | fp.PRESENT_GPU_TIMED, "inputs": 1, "gpu_ns": 700_000,
            "commit": self.sparse_frame["commit"], "vblank_ns": target - INTERVAL, "target_ns": target,
            "drawing_ns": target - 2_000_000, "submitted_ns": target - 1_000_000, "shown_ns": target,
            "members": [(seq, arrival)],
        }
        self.ui_presents = {f["frame"]: self.ui_present(f) for f in self.frames}
        self.presents = sorted([*self.ui_presents.values(), self.sparse_present, *self.gesture_presents],
                               key=lambda p: p["drawing_ns"])
        for seq, present in enumerate(self.presents, 1):
            present["present_seq"] = seq
            present["input_to_shown_us"] = max(
                ((present["shown_ns"] - arrival) // 1000 for _, arrival in present["members"]), default=0)

    def ui_present(self, frame):
        t0, shown = frame["t0_ns"], frame["t0_ns"] + frame["shown_ns"]
        drawing = t0 + fp.ui_total(frame)
        return {
            "flags": fp.PRESENT_GPU_TIMED, "inputs": frame["inputs"], "gpu_ns": frame["gpu_ns"],
            "commit": frame["commit"],
            "vblank_ns": t0, "target_ns": t0 + INTERVAL, "drawing_ns": drawing,
            "submitted_ns": drawing + frame["render_ns"], "shown_ns": shown,
            "members": [(seq, arrival) for seq, _, arrival in frame["_inputs"]],
        }

    def cost(self, count, mean):
        total = worst = 0
        for _ in range(count):
            one = int(mean * self.rng.uniform(0.7, 1.3))
            total += one
            worst = max(worst, one)
        return total, worst

    def finish(self, slot, contributions) -> int:
        t0 = slot * INTERVAL
        parts = [self.expand(max(t0, t), c) for t, c in contributions]
        merged = {}
        causes, inputs, writes, actions = set(), [], defaultdict(int), []
        damage = upload = gpu_extra = 0
        for p in parts:
            for site, why, phase, op, flags, count, unchanged, mean in p["entries"]:
                key = (site, why, phase, op, flags)
                cur = merged.setdefault(key, {"count": 0, "unchanged": 0, "self_ns": 0, "max_ns": 0})
                cur["count"] += count
                cur["unchanged"] += unchanged
                if mean:
                    total, worst = self.cost(count, mean)
                    cur["self_ns"] += total
                    cur["max_ns"] = max(cur["max_ns"], worst)
            causes |= p["causes"]
            inputs += p["inputs"]
            for k, v in p["writes"].items():
                writes[k] += v
            damage += p["damage"]
            upload += p["upload"]
            gpu_extra += p["gpu"]
            actions += p["actions"]
            if "page" in p:
                self.page = p["page"]
                self.views.append((t0, p["page"]))
        entries = [dict(zip(("site", "why", "phase", "op", "flags"), k), **v) for k, v in merged.items()]
        main_why = entries[0]["why"] if entries else fp.why("Engine", 0)
        recorded = sum(e["count"] for e in entries if e["op"] == fp.OP["Record"])
        for op, mean in (("Encode", 150_000 + 2_000 * recorded), ("Upload", 40_000 + upload // 8)):
            total, worst = self.cost(1, mean)
            entries.append({"site": self.site["App"], "why": main_why, "phase": fp.PHASE[op], "op": fp.OP[op],
                            "flags": 0, "count": 1, "unchanged": 0, "self_ns": total, "max_ns": worst})
        ui = dict.fromkeys(fp.UI_FIELDS, 0)
        for e in entries:
            # Each op's self time once in the outer phase that ran it (D389, review F3), and in its nested metric.
            phase, op = fp.PHASES[e["phase"]], fp.OPS[e["op"]]
            if op in ("TimerRun", "MailAnswer"):
                ui["timers_mail"] += e["self_ns"]
            elif phase in UI_BOX:
                ui[UI_BOX[phase]] += e["self_ns"]
            nested = {"Effect": "effects", "Binding": "bindings", "Shape": "shape"}.get(op)
            if nested:
                ui[nested] += e["self_ns"]
        for field in ("input", "build", "layout", "paint", "commit"):
            ui[field] += self.rng.randint(5_000, 30_000)
        ui["forgiven"] = self.rng.randint(0, 200_000)
        render = sum(e["self_ns"] for e in entries if fp.PHASES[e["phase"]] in fp.RENDER_PHASES)
        render += self.rng.randint(150_000, 400_000)
        gpu = 800_000 + 15_000 * recorded + gpu_extra + self.rng.randint(0, 300_000)
        busy = fp.ui_total({"ui": ui}) + ui["forgiven"]
        taken = max(1, math.ceil((busy + render + gpu) / INTERVAL))
        missed = taken - 1
        jank = 0
        if missed:
            jank = 1 + max(range(3), key=lambda i: (busy, render, gpu)[i])
        oldest = min((mono for _, _, mono in inputs), default=None)
        shown = taken * INTERVAL
        count = defaultdict(int)
        for e in entries:
            op = fp.OPS[e["op"]]
            count[op] += e["count"]
            count[op + "~"] += e["unchanged"]
        nodes = 60 if self.page == 1 else 600
        counts = {
            "writes": sum(writes.values()), "effects": count["Effect"], "setups": count["Setup"],
            "unmounts": count["Unmount"], "remounts": count["Remount"], "bindings_ran": count["Binding"],
            "bindings_unchanged": count["Binding~"], "layout_asks": count["LayoutAsk"] + count["LayoutRun"],
            "layout_ran": count["LayoutRun"], "layout_unchanged": count["LayoutRun~"],
            "placements": count["LayoutRun"], "measures": count["LayoutRun"] // 2,
            "visits_resolved": count["LayoutAsk"] + count["LayoutRun"], "visits_walked": count["LayoutRun"],
            "visits_placed": count["LayoutRun"], "shaped": count["Shape"], "shaped_unchanged": count["Shape~"],
            "glyphs": 14 * count["Shape"], "chunks": nodes // 2, "chunks_recorded": count["Record"],
            "chunks_relaid": count["Record"] - count["Record~"], "chunks_repainted": count["Record"] - count["Record~"],
            "chunks_unchanged": count["Record~"], "chunks_moved": count["PropertyMove"],
            "chunks_visited": count["Record"] + count["PropertyMove"], "encoded": 1, "uploaded_bytes": upload,
            "atlas_bytes": 64 * count["Shape"], "damage_px": damage, "damage_rects": 1 if damage else 0,
            "layers": 4, "layers_kept": 3, "nodes": nodes, "access_sent": count["Binding"] - count["Binding~"],
            "allocations": 2 + 3 * count["Setup"], "allocated_bytes": 64 * (2 + 3 * count["Setup"]),
            "duplicate_keys": 0, "late_writes": 0,
        }
        frame = {
            "flags": 0, "detectors": 0, "window": WINDOW, "frame": len(self.frames) + 1, "commit": len(self.frames) + 1, "t0_ns": t0,
            "page": self.page, "cause_bits": sum(1 << fp.WHY[k] for k in causes),
            "first_input_seq": min((s for s, _, _ in inputs), default=0), "inputs": len(inputs), "ui": ui,
            "shown_ns": shown, "gpu_ns": gpu, "render_ns": render, "missed_vblanks": missed, "jank": jank,
            "input_to_shown_us": (t0 - oldest + shown) // 1000 if oldest is not None else 0, "counts": counts,
            "top_writes": [(self.signal[k], v) for k, v in sorted(writes.items(), key=lambda kv: -kv[1])],
            "entries": entries, "_inputs": inputs, "_actions": actions,
        }
        self.frames.append(frame)
        return slot + max(1, math.ceil(busy / INTERVAL))

    def detect(self):
        """The six rules of ADR-0051 s3.7 over the frame history, as FIELD-DETECT will run them."""
        streak, missed_at, waste_at = 0, [], []
        list_site, bar_site = self.site["List"], self.site["Scrollbar"]
        for f in self.frames:
            bits = 0
            c = f["counts"]
            work = c["layout_ran"] + c["chunks_recorded"] + c["encoded"]
            if f["cause_bits"] == 0 and work:
                bits |= 1 << 0
            scroll_only = f["cause_bits"] == 1 << fp.WHY["Scroll"]
            resident = any(e["flags"] & fp.ENTRY_RESIDENT and fp.why_kind(e["why"]) == "Scroll"
                           and e["site"] not in (list_site, bar_site) for e in f["entries"])
            streak = streak + 1 if scroll_only and resident else 0
            if streak >= 3:
                bits |= 1 << 1
            if c["remounts"]:
                bits |= 1 << 2
            if f["missed_vblanks"]:
                missed_at.append(f["t0_ns"])
            recent = [t for t in missed_at if f["t0_ns"] - t < 1_000_000_000]
            busy = fp.ui_total(f) + f["render_ns"] + f["gpu_ns"]
            if f["missed_vblanks"] and (len(recent) >= 3 or busy >= 50_000_000):
                bits |= 1 << 3
            if any(kind in ("click", "key", "type") for _, kind, _ in f["_inputs"]) and \
                    f["input_to_shown_us"] > max(3 * INTERVAL // 1000, 50_000):
                bits |= 1 << 4
            timed = [e for e in f["entries"] if fp.OPS[e["op"]] in fp.TIMED_OPS]
            unchanged = sum(e["unchanged"] for e in f["entries"])
            if unchanged >= 64 and 2 * sum(e["unchanged"] for e in timed) >= sum(e["count"] for e in timed):
                waste_at.append(f["t0_ns"])
            if len([t for t in waste_at if f["t0_ns"] - t < 1_000_000_000]) >= 3 and waste_at[-1] == f["t0_ns"]:
                bits |= 1 << 5
            f["detectors"] = bits

    # ---- payloads -------------------------------------------------------------------------------------------
    def gesture_metrics(self):
        latency = sorted((p["shown_ns"] - arrival) // 1000
                         for p, (_, arrival) in zip(self.gesture_presents, self.gesture))
        return {"latency_ms": latency[math.ceil(0.95 * len(latency)) - 1] / 1000,
                "frames": len(latency), "missed": 0, "distance_px": 36 * len(latency)}

    def gesture_incident(self):
        last = self.gesture_presents[-1]
        metadata = {"input_seq": self.gesture[0][0], "t0_ns": END_NS}
        present = None
        if self.label == "a":
            present = last
            metadata.update(present_seq=last["present_seq"], t0_ns=last["shown_ns"])
            last["flags"] |= 64
        return metadata, present

    def payloads(self):
        spec = self.spec
        anchor = spec["anchor_ms"]
        base = {"ddsource": "gui", "service": spec["service"], "version": spec["version"], "commit": spec["commit"],
                "session_id": self.session,
                "ddtags": f"env:field,version:{spec['version']},os:{spec['os']},arch:{spec['arch']}"}

        def log(kind, message, mono_ns, **fields):
            return {"message": message, "kind": kind, "status": fields.pop("status", "info"),
                    "date": anchor + mono_ns // 1_000_000, **fields, **base}

        logs = [log("session", "session start", 0, mono0_epoch_ms=anchor, os=spec["os"], arch=spec["arch"],
                    cpus=8, displays=[{"id": 0, "refresh_ns": INTERVAL}], telemetry_version=4,
                    gui=f"0.1.0 {spec['commit']}", telemetry="0.1.0", build="release")]
        rum = []
        sent = {"sites": set(), "names": set(), "pages": set()}
        baseline, second = set(), -1  # the 1 Hz baseline: the first frame of each second
        for f in self.frames:
            if f["t0_ns"] // 1_000_000_000 != second:
                second = f["t0_ns"] // 1_000_000_000
                baseline.add(f["frame"])
        incidents = self.incidents()
        gesture_incident, gesture_present = self.gesture_incident()
        for index in range(END_NS // 10**10):
            lo, hi = index * 10**10, (index + 1) * 10**10
            frames = [f for f in self.frames if lo <= f["t0_ns"] < hi]
            if not frames:
                continue
            for inc in incidents:
                if lo <= inc["t0_ns"] < hi:
                    logs.append(log("incident", f"perf {inc['detector']} on {inc['top'][0]['site']}", inc["t0_ns"],
                                    status="warn", **{"incident.kind": "perf", "incident.detector": inc["detector"],
                                                      "incident.signature": inc["signature"]},
                                    rules_version=RULES_VERSION,
                                    page=PAGES[inc["page"] - 1], frame=inc["frame"], window=WINDOW,
                                    t0_ns=inc["t0_ns"], top=inc["top"], jank=inc["jank"],
                                    latency_ms=inc["latency_ms"],
                                    blob=fp.blob_out(fp.encode_frames(inc["frames"], window=WINDOW))))
            if index == END_NS // 10**10 - 1:
                logs.append(log("incident", "input-latency", gesture_incident["t0_ns"], status="warn",
                                **{"incident.kind": "perf", "incident.detector": "input-latency",
                                   "incident.signature": self.gesture_signature()},
                                rules_version=RULES_VERSION, page=PAGES[1], window=WINDOW, top=[], latency_ms=self.gesture_metrics()["latency_ms"],
                                blob=fp.blob_out(fp.encode_frames([], [gesture_present] if gesture_present else [], WINDOW)),
                                **gesture_incident))
            sent_frames = [f for f in frames if f["detectors"] or f["missed_vblanks"] or
                           f["frame"] in baseline or f["_inputs"]]
            for start in range(0, len(sent_frames), 48):
                chunk = sent_frames[start:start + 48]
                logs.append(log("frames", "frame records", hi, window_index=index, frames=len(chunk),
                                blob=fp.blob_out(fp.encode_frames(chunk, window=WINDOW))))
            presents = [p for p in self.presents if lo <= p["vblank_ns"] < hi]
            if presents:
                logs.append(log("frames", "present records", hi, window_index=index, frames=0,
                                presents=len(presents), blob=fp.blob_out(fp.encode_frames([], presents, WINDOW))))
            stacks = defaultdict(lambda: dict.fromkeys(("count", "unchanged", "self_ns", "max_ns"), 0))
            for f in frames:
                for e in f["entries"]:
                    s = stacks[(f["page"], e["why"], e["phase"], e["site"], e["op"])]
                    for k in ("count", "unchanged", "self_ns"):
                        s[k] += e[k]
                    s["max_ns"] = max(s["max_ns"], e["max_ns"])
            profile = [dict(zip(("page", "why", "phase", "site", "op"), k), **v) for k, v in sorted(stacks.items())]
            delta = self.delta(sent, frames, incidents, lo, hi)
            telemetry = WINDOW_TELEMETRY if index == 0 else {}
            if index == 0:
                delta["names"].append([98, "z" * 253 + "…"])
                logs.append(log("frames", "frame records", hi, window_index=index, frames=0,
                                blob=fp.blob_out(fp.encode_frames([], window=WINDOW)), names_cut=2,
                                names={"sites": [], "names": [[99, "x" * 253 + "…"], [100, "y" * 253 + "…"]], "pages": []}))
            logs.append(log("window", "window profile", hi, window_index=index, rules_version=RULES_VERSION, t0_ns=lo,
                            dur_ns=min(hi, END_NS) - lo, frames=len(frames), frames_sent=len(sent_frames),
                            frames_unsent=len(frames) - len(sent_frames), presents_sent=len(presents), presents_unsent=0,
                            profile_folded=0, names=delta, pages=self.summaries(frames),
                            profile=fp.blob_out(fp.encode_profile(profile)), **telemetry))
        rum += self.rum_events()
        return logs, rum

    def gesture_signature(self):
        sig = 0xcbf29ce484222325
        # The detector, no site kinds (8 zero bytes: a gesture has no UI site) and the Scroll cause (D392).
        for byte in b"input-latency\x00" + bytes(8) + b"\x03\x00\x00\x00":
            sig = ((sig ^ byte) * 0x100000001b3) & 0xffffffffffffffff
        return f"{sig:016x}"

    def names(self):
        n = fp.Names()
        n.merge({"sites": self.site_table, "names": list(enumerate(SIGNALS, 1)), "pages": list(enumerate(PAGES, 1))})
        return n

    def delta(self, sent, frames, incidents, lo, hi):
        sites, names, pages = set(), set(), set()
        entries = [e for f in frames for e in f["entries"]]
        entries += [e for inc in incidents if lo <= inc["t0_ns"] < hi for f in inc["frames"] for e in f["entries"]]
        for e in entries:
            sites.add(e["site"])
            kind = fp.why_kind(e["why"])
            if kind in fp.SITE_WHYS:
                sites.add(e["why"] & fp.WHY_ID)
            elif kind == "Signal":
                names.add(e["why"] & fp.WHY_ID)
        for f in frames:
            pages.add(f["page"])
            names |= {n for n, _ in f["top_writes"]}
        parents = {row[0]: row[1] for row in self.site_table}
        for sid in list(sites):
            while parents.get(sid):
                sid = parents[sid]
                sites.add(sid)
        out = {
            "sites": [list(row) for row in self.site_table if row[0] in sites - sent["sites"]],
            "names": [[i, SIGNALS[i - 1]] for i in sorted(names - sent["names"])],
            "pages": [[i, PAGES[i - 1]] for i in sorted(pages - sent["pages"])],
        }
        sent["sites"] |= sites
        sent["names"] |= names
        sent["pages"] |= pages
        return out

    def summaries(self, frames):
        out = {}
        for page in sorted({f["page"] for f in frames}):
            fs = [f for f in frames if f["page"] == page]

            def spread(values):
                values = [v // 1000 for v in values]
                return {"p50": fp.percentile(values, 0.5), "p95": fp.percentile(values, 0.95), "max": max(values)}
            phases = {k: spread([f["ui"][k] for f in fs]) for k in fp.UI_FIELDS}
            phases["ui"] = spread([fp.ui_total(f) for f in fs])
            phases["render"] = spread([f["render_ns"] for f in fs])
            phases["gpu"] = spread([f["gpu_ns"] for f in fs])
            phases["shown"] = spread([f["shown_ns"] for f in fs])
            latency = [f["input_to_shown_us"] * 1000 for f in fs if f["inputs"]]
            if latency:
                phases["input_to_shown"] = spread(latency)
            jank = {name: sum(1 for f in fs if f["jank"] == i) for i, name in enumerate(fp.JANK) if i}
            timed = [e for f in fs for e in f["entries"] if fp.OPS[e["op"]] in fp.TIMED_OPS]
            out[PAGES[page - 1]] = {
                "frames": len(fs), "phases_us": phases, "jank": jank,
                "missed_vblanks": sum(f["missed_vblanks"] for f in fs),
                "waste": {"ops": sum(e["count"] for e in timed), "unchanged": sum(e["unchanged"] for e in timed),
                          "self_ns": sum(e["self_ns"] for e in timed), "waste_ns": sum(fp.waste_ns(e) for e in timed)},
            }
        return out

    def incidents(self):
        """One perf incident per signature per session minute (ADR-0051 s5)."""
        names = self.names()
        out, seen = [], set()
        for i, f in enumerate(self.frames):
            for bit, detector in enumerate(fp.DETECTORS):
                if not f["detectors"] >> bit & 1:
                    continue
                pool = [e for e in f["entries"] if fp.PHASES[e["phase"]] not in fp.RENDER_PHASES]
                if detector == "scroll-row-work":
                    pool = [e for e in pool if e["flags"] & fp.ENTRY_RESIDENT] or pool
                if detector == "remount":
                    pool = [e for e in pool if fp.OPS[e["op"]] == "Remount"] or pool
                if detector == "waste":
                    pool = sorted(pool, key=lambda e: -fp.waste_ns(e))[:1] or pool
                top = max(pool, key=lambda e: (e["self_ns"], e["count"]))
                signature = (detector, top["site"], fp.why_kind(top["why"]))
                minute = f["t0_ns"] // 60_000_000_000
                if (signature, minute) in seen:
                    continue
                seen.add((signature, minute))
                met = [f]
                j = i - 1
                while j >= 0 and len(met) < 6 and self.frames[j]["detectors"] >> bit & 1:
                    met.insert(0, self.frames[j])
                    j -= 1
                before = self.frames[max(0, j - 1):j + 1]
                blob_frames = (before + met)[-8:]
                agg = defaultdict(lambda: dict.fromkeys(("count", "unchanged", "self_ns"), 0))
                for g in met:
                    for e in g["entries"]:
                        a = agg[(e["site"], e["why"], e["phase"], e["op"])]
                        for k in a:
                            a[k] += e[k]
                ranked = sorted(agg.items(), key=lambda kv: (-kv[1]["self_ns"], kv[0]))
                if detector in ("scroll-row-work", "remount", "waste", "steady-redraw"):
                    key = (top["site"], top["why"], top["phase"], top["op"])
                    ranked.sort(key=lambda kv: kv[0] != key)
                top10 = [{"site": names.site(k[0]), "why": names.why(k[1]), "phase": fp.PHASES[k[2]],
                          "op": fp.OPS[k[3]], **v} for k, v in ranked[:10]]
                out.append({
                    "detector": detector, "signature": hashlib.sha256(repr(signature).encode()).hexdigest()[:16],
                    "frame": f["frame"], "t0_ns": f["t0_ns"], "page": f["page"], "top": top10,
                    "jank": fp.JANK[f["jank"]], "latency_ms": round(f["input_to_shown_us"] / 1000, 1),
                    "frames": blob_frames,
                })
        return out

    def rum_events(self):
        spec = self.spec
        anchor = spec["anchor_ms"]
        app_id = uuid_of("field-fixture-rum-application")
        views = []
        for n, (t, page) in enumerate(self.views):
            end = self.views[n + 1][0] if n + 1 < len(self.views) else END_NS
            views.append({"id": uuid_of(f"{self.session}-view-{n}"), "name": PAGES[page - 1], "t": t, "spent": end - t})

        def view_at(t):
            return [v for v in views if v["t"] <= t][-1]

        def event(kind, t_ns, **fields):
            v = view_at(t_ns)
            return {"type": kind, "date": anchor + t_ns // 1_000_000, "application": {"id": app_id},
                    "session": {"id": self.session, "type": "user"},
                    "view": {"id": v["id"], "url": f"app://{spec['service']}/{v['name']}", "name": v["name"]},
                    "service": spec["service"], "version": spec["version"], "source": "flutter",
                    "os": {"name": spec["os"]}, "_dd": {"format_version": 2}, **fields}
        out = []
        for v in views:
            visit = {"id": v["id"], "url": f"app://{spec['service']}/{v['name']}", "name": v["name"]}
            for version, spent, active in ((1, 0, True), (2, v["spent"], False)):
                out.append(event("view", v["t"], view=dict(visit, time_spent=spent, is_active=active),
                                 context={"mono_ns": v["t"]},
                                 _dd={"format_version": 2, "document_version": version}))
        gesture = [f for f in self.frames if any(k == "wheel" for _, k, _ in f["_inputs"])]
        for f in self.frames:
            for kind, (seq, input_kind, mono), target in f["_actions"]:
                p = self.ui_presents[f["frame"]]
                context = {"window": WINDOW, "frame": f["frame"], "input_seq": seq, "mono_ns": mono,
                           "input_kind": kind, "present_seq": p["present_seq"], "shown_ns": p["shown_ns"],
                           "components": target.split(">")}
                if kind == "scroll":
                    lat = [g["input_to_shown_us"] / 1000 for g in gesture]
                    context.update(latency_ms=round(fp.percentile(lat, 0.95), 1), frames=len(gesture),
                                   missed=sum(g["missed_vblanks"] for g in gesture), distance_px=36 * len(gesture))
                else:
                    context["latency_ms"] = (p["shown_ns"] - mono) / 1e6
                action_type = kind if kind in ("click", "scroll") else "custom"
                out.append(event("action", mono, action={"id": uuid_of(f"{self.session}-action-{seq}"),
                                                         "type": action_type, "target": {"name": target}},
                                 context=context))
        first_wheel, _, wheel_at = self.sparse_wheel
        for (seq, mono), first, metrics in (
                ((first_wheel, wheel_at), self.sparse_present,
                 {"latency_ms": (self.sparse_present["shown_ns"] - wheel_at) // 1000 / 1000,
                  "frames": 1, "missed": 0, "distance_px": 36}),
                (self.gesture[0], self.gesture_presents[0], self.gesture_metrics())):
            out.append(event("action", mono, action={"id": uuid_of(f"{self.session}-action-{seq}"), "type": "scroll",
                                                     "target": {"name": "App>Sidebar>AppDataPage>FileList"}},
                             context={"window": WINDOW, "frame": None, "present_seq": first["present_seq"],
                                      "input_seq": seq, "mono_ns": mono, "input_kind": "scroll",
                                      "shown_ns": first["shown_ns"], "components": PAGES[1].split(">") + ["FileList"],
                                      **metrics}))
        for f in self.frames:
            busy = fp.ui_total(f) + f["render_ns"]
            if busy >= 50_000_000:
                out.append(event("long_task", f["t0_ns"], long_task={"id": uuid_of(f"{self.session}-lt-{f['frame']}"),
                                                                    "duration": busy},
                                 context={"window": WINDOW, "frame": f["frame"], "mono_ns": f["t0_ns"]}))
        for inc in self.incidents():
            out.append(event("error", inc["t0_ns"], error={"id": uuid_of(f"{self.session}-err-{inc['signature']}"),
                                                          "message": f"perf {inc['detector']}", "source": "custom"},
                             context={"window": WINDOW, "frame": inc["frame"], "detector": inc["detector"],
                                      "signature": inc["signature"], "mono_ns": inc["t0_ns"]}))
        gesture_incident, _ = self.gesture_incident()
        at = gesture_incident.pop("t0_ns")
        signature = self.gesture_signature()
        out.append(event("error", at, error={"id": uuid_of(f"{self.session}-err-gesture"), "message": "input-latency",
                                             "source": "source"},
                         context={"window": WINDOW, "frame": None, "signature": signature,
                                  "detector": "input-latency", "mono_ns": at, **gesture_incident}))
        out.sort(key=lambda e: (e["date"], e["type"]))
        return out


def nested(flat: dict) -> dict:
    out = {}
    for key, value in flat.items():
        cur = out
        parts = key.split(".")
        for part in parts[:-1]:
            cur = cur.setdefault(part, {})
        cur[parts[-1]] = value
    return out


def iso(epoch_ms: int) -> str:
    return datetime.fromtimestamp(epoch_ms / 1000, timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%f")[:-3] + "Z"


def api_log(n, log):
    custom = {k: v for k, v in log.items() if k not in ("message", "status", "service", "date")}
    stamp = iso(log["date"])
    return {"id": f"AQAAAY{n:010d}", "type": "log", "attributes": {
        "service": log["service"], "status": log["status"], "message": log["message"], "timestamp": stamp,
        "tags": log["ddtags"].split(","), "attributes": nested(dict(custom, date=log["date"]))}}


def api_rum(n, event):
    """A RUM search item as Datadog returns it: the time is only the item's ISO `timestamp`, the event has no `date`."""
    stamp = iso(event["date"])
    inner = {k: v for k, v in event.items() if k != "date"}
    return {"id": f"AgAAAY{n:010d}", "type": "rum", "attributes": {
        "service": event["service"], "timestamp": stamp, "tags": [f"version:{event['version']}"], "attributes": inner}}


def build() -> dict:
    """File name -> text, deterministic."""
    files = {}
    seed = {"generator": "tools/fixtures/field/make.py", "adr": "ADR-0051", "interval_ns": INTERVAL,
            "sessions": {}, "defects": []}
    for label, spec in SESSIONS.items():
        sim = Sim(label, spec)
        sim.run()
        logs, rum = sim.payloads()
        if label == "a":
            files[f"{label}-logs.json"] = "[\n" + ",\n".join(json.dumps(x) for x in logs) + "\n]\n"
            files[f"{label}-rum.jsonl"] = "".join(json.dumps(x) + "\n" for x in rum)
        else:
            files[f"{label}-logs-api.jsonl"] = "".join(json.dumps(api_log(i, x)) + "\n" for i, x in enumerate(logs))
            files[f"{label}-rum-api.jsonl"] = "".join(json.dumps(api_rum(i, x)) + "\n" for i, x in enumerate(rum))
        seed["sessions"][label] = {"id": sim.session, "service": spec["service"], "version": spec["version"],
                                   "os": spec["os"], "seed": spec["seed"], "defects": list(spec["defects"]),
                                   "frames": len(sim.frames), "presents": len(sim.presents),
                                   "view_ids": [uuid_of(f"{sim.session}-view-{n}") for n in range(2)],
                                   "sparse": {"window": WINDOW, "frame": sim.sparse_frame["frame"],
                                              "ui_present": sim.ui_presents[sim.sparse_frame["frame"]]["present_seq"],
                                              "wheel_present": sim.sparse_present["present_seq"],
                                              "estimated_present": sim.sparse_present["present_seq"],
                                              "wheel_timings_ms": [(sim.sparse_present["drawing_ns"] -
                                                                    sim.sparse_wheel[2]) / 1e6, 1.0, 0.7],
                                              "shown_ns": {1: sim.ui_presents[sim.sparse_frame["frame"]]["shown_ns"],
                                                           2: sim.sparse_present["shown_ns"],
                                                           3: sim.ui_presents[sim.sparse_frame["frame"]]["shown_ns"]},
                                              "arrivals": {1: sim.sparse_frame["t0_ns"] - 3_123_456,
                                                           2: sim.sparse_frame["t0_ns"] - 2_234_567,
                                                           3: sim.sparse_frame["t0_ns"] - 1_345_678}},
                                   "gesture": {"first_input": sim.gesture[0][0],
                                               "first_present": sim.gesture_presents[0]["present_seq"],
                                               "incident_present": sim.gesture_presents[-1]["present_seq"]
                                               if label == "a" else None,
                                               "error_id": uuid_of(f"{sim.session}-err-gesture"),
                                               **sim.gesture_metrics()}}
        for name in spec["defects"]:
            seed["defects"].append(dict(DEFECTS[name], session=label, key=name))
    seed["absent"] = [dict(DEFECTS[name], session=label, key=name) for label, spec in SESSIONS.items()
                      for name in DEFECTS if name not in spec["defects"]]
    files["seed.json"] = json.dumps(seed, indent=1) + "\n"
    return files
