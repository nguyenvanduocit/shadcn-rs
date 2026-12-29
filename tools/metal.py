#!/usr/bin/env python3
"""macOS shader development for shadcn-rs. No global Xcode or shell changes."""
import argparse
import os
from pathlib import Path
import platform
import shlex
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "reports" / "metal"
CHECKS = {
    "canvas": "the_window_shows_the_canvas_pixel_for_pixel_with_the_copy_clearing",
    "overlay": "an_overlay_over_a_resized_window_stays_with_the_frame_in_its_corner",
    "damage": "sparse_damage_stays_bounded_and_none_leave_the_screen",
    "scatter": "dots_are_culled_and_kept_in_order",
    "m4": "m4_column_963_keeps_its_phase_when_the_texture_starts_at_minus_four",
    "bars": "a_bar_style_change_writes_only_its_style",
    "portable": "passes_agree_with_rust_for_every_gang",
}


def run(*args, env=None, collect=False):
    print("+", shlex.join(map(str, args)), flush=True)
    return subprocess.run(args, cwd=ROOT, env=env, check=True, text=True,
                          stdout=subprocess.PIPE if collect else None).stdout


def doctor():
    print(platform.platform(), platform.machine(), flush=True)
    run("xcode-select", "-p")
    run("xcodebuild", "-version")
    for name in ("metal", "metallib", "metal-objdump", "xctrace"):
        run("xcrun", "--find", name)
    templates = run("xcrun", "xctrace", "list", "templates", collect=True)
    for template in ("Metal System Trace", "CPU Counters"):
        print(template, "available" if template in templates else "unavailable")


def build():
    OUT.mkdir(parents=True, exist_ok=True)
    library = OUT / "present.metallib"
    with tempfile.TemporaryDirectory(dir=OUT) as work:
        air = Path(work) / "present.air"
        output = Path(work) / library.name
        run("xcrun", "-sdk", "macosx", "metal", "-std=macos-metal2.3", "-Wall", "-Werror",
            "-gline-tables-only", "-frecord-sources", "-c", "crates/gui-display/present.metal",
            "-o", air)
        run("xcrun", "-sdk", "macosx", "metallib", air, "-o", output)
        output.replace(library)
    print(library)


def fresh(name, suffix):
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / (name + suffix)
    if path.exists() or path.is_symlink():
        raise SystemExit(f"Output exists: {path}. Choose a new --name.")
    return path


def check(args):
    env = dict(os.environ, WGPU_BACKEND="metal", GUI_COLD_CHECK="1")
    env.pop("GUI_METAL_CAPTURE", None)
    env.pop("GUI_REQUIRE_METAL_TILE", None)
    if args.require_tile:
        env["GUI_REQUIRE_METAL_TILE"] = "1"
    if args.validate:
        env.update(MTL_DEBUG_LAYER="1", MTL_SHADER_VALIDATION="1")
    capture = args.command == "capture" or args.capture_canvas
    if capture:
        path = fresh(args.name, ".gputrace")
        env.update(MTL_CAPTURE_ENABLED="1", GUI_METAL_CAPTURE=str(path))
        if args.command == "smoke":
            env["GUI_CAPTURE_WINDOW_ONLY"] = "1"
    selected = [CHECKS[args.case]] if args.case else list(CHECKS.values())
    output = run("cargo", "test", "--locked", "-p", "gui", "--lib", "--",
                 "--nocapture", "--test-threads=1", *selected, env=env, collect=True)
    print(output, end="")
    for case in selected:
        if not any(f"::{case} " in line for line in output.splitlines()):
            raise SystemExit(f"Missing test: {case}. Update CHECKS.")
    if capture:
        if not path.exists() or (path.is_dir() and not any(path.iterdir())):
            raise SystemExit("No GPU capture. Check Metal support, capture permissions and attached debuggers.")
        print(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("doctor", help="inspect Xcode, shader tools and Instruments")
    commands.add_parser("build", help="compile native MSL with source information")
    for name in ("smoke", "capture"):
        sub = commands.add_parser(name, help="run filtered checks" if name == "smoke" else "capture one GPU submission")
        choices = CHECKS if name == "smoke" else ("canvas", "scatter", "m4", "bars")
        sub.add_argument("--case", choices=choices, default="canvas" if name == "capture" else None)
        sub.add_argument("--validate", action="store_true", help="Metal API and shader validation")
        sub.add_argument("--require-tile", action="store_true", help="fail if canvas uses WGSL")
        sub.add_argument("--name", default="frame")
        if name == "smoke":
            sub.add_argument("--capture-canvas", action="store_true", help="also capture the first window submission")
    trace = commands.add_parser("trace", help="record a bounded Metal System Trace of an existing app")
    trace.add_argument("pid", type=int)
    trace.add_argument("--seconds", type=int, choices=range(1, 61), default=10, metavar="1..60")
    trace.add_argument("--name", default="system")
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("requires macOS and full Xcode")
    name = getattr(args, "name", "default")
    if not name or not all(c.isalnum() or c in "-_" for c in name):
        parser.error("--name accepts letters, digits, '-' and '_'")
    if getattr(args, "require_tile", False) and args.case not in (None, "canvas"):
        parser.error("--require-tile needs the canvas case")
    if getattr(args, "capture_canvas", False) and args.case not in (None, "canvas"):
        parser.error("--capture-canvas needs the canvas case")
    if args.command == "doctor":
        doctor()
    elif args.command == "build":
        build()
    elif args.command == "trace":
        if args.pid <= 0:
            parser.error("supply a positive PID")
        run("xcrun", "xctrace", "record", "--template", "Metal System Trace",
            "--attach", str(args.pid), "--time-limit", f"{args.seconds}s",
            "--output", fresh(name, ".trace"))
    else:
        check(args)


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        if error.stdout:
            print(error.stdout, file=sys.stderr)
        sys.exit(error.returncode)
    except OSError as error:
        sys.exit(str(error))
