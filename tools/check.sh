#!/usr/bin/env bash
# The pre-commit set (D106, D115, D238): what every task runs before it commits. Read-only: it never rewrites a file.
#
#   tools/check.sh [PATH...]  # fmt, clippy and check scoped to the touched crates, then score; PATHs (your
#                             # task's claimed paths) limit the scope to your files in the shared tree
#   tools/check.sh --flows    # also run the composition flows (plain and cold) and the measure harnesses
#   tools/check.sh --motion   # run the motion referee over the docs gallery
#   tools/check.sh --full     # RELEASE only (owner): every step on every crate, workspace build of all targets
#
# D238: the default run is scoped to what changed. It links no test binary of an untouched crate and runs a
# step (motion walks, public API, doctests, deny) only when a crate or file it covers changed. Test runs stay
# narrow: the task runs the tests it just wrote itself; this script never runs `cargo test --workspace`.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
fail=0
step() { printf '\n== %s\n' "$1"; }
skip() { printf '\n== %s: skipped (%s)\n' "$1" "$2"; }

export CARGO_NET_OFFLINE=true
export RUSTUP_AUTO_INSTALL=0
mode=""
paths=()
for a in "$@"; do
  case "$a" in --*) mode="$a" ;; *) paths+=("$a") ;; esac
done
if [ "$mode" = "--motion" ]; then
  step "motion referee (gallery pages)"
  unset MOTION_CHECK_PAGE
  exec cargo test --locked -p shadcn --example docs motion_check_docs_pages
fi

remind() {
  cat <<'EOF'

-- reminder (D238) ----------------------------------------------------------------------------------------
 * The tree is shared: other agents' unfinished files are dirty too. Pass your task's paths so this check
   (and your commit) covers only your work:  tools/check.sh crates/chatcn/src/writing crates/chatcn/tests/writing.rs
 * Tests: run only the tests you just wrote or changed, filtered by name, plus your repro and your scenarios
   (also GUI_COLD_CHECK=1). Never cargo test --workspace, an unfiltered cargo test -p <crate>, stress,
   all-page bench or full verdict: those run only at RELEASE.
 * Commit (D336): only the merger agent commits. Others request `guard.py merge <TASK> --msg MSG <paths>`.
   A FAIL in a file the request did not touch belongs to another task: tell its owner, do not fix it.
-------------------------------------------------------------------------------------------------------------
EOF
}
remind

# With paths, the scope is your changed files under them; without, every changed file in the shared tree.
files="$( { git diff --name-only HEAD -- ${paths[@]+"${paths[@]}"}; git ls-files --others --exclude-standard -- ${paths[@]+"${paths[@]}"}; } | sort -u || true)"
if [ -z "${paths[*]+x}" ]; then echo "no paths given: scope is every changed file in the shared tree"; fi
changed="$(printf '%s\n' "$files" | grep '\.rs$' || true)"
dirs="$(printf '%s\n' "$files" | sed -n 's#^crates/\([^/]*\)/.*#\1#p' | sort -u)"
if [ "$mode" = "--full" ]; then dirs="$(ls crates)"; fi
crates=""
for d in $dirs; do
  [ -f "crates/$d/Cargo.toml" ] || continue
  crates="$crates $(sed -n 's/^name *= *"\(.*\)"/\1/p' "crates/$d/Cargo.toml" | head -1)"
done
touched() { for c in $crates; do for want in "$@"; do [ "$c" = "$want" ] && return 0; done; done; return 1; }
echo "touched crates:${crates:- none}"

if [ "$mode" = "--full" ] || touched gui primitives shadcn || printf '%s\n' "$files" | grep -qx 'tools/check.sh'; then
  step "D280 Clippy ban scope"
  cargo test -q --locked -p gui --test component_lints disallowed_types_ || fail=1
fi

if [ "$mode" = "--full" ] || touched gui primitives shadcn; then
  step "motion referee (overlay, toast and hover walks)"
  cargo test --locked -p shadcn --example docs motion_check_overlay || fail=1
  step "public API (pinned rustdoc, release snapshots and fixtures)"
  python3 tools/public_api.py --check-tools || exit 1
  python3 tools/public_api.py || fail=1
  PYTHONPATH=tools python3 -m unittest test_public_api.PublicApiFixtures || fail=1
else
  skip "motion referee and public API" "gui, primitives and shadcn untouched"
fi
# Only nightly rustdoc verifies the error codes on compile_fail blocks. `cargo +nightly-…` is rustup's nightly
# cargo, not tools/bin/cargo, so by default it would build in the shared target/ and in the user config's shared
# build-dir, and wait on their locks: it builds in this agent's own dir instead, as tools/bin/cargo sets both
# (D348 B3a, issue 969), apart from the pinned toolchain's artifacts. `--used` marks the agent dir used now,
# as the wrapper does, so the one-day prune keeps it (r1 S1).
nightly() {
  local dir; dir="$(tools/bin/target-dir --used)/nightly" || return 1
  CARGO_TARGET_DIR="$dir" CARGO_BUILD_BUILD_DIR="$dir/build" cargo +nightly-2026-09-07 "$@"
}
if [ "$mode" = "--full" ] || touched gui shadcn; then
  step "doctests (shadcn typed_part_errors)"
  nightly test --offline --locked -p shadcn --doc typed_part_errors || fail=1
fi
if [ "$mode" = "--full" ] || touched gui primitives; then
  step "doctests (primitives)"
  nightly test --offline --locked -p primitives --doc -- --test-threads=1 || fail=1
fi

if [ "$mode" = "--full" ]; then
  step "build (workspace, all targets, locked)"
  cargo build -q --workspace --all-targets --locked || fail=1
elif [ -n "$crates" ]; then
  # Type-checks every library and binary so a change that breaks a downstream crate fails here; tests and
  # examples are type-checked by clippy below for the touched crates only. Nothing is linked.
  step "check (workspace libraries and binaries, no linking)"
  cargo check -q --workspace --locked || fail=1
fi

step "fmt (changed .rs files only; never cargo fmt --all in the shared tree)"
if [ -n "$changed" ]; then
  # shellcheck disable=SC2086
  rustfmt --edition 2024 --check $(for f in $changed; do [ -f "$f" ] && echo "$f"; done) || fail=1
else
  echo "no changed .rs files"
fi

# D262, D269: a fn generic over a closure or element stays a shell. A standalone syn bin (no dependency of the
# library crates), about half a second warm; its allowlist is tools/edgescan/allow.tsv.
if [ "$mode" = "--full" ] || touched gui gui-tls primitives shadcn || printf '%s\n' "$files" | grep -q '^tools/edgescan/'; then
  step "generic-edge scan (gui, gui-tls, primitives, shadcn; tools/edgescan/allow.tsv)"
  cargo run -q --release --locked --manifest-path tools/edgescan/Cargo.toml || fail=1
  if printf '%s\n' "$files" | grep -q '^tools/edgescan/'; then
    cargo test -q --release --locked --manifest-path tools/edgescan/Cargo.toml || fail=1
  fi
else
  skip "generic-edge scan" "gui, gui-tls, primitives, shadcn and tools/edgescan untouched"
fi

step "clippy -D warnings (touched crates, all targets)"
for name in $crates; do
  echo "-- $name"
  cargo clippy -q -p "$name" --all-targets --locked -- -D warnings || fail=1
done

if [ "$mode" = "--full" ] || printf '%s\n' "$files" | grep -qE '(^|/)(Cargo\.toml|Cargo\.lock|deny\.toml)$'; then
  step "dependency bans (cargo deny)"
  if command -v cargo-deny >/dev/null; then cargo deny --offline -L error check bans || fail=1; else echo "cargo-deny not installed: skipped"; fi
else
  skip "dependency bans" "no Cargo.toml, Cargo.lock or deny.toml changed"
fi

# score.py runs the design shape test itself.
step "scoreboard ratchets"
if [ "$mode" = "--flows" ]; then python3 tools/score.py --flows --measure || fail=1; else python3 tools/score.py || fail=1; fi

if [ "$fail" = 0 ]; then
  echo "check: PASS -- commit only your own paths (git add <paths>), never git add -A"
else
  echo "check: FAIL -- fix failures in your files; a failure only in another task's files goes to guard.py issue"
  exit 1
fi
