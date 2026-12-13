"""Count executed arm64 instructions per symbol in one layout_bench cold1 run.

Run on macOS under Python 3.12 with pyqbdi 0.12.1. Pass the saved and current
executables separately. The total excludes system libraries and kernel work.
Use the uninstrumented binaries for the retired-instruction gate.
"""

import os
import subprocess
import sys
from bisect import bisect_right
from collections import Counter
from pathlib import Path

import pyqbdi


def pyqbdipreload_on_run(vm, start, stop):
    image = next(m for m in pyqbdi.getCurrentProcessMaps() if m.range.contains(start))
    assert image.name.startswith("layout_bench")
    base = image.range.start
    counts = Counter()

    def block(vm, state, gpr, fpr, data):
        counts[state.basicBlockStart, state.basicBlockEnd] += 1
        return pyqbdi.CONTINUE

    vm.removeAllInstrumentedRanges()
    vm.addInstrumentedRange(base, image.range.end)
    vm.addVMEventCB(pyqbdi.BASIC_BLOCK_ENTRY, block, None)
    completed = vm.run(start, stop)
    result = vm.getGPRState().x0
    vm.deleteAllInstrumentations()
    for (first, last), hits in sorted(counts.items()):
        print(f"{first-base:x} {last-base:x} {hits}")
    print(f"end {completed} {result}", flush=True)
    return result if completed else 1


def profile(executable, rows):
    # The first text symbol is the Mach-O header. QBDI reports image-relative
    # offsets, so the executable's randomized load address cancels out.
    symbols = []
    for line in subprocess.check_output(["nm", "-n", executable], text=True).splitlines():
        fields = line.split(maxsplit=2)
        if len(fields) == 3 and fields[1] in ("t", "T"):
            symbols.append((int(fields[0], 16), fields[2]))
    base = symbols[0][0]
    starts = [address - base for address, _ in symbols]
    run = subprocess.check_output(
        [sys.executable, "-m", "pyqbdipreload", __file__, str(executable), rows, "cold1", "1"],
        env=dict(os.environ, GUI_LAYOUT_THREADS="1"),
        text=True,
    )
    lines = run.splitlines()
    if lines.pop() != "end True 0":
        raise SystemExit("incomplete profile")
    costs = Counter()
    for line in lines:
        if not line or line.startswith(("benchmark ", "cold1 ")):
            continue
        first, last, hits = line.split()
        start = int(first, 16)
        _, name = symbols[bisect_right(starts, start) - 1]
        costs[name] += (int(last, 16) - start) // 4 * int(hits)
    print("instructions\tsymbol")
    for name, count in costs.most_common():
        print(f"{count}\t{name}")


if __name__ == "__main__" and "PYQBDI_TOOL" not in os.environ:
    if len(sys.argv) not in (2, 3) or not Path(sys.argv[1]).name.startswith("layout_bench"):
        raise SystemExit("usage: ima-edge-profile.py path/to/layout_bench [rows]")
    profile(Path(sys.argv[1]).resolve(), sys.argv[2] if len(sys.argv) == 3 else "5000")
