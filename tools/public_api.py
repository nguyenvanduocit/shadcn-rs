"""Check the release API. Use --write to accept a reviewed change.

Install the renderer with cargo install cargo-public-api --version 0.53.0 --locked.
The dated rustdoc toolchain and the renderer jointly define the snapshot format.
"""

import argparse
import difflib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NIGHTLY = "nightly-2026-09-07"
CRATES = ("gui", "primitives", "shadcn")


def renderer_path():
    local = ROOT / "target/api-tools/bin/cargo-public-api"
    renderer = local if local.is_file() and os.access(local, os.X_OK) else shutil.which("cargo-public-api")
    if renderer is None:
        raise SystemExit("Install the renderer with cargo install --locked cargo-public-api --version 0.53.0")
    version = subprocess.check_output([renderer, "public-api", "--version"], text=True).strip()
    if version != "cargo-public-api 0.53.0":
        raise SystemExit(f"Found {version}. Install with cargo install --locked cargo-public-api --version 0.53.0")
    return renderer


def check_toolchain():
    rustup = shutil.which("rustup")
    if not rustup or subprocess.run(
        [rustup, "which", "--toolchain", NIGHTLY, "rustdoc"], capture_output=True,
        env={**os.environ, "RUSTUP_AUTO_INSTALL": "0"},
    ).returncode:
        raise SystemExit(f"Install the snapshot toolchain with rustup toolchain install {NIGHTLY}")


def nightly_target_dir():
    """The target dir of the nightly rustdoc run and the environment that selects it (D348 B3a, issue 969).

    `cargo +nightly-…` is rustup's nightly cargo, not tools/bin/cargo, so by default it would build in the
    shared target/ and in the user config's shared build-dir, and wait on their locks. It builds in this
    agent's own dir instead, as tools/bin/cargo sets both, apart from the pinned toolchain's artifacts; the
    nightly doctests in tools/release-check.sh do the same. `--used` marks the agent dir used now, as the
    wrapper does, so the one-day prune keeps it.
    """
    agent = subprocess.check_output(["sh", str(ROOT / "tools" / "bin" / "target-dir"), "--used"], text=True).strip()
    out = Path(agent) / "nightly"
    return out, {**os.environ, "CARGO_TARGET_DIR": str(out), "CARGO_BUILD_BUILD_DIR": str(out / "build")}


def exported_types(data):
    """Choose one importable path per local type, preferring its defining module."""
    items = data["index"]
    paths = {}

    def visit(key, path, reexports, ancestors):
        item = items.get(key)
        if item is None or item["crate_id"] != 0 or key in ancestors:
            return
        kind = next(iter(item["inner"]))
        if kind in ("struct", "enum"):
            defined = tuple(data["paths"].get(key, {}).get("path", ()))
            # A facade may expose both typed::Position and its shorter alias Position.
            # Keep the public path that preserves the type's original module names.
            suffix = 0
            for public_name, original_name in zip(reversed(path), reversed(defined)):
                if public_name != original_name:
                    break
                suffix += 1
            rank = (path != defined, -suffix, reexports, len(path), path)
            if key not in paths or rank < paths[key]:
                paths[key] = rank
        elif kind == "module":
            nested = ancestors | {key}
            for child_id in item["inner"]["module"]["items"]:
                child = items.get(str(child_id))
                if child is None or child["visibility"] != "public":
                    continue
                use = child["inner"].get("use")
                if use:
                    target = str(use["id"])
                    if use["is_glob"]:
                        # Enum globs export variants. Only module globs can export types.
                        if "module" in items.get(target, {}).get("inner", {}):
                            visit(target, path, reexports + 1, nested)
                    elif use["name"] != "_":
                        visit(target, (*path, use["name"]), reexports + 1, nested)
                elif "module" in child["inner"] or "struct" in child["inner"] or "enum" in child["inner"]:
                    visit(str(child_id), (*path, child["name"]), reexports, nested)

    root = str(data["root"])
    visit(root, (items[root]["name"],), 0, set())
    return {key: "::".join(rank[-1]) for key, rank in paths.items()}


def shapes(document):
    """Add the construction and matching contracts that public-api's signatures omit."""
    data = json.loads(document.read_bytes())
    items = data["index"]
    for key, path in exported_types(data).items():
        item = items[key]
        kind = next(iter(item["inner"]))
        definition = item["inner"][kind]
        open_ended = "non_exhaustive" in item["attrs"]
        if kind == "struct":
            form = definition["kind"]
            private = False
            if isinstance(form, dict):
                if "plain" in form:
                    private = form["plain"]["has_stripped_fields"]
                    fields = form["plain"]["fields"]
                else:
                    fields = form["tuple"]
                private |= any(f is None or items[str(f)]["visibility"] != "public" for f in fields)
            mode = "non_exhaustive" if open_ended else "opaque" if private else "literal"
            yield f"shape struct {path} {mode}" + (" private_fields" if private else "")
        else:
            yield f"shape enum {path} " + ("non_exhaustive" if open_ended else "exhaustive")
            for variant_id in definition["variants"]:
                variant = items[str(variant_id)]
                form = variant["inner"]["variant"]["kind"]
                fields = []
                if isinstance(form, dict):
                    ids = form["struct"]["fields"] if "struct" in form else form["tuple"]
                    for i, field_id in enumerate(ids):
                        if field_id is None:
                            fields.append(f"{i}:private")
                        else:
                            field = items[str(field_id)]
                            # Unqualified enum fields inherit the enum's visibility.
                            visibility = "public" if field["visibility"] == "default" else field["visibility"]
                            fields.append(f"{field['name'] or i}:{visibility}")
                    if "struct" in form and form["struct"]["has_stripped_fields"]:
                        fields.append("stripped_fields")
                mode = "non_exhaustive" if "non_exhaustive" in variant["attrs"] else "exhaustive"
                layout = next(iter(form)) if isinstance(form, dict) else form
                yield " ".join([f"shape variant {path}::{variant['name']}", mode, layout, *fields])


def signatures(document):
    renderer = renderer_path()
    listing = subprocess.check_output([
        renderer, "public-api", "--color=never", "--omit", "blanket-impls", "--rustdoc-json", document,
    ], text=True)
    return "".join(line + "\n" for line in sorted([*listing.splitlines(), *shapes(document)]))


def matches(snapshot, current):
    return snapshot.is_file() and snapshot.read_bytes() == current.encode()


def closed_values():
    approved = {}
    for line in (ROOT / "tools/api_closed_values.tsv").read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        path, _, reason = line.partition("\t")
        if not reason.strip() or path in approved:
            raise SystemExit(f"Expected a unique closed-value path and a reason: {line!r}")
        approved[path] = reason
    return approved


def unapproved_literals(listing, approved):
    return {line.split()[2] for line in listing.splitlines()
            if line.startswith("shape struct ") and line.endswith(" literal")} - approved.keys()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--check-tools", action="store_true", help="verify the installed offline prerequisites")
    args = parser.parse_args()
    check_toolchain()
    renderer_path()
    if args.check_tools:
        return 0
    changed = False
    updates = {}
    approved = closed_values()
    unapproved = set()
    # An explicit native target keeps HTML docs built concurrently in the same target dir
    # from replacing the JSON directory.
    host = subprocess.check_output(["rustc", "+" + NIGHTLY, "-vV"], text=True)
    target = next(line.removeprefix("host: ") for line in host.splitlines() if line.startswith("host: "))
    out, env = nightly_target_dir()
    # One run for the three: a run for each checks gui again for every crate above it.
    env["RUSTDOCFLAGS"] = "-Zunstable-options --output-format=json --document-hidden-items"
    subprocess.run([
        "cargo", "+" + NIGHTLY, "doc", "--offline", "--lib", "--no-deps", "--locked", "--target", target,
        *(arg for crate in CRATES for arg in ("-p", crate)),
    ], cwd=ROOT, check=True, env=env)
    for crate in CRATES:
        current = signatures(out / target / "doc" / f"{crate}.json")
        unapproved.update(unapproved_literals(current, approved))
        snapshot = ROOT / f"docs/api/{crate}.txt"
        if args.write:
            updates[snapshot] = current.encode()
        elif not matches(snapshot, current):
            previous = snapshot.read_text() if snapshot.exists() else ""
            sys.stderr.writelines(difflib.unified_diff(
                previous.splitlines(True), current.splitlines(True), str(snapshot), "current API",
            ))
            changed = True
    if unapproved:
        print("Literal structs need a reviewed closed-value reason in tools/api_closed_values.tsv:", file=sys.stderr)
        print("\n".join(sorted(unapproved)), file=sys.stderr)
        return 1
    for snapshot, contents in updates.items():
        snapshot.write_bytes(contents)
    return int(changed)


if __name__ == "__main__":
    sys.exit(main())
