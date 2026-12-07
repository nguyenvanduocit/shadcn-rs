#!/usr/bin/env python3
"""Linker gate: runs the system linker driver (`cc`) with at most N links at once on this machine.

A chatcn test binary links about 4 GB of objects and Apple ld holds more than 4 GB of memory doing it. Cargo
starts every ready link at once, so eight of them on a 16 GiB machine swapped for 28 minutes, and three at
once still left 35% free with five rustc beside them (BUILD-RAM). Each big link first takes one of N slots
(an exclusive lock on a file); N keeps 8 GiB for the OS, the editors and the compilers, then gives each
link 8 GiB: one on 16 GiB, three on 32 GiB; at least one, or LINK_GATE_SLOTS. Every cargo and forge
process on the machine shares the same slots.

A dev or test link is also stripped here, by the linker, while it holds its slot: `-S` drops debug symbols.
`[profile.dev] strip = "none"` stops rustc running rust-objcopy on the finished binary after the slot is free
(one more full read and write of a 2 GB file outside the gate). A huge link (over 2 GiB of inputs: chatcn's)
also drops local symbols (`-x`). They are most of such a binary: rustc's v0 mangling writes every generic
argument into a name, 352 bytes at the median for chatcn's closures, so the merged chatcn test binary was
1.96 GB, 1.46 GB of it the names of 4.1 million local symbols, a hair under dyld's 2 GB limit (BUILD-RAM).
Legacy mangling would shorten them at the source but is `-Z` only on this stable compiler. Without them a
backtrace names exported frames only; a panic still prints its message and file:line. Smaller links keep
them (gui's `fork_owns_only_its_own` reads a frame name). Release and dist builds are never stripped here.

LINK_GATE_LOG=<file> appends each link's input bytes and its last arguments, to check what a link was given.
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
    out = output_of(args_of(argv))
    return bool(out) and f"{os.sep}debug{os.sep}" in os.path.abspath(out)


# Over this, a dev link drops local symbols too: its binary would near dyld's 2 GB limit.
HUGE = 2 << 30


def output_of(args: list[str]) -> str:
    for i, arg in enumerate(args[:-1]):
        if arg == "-o":
            return args[i + 1]
    return ""


def without_local_symbols(argv: list[str]) -> list[str]:
    """Every argument, response files expanded, with `-x` in place of Forge's
    `-non_global_symbols_strip_list <file>` (ld keeps that list over `-x`; `-x` strips a superset of it).
    The arguments go back through a response file beside the output: a chatcn link has too many for argv."""
    args, kept, skip = args_of(argv), [], False
    for arg in args:
        if skip:
            skip = False
        elif arg == "-Wl,-non_global_symbols_strip_list":
            skip = True
        else:
            kept.append(arg)
    kept.append("-Wl,-x")
    path = output_of(args) + ".link-args"
    with open(path, "w", encoding="utf-8") as f:
        for arg in kept:
            f.write('"' + arg.replace("\\", "\\\\").replace('"', '\\"') + '"\n')
    return [f"@{path}"]


def main() -> int:
    argv = sys.argv[1:]
    size = input_bytes(argv)
    if dev_output(argv):
        argv = without_local_symbols([*argv, "-Wl,-S"]) if size > HUGE else [*argv, "-Wl,-S"]
    log = os.environ.get("LINK_GATE_LOG", "")
    if log:
        with open(log, "a", encoding="utf-8") as f:
            f.write(f"{size} {' '.join(args_of(argv)[-3:])}\n")
    if size < BIG:
        return subprocess.call(["cc", *argv])
    fd = acquire(slots())
    try:
        return subprocess.call(["cc", *argv])
    finally:
        os.close(fd)


sys.exit(main())
