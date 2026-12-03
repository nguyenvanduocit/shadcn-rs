#!/usr/bin/env bash
# The pre-commit set (D106, D115): what every task runs before it commits. Read-only: it never rewrites a file.
#
#   tools/check.sh            # build, fmt, clippy, deny bans, bounded overlay motion walks, score
#   tools/check.sh --flows    # also run the composition flows (plain and cold) and the measure harnesses
#   tools/check.sh --motion   # run the motion referee over the docs gallery
#
# Test runs stay narrow (D106): the task runs the tests of what it changed itself; this script does not run
# `cargo test --workspace`.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
fail=0
step() { printf '\n== %s\n' "$1"; }

export CARGO_NET_OFFLINE=true
export RUSTUP_AUTO_INSTALL=0
if [ "${1:-}" = "--motion" ]; then
  step "motion referee (gallery pages)"
  unset MOTION_CHECK_PAGE
  exec cargo test --locked -p shadcn --example docs motion_check_docs_pages
fi
step "motion referee (overlay, toast and hover walks)"
cargo test --locked -p shadcn --example docs motion_check_overlay || fail=1
step "public API (pinned rustdoc, release snapshots and fixtures)"
python3 tools/public_api.py --check-tools || exit 1
python3 tools/public_api.py || fail=1
PYTHONPATH=tools python3 -m unittest test_public_api.PublicApiFixtures || fail=1
# Only nightly rustdoc verifies the error codes on compile_fail blocks.
cargo +nightly-2026-09-07 test --offline --locked -p shadcn --doc typed_part_errors || fail=1
cargo +nightly-2026-09-07 test --offline --locked -p primitives --doc -- --test-threads=1 || fail=1

step "build (workspace, all targets, locked)"
cargo build -q --workspace --all-targets --locked || fail=1

step "fmt (changed .rs files only; never cargo fmt --all in the shared tree)"
changed="$( { git diff --name-only HEAD; git ls-files --others --exclude-standard; } | grep '\.rs$' | sort -u || true)"
if [ -n "$changed" ]; then
  # shellcheck disable=SC2086
  rustfmt --edition 2024 --check $(for f in $changed; do [ -f "$f" ] && echo "$f"; done) || fail=1
else
  echo "no changed .rs files"
fi

step "clippy -D warnings (touched crates)"
crates="$(printf '%s\n' "$changed" | sed -n 's#^crates/\([^/]*\)/.*#\1#p' | sort -u)"
for c in $crates; do
  name="$(sed -n 's/^name *= *"\(.*\)"/\1/p' "crates/$c/Cargo.toml" | head -1)"
  echo "-- $name"
  cargo clippy -q -p "$name" --all-targets --locked -- -D warnings || fail=1
done

step "dependency bans (cargo deny)"
if command -v cargo-deny >/dev/null; then cargo deny --offline -L error check bans || fail=1; else echo "cargo-deny not installed: skipped"; fi

step "Design shape"
cargo test --locked -p shadcn --lib design::tests::shape -- --exact || fail=1

step "scoreboard ratchets"
if [ "${1:-}" = "--flows" ]; then python3 tools/score.py --flows --measure || fail=1; else python3 tools/score.py || fail=1; fi

[ "$fail" = 0 ] && echo "check: PASS" || { echo "check: FAIL"; exit 1; }
