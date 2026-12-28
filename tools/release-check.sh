#!/usr/bin/env bash
# The RELEASE set (D562): every check of the workspace, on every crate. It is heavy and runs only at RELEASE, launched
# by the owner (D238). Read-only: it never rewrites a file. The steps before a commit are in AGENTS.md "Verification".
#
#   tools/release-check.sh [--flows] [--measure]
#     --flows     also run the composition flows (crates/shadcn/tests/flow_*.rs), plain and cold
#     --measure   also run the measure harnesses of tools/measures.txt: a major version n.0.0 (D475)
#   tools/release-check.sh --motion   # only the motion referee, over every page of the docs gallery
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
fail=0
step() { printf '\n== %s\n' "$1"; }

export CARGO_NET_OFFLINE=true
export RUSTUP_AUTO_INSTALL=0
motion=0
score=(python3 tools/score.py)
for a in "$@"; do
  case "$a" in
    --flows|--measure) score+=("$a") ;;
    --motion) motion=1 ;;
    *) echo "release-check: unknown argument: $a (--flows, --measure or --motion)" >&2; exit 2 ;;
  esac
done
if [ "$motion" = 1 ]; then
  [ "$#" = 1 ] || { echo "release-check: --motion runs alone" >&2; exit 2; }
  step "motion referee (gallery pages)"
  unset MOTION_CHECK_PAGE
  exec cargo test --locked -p shadcn --example docs motion_check_docs_pages
fi

step "D280 Clippy ban scope"
cargo test -q --locked -p gui --test component_lints disallowed_types_ || fail=1

step "a small change costs its own size, a loop no UI frame (D519, D521)"
cargo test -q --locked -p gui --test small_change || fail=1

step "motion referee (overlay, toast and hover walks)"
cargo test --locked -p shadcn --example docs motion_check_overlay || fail=1

step "public API (pinned rustdoc, release snapshots and fixtures)"
python3 tools/public_api.py --check-tools || exit 1
python3 tools/public_api.py || fail=1
PYTHONPATH=tools python3 -m unittest test_public_api.PublicApiFixtures || fail=1

# Only nightly rustdoc verifies the error codes on compile_fail blocks. `cargo +nightly-…` is rustup's nightly
# cargo, not tools/bin/cargo, so by default it would build in the shared target/ and in the user config's shared
# build-dir, and wait on their locks: it builds in this agent's own dir instead, as tools/bin/cargo sets both
# (D348 B3a, issue 969), apart from the pinned toolchain's artifacts. `--used` marks the agent dir used now,
# as the wrapper does, so the one-day prune keeps it (r1 S1).
nightly() {
  local dir; dir="$(tools/bin/target-dir --used)/nightly" || return 1
  CARGO_TARGET_DIR="$dir" CARGO_BUILD_BUILD_DIR="$dir/build" cargo +nightly-2026-09-07 "$@"
}
step "doctests (shadcn typed_part_errors)"
nightly test --offline --locked -p shadcn --doc typed_part_errors || fail=1
step "doctests (primitives)"
nightly test --offline --locked -p primitives --doc -- --test-threads=1 || fail=1

step "build (workspace, all targets, locked)"
cargo build -q --workspace --all-targets --locked || fail=1

# edgescan's fixtures are its test input, some of them broken on purpose.
step "fmt (every tracked .rs file)"
git ls-files -z -- '*.rs' ':!tools/edgescan/tests/fixtures/' | xargs -0 rustfmt --edition 2024 --check || fail=1

# D426. D434 keeps the scalar private. Only ratio.rs (including its
# general-grid adapter) may name Taffy's property, even by method path.
# crates/gui/tests/chrome_layout.rs cuts this scan out of the script and proves that it catches a violation.
step "aspect-ratio ownership (D426)"
python3 - <<'PY' || fail=1
import re
from pathlib import Path

layout = Path("crates/gui/src/layout")
failed = False
for path in sorted(layout.rglob("*.rs")):
    if path == layout / "engine/ratio.rs":
        continue
    for line, source in enumerate(path.read_text().splitlines(), 1):
        if re.search(r"\baspect_ratio\b", source):
            print(f"{path}:{line} access the ratio through layout/engine/ratio.rs")
            failed = True
raise SystemExit(failed)
PY

# D262, D269: a fn generic over a closure or element stays a shell. A standalone syn bin (no dependency of the
# library crates); its allowlist is tools/edgescan/allow.tsv.
step "generic-edge scan (gui, gui-tls, primitives, shadcn; tools/edgescan/allow.tsv)"
cargo run -q --release --locked --manifest-path tools/edgescan/Cargo.toml || fail=1
cargo test -q --release --locked --manifest-path tools/edgescan/Cargo.toml || fail=1

step "clippy -D warnings (every crate, all targets)"
for manifest in crates/*/Cargo.toml; do
  name="$(sed -n 's/^name *= *"\(.*\)"/\1/p' "$manifest" | head -1)"
  echo "-- $name"
  cargo clippy -q -p "$name" --all-targets --locked -- -D warnings || fail=1
done

step "dependency bans (cargo deny)"
cargo deny --offline -L error check bans || fail=1

# It runs the design shape test itself.
step "scoreboard ratchets"
"${score[@]}" || fail=1

if [ "$fail" = 0 ]; then
  echo "release-check: PASS"
else
  echo "release-check: FAIL"
  exit 1
fi
