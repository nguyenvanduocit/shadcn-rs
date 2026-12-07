#!/usr/bin/env python3
"""Linker gate: runs the system linker driver (`cc`) with at most N links at once on this machine.

A chatcn test binary links about 4 GB of objects and Apple ld holds more than 4 GB of memory doing it. Cargo
starts every ready link at once, so eight of them on a 16 GiB machine swapped for 28 minutes, and three at
once still left 35% free with five rustc beside them (BUILD-RAM). Each big link first takes one of N slots
(an exclusive lock on a file); N keeps 8 GiB for the OS, the editors and the compilers, then gives each
link 8 GiB: one on 16 GiB, three on 32 GiB; at least one, or LINK_GATE_SLOTS. Every cargo and forge
process on the machine shares the same slots.

A dev or test link is also stripped here, by the linker (`-S`, no debug symbols), while it holds its slot:
`[profile.dev] strip = "none"` stops rustc running rust-objcopy on the finished binary after the slot is
free, which for a 1 GB binary is one more full read and write of it outside the gate.
"""
import fcntl
import os
import subprocess
import sys
import time

SLOT_DIR = os.path.join(os.path.expanduser("~"), ".cache", "shadcn-rs-link-gate")


def slots() -> int:
    asked = os.environ.get("LINK_GATE_SLOTS", "")
    if asked.isdigit() and int(asked) > 0:
        return int(asked)
    try:
        out = subprocess.run(["sysctl", "-n", "hw.memsize"], capture_output=True, text=True, check=True).stdout
        return max(1, (int(out) - (8 << 30)) // (8 << 30))
    except (OSError, ValueError, subprocess.CalledProcessError):
        return 1


def acquire(n: int) -> int:
    os.makedirs(SLOT_DIR, exist_ok=True)
    fds = [os.open(os.path.join(SLOT_DIR, str(i)), os.O_RDWR | os.O_CREAT, 0o644) for i in range(n)]
    while True:
        for i, fd in enumerate(fds):
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                continue
            for other in fds[:i] + fds[i + 1 :]:
                os.close(other)
            return fd
        time.sleep(0.2)


def args_of(argv: list[str]) -> list[str]:
    out = []
    for arg in argv:
        if arg.startswith("@") and os.path.isfile(arg[1:]):
            with open(arg[1:], encoding="utf-8", errors="replace") as f:
                out.extend(line.strip().strip('"') for line in f)
        else:
            out.append(arg)
    return out


def input_bytes(argv: list[str]) -> int:
    total = 0
    for arg in args_of(argv):
        if arg.endswith((".o", ".rlib", ".a")):
            try:
                total += os.stat(arg).st_size
            except OSError:
                pass
    return total


# Build scripts, proc-macros and small binaries link in well under a second: they never wait behind a big link.
BIG = 256 << 20


def dev_output(argv: list[str]) -> bool:
    """The output goes to a `debug` profile directory: dev and test builds, never release or dist."""
    args = args_of(argv)
    for i, arg in enumerate(args[:-1]):
        if arg == "-o":
            return f"{os.sep}debug{os.sep}" in os.path.abspath(args[i + 1])
    return False


def main() -> int:
    argv = sys.argv[1:]
    if dev_output(argv):
        argv = [*argv, "-Wl,-S"]
    if input_bytes(argv) < BIG:
        return subprocess.call(["cc", *argv])
    fd = acquire(slots())
    try:
        return subprocess.call(["cc", *argv])
    finally:
        os.close(fd)


sys.exit(main())
