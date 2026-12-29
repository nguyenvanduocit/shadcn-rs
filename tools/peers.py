#!/usr/bin/env python3
"""Provision the pinned rendering sources for this project's refx index."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[1]
PEERS = ROOT / "references"


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], text=True).strip()


def provision(name, slug, revision, *paths, sync):
    repo = PEERS / name
    url = f"https://github.com/{slug}.git"
    if sync and not repo.exists():
        repo.mkdir(parents=True)
        git(repo, "init", "-q")
        git(repo, "remote", "add", "origin", url)
        git(repo, "config", "remote.origin.promisor", "true")
        git(repo, "config", "remote.origin.partialclonefilter", "blob:none")
        git(repo, "fetch", "--no-tags", "--depth=1", "--filter=blob:none", "origin", revision)
        git(repo, "sparse-checkout", "set", "--cone", *paths)
        git(repo, "switch", "--detach", revision)
    if not (repo / ".git").is_dir():
        raise ValueError(f"missing checkout {repo}")
    if git(repo, "remote", "get-url", "origin") != url or git(repo, "rev-parse", "HEAD") != revision:
        raise ValueError(f"{name} differs from peers.lock, existing checkout left untouched")
    missing = [path for path in paths if not (repo / path).is_dir()]
    if missing or git(repo, "status", "--porcelain"):
        raise ValueError(f"{name} has local changes or missing paths {missing}")
    print(f"{name:14} {revision[:12]}  {len(paths)} paths", flush=True)


def research(rows, area, question):
    """Pair implementation hits with test or bug leads and print immutable links."""
    pins = {name: (slug, rev) for name, slug, rev, *_ in rows}
    pins["blink"] = pins["chromium"]
    base = ["refx", "peers", "--json", "--repos", "3", "--per", "2", "-a", area]
    for group, option in [("Implementation", "--no-tests"), ("Tests and bug references", "--evidence")]:
        hits = json.loads(subprocess.check_output([*base, option, "--", question], cwd=ROOT))
        print(group)
        found = False
        for hit in hits:
            name, path = hit["repo"], hit["path"]
            if name not in pins:
                continue
            slug, rev = pins[name]
            repo = PEERS / name
            if (git(repo, "rev-parse", "HEAD") != rev or not (repo / path).is_file()
                    or git(repo, "status", "--porcelain", "--", path)):
                raise ValueError(f"Stale source {name}/{path}, inspect peers.py status before citing")
            start, end = hit["start"], hit["end"]
            remote = ("third_party/blink/renderer/" if name == "blink" else "") + path
            print(f"  references/{name}/{path}:{start}-{end}  {hit['name'] or hit['kind']}  #{hit['id']}")
            print(f"  https://github.com/{slug}/blob/{rev}/{quote(remote)}#L{start}-L{end}")
            found = True
        if not found:
            print("  No pinned hits in this slice. Check sparse paths and the upstream issue tracker.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["sync", "status", "index", "research"])
    parser.add_argument("terms", nargs="*", help="research AREA QUESTION")
    parser.add_argument("--embed", action="store_true", help="also build semantic vectors after index")
    args = parser.parse_args()
    if args.embed and args.action != "index":
        parser.error("--embed requires index")
    sync = args.action == "sync"
    rows = [row.split() for row in Path(__file__).with_name("peers.lock").read_text().splitlines()]
    if args.action == "research":
        if len(args.terms) < 2:
            parser.error("research needs an area and a question")
        return research(rows, args.terms[0], " ".join(args.terms[1:]))
    if args.terms:
        parser.error("only research accepts search terms")
    for row in rows:
        provision(*row, sync=sync)
    # refx skips third_party. Give Blink its own source root.
    blink = PEERS / "blink"
    renderer = Path("chromium/third_party/blink/renderer")
    if sync and not blink.exists() and not blink.is_symlink():
        blink.symlink_to(renderer, target_is_directory=True)
    if not blink.is_dir() or blink.resolve() != (PEERS / renderer).resolve():
        raise ValueError("references/blink must point at Chromium's Blink renderer")
    if args.action == "index":
        subprocess.run(["refx", "index"], cwd=ROOT, check=True)
        if args.embed:
            subprocess.run(["refx", "embed", "--devices", "metal"], cwd=ROOT, check=True)
        subprocess.run(["refx", "stats"], cwd=ROOT, check=True)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
