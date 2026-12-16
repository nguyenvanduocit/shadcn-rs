#!/usr/bin/env bash
# The pre-commit set (D106, D115, D238): what every task runs before it commits. Read-only: it never rewrites a file.
#
#   tools/check.sh [PATH...]  # fmt, clippy and check scoped to the touched crates, then score; PATHs (your
#                             # task's claimed paths) limit the scope to your files in the shared tree
#   tools/check.sh --flows    # also run the composition flows (plain and cold)
#   tools/check.sh --motion   # run the motion referee over the docs gallery
#   tools/check.sh --full     # RELEASE / major version only: every step on every crate, workspace build of all
#                             # targets, plus the performance checks (generic-edge scan, measure harnesses; D475)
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

# D378 (CHECK-SLIM, issue 969b): the workspace check skips chatcn unless one of these triggers fires. They read
# $mode, $files (changed files in scope), $changed (the changed .rs files) and $crates (touched crate names), and
# the two helpers below read the shared tree; tools/test_check_triggers.sh overrides the helpers and calls
# chatcn_reason on fixture inputs. A pipe into `grep -q` is avoided: with pipefail its early exit reads as failure.
api_snapshot_changed() {
  { git diff --name-only HEAD -- docs/api; git ls-files --others --exclude-standard -- docs/api; } \
    | grep '^docs/api/[^/]*\.txt$' >/dev/null
}
# Added lines of the given .rs files: the diff's added lines, and every line of an untracked file.
added_lines() {
  git diff -U0 HEAD -- "$@" | grep '^+' | grep -v '^+++ ' || true
  local f
  while IFS= read -r f; do [ -f "$f" ] && cat "$f"; done < <(git ls-files --others --exclude-standard -- "$@")
  return 0
}
# The changed files in scope, one per line, with a rename listed at both ends (K2) and names unquoted (K3).
scope_files() {
  { git -c core.quotePath=false diff --name-only --no-renames HEAD -- "$@"; git -c core.quotePath=false ls-files --others --exclude-standard -- "$@"; } | sort -u
}
# Prints the reason and returns 0 when chatcn must be checked; returns 1 when it may be skipped.
chatcn_reason() {
  if [ "$mode" = "--full" ]; then echo "--full"; return 0; fi
  if printf '%s\n' "$files" | grep '^crates/chatcn/' >/dev/null; then echo "a path under crates/chatcn/ changed"; return 0; fi
  if api_snapshot_changed; then echo "docs/api/*.txt differs from HEAD"; return 0; fi
  if printf '%s\n' "$files" | grep -E '(^|/)(Cargo\.toml|Cargo\.lock|rust-toolchain\.toml)$|(^|/)\.cargo/config\.toml$' >/dev/null; then
    echo "Cargo.toml, Cargo.lock, rust-toolchain.toml or .cargo/config.toml changed"; return 0
  fi
  local c
  for c in $crates; do
    case "$c" in gui-display|gui-tls|gui-telemetry) echo "touched crate $c is a chatcn dependency without an API snapshot"; return 0 ;; esac
  done
  local lib f
  lib="$(printf '%s\n' "$changed" | grep -E "${CHECK_LIB_RE:-^crates/(gui|primitives|shadcn)/.*\.rs\$}" || true)"
  if [ -n "$lib" ]; then
    local libs=()
    while IFS= read -r f; do
      libs+=("$f")
      if [ -f "$f" ] && grep -F '#[macro_export]' "$f" >/dev/null; then echo "$f contains #[macro_export]"; return 0; fi
    done <<<"$lib"
    if added_lines "${libs[@]}" | grep -E 'must_use|deprecated' >/dev/null; then echo "an added line matches must_use or deprecated"; return 0; fi
  fi
  return 1
}

# D374 (CHECK-SLIM, issue 969c): a passing run leaves a stamp in this agent's own target dir (not in the repo).
# The stamp is the hash of HEAD, the path arguments, tools/check.sh itself and the content of every changed file in
# scope (a deleted one by name). The merger runs under the task's key (D348), so it finds the engineer's stamp.
stamp_hash() {
  {
    git rev-parse HEAD
    # The raw agent key (K5): target-dir maps review.a and review_a to one dir, the stamp must still differ.
    printf 'key:%s\n' "${SHADCN_RS_AGENT:-${PASEO_AGENT_ID:-${CLAUDE_CODE_SESSION_ID:-shared}}}"
    local p f
    for p in "$@"; do printf 'path:%s\n' "$p"; done
    printf 'check.sh:%s\n' "$(git hash-object tools/check.sh)"
    while IFS= read -r f; do
      [ -n "$f" ] || continue
      if [ -f "$f" ]; then printf '%s  %s\n' "$(git hash-object -- "$f")" "$f"; else printf 'deleted  %s\n' "$f"; fi
    done <<<"$files"
  } | git hash-object --stdin
}
# What the workspace check does (K1): "all <reason>" with chatcn when a trigger fires, even with no crate touched
# (a root Cargo.toml has no crate); "exclude" without chatcn when a crate is touched; "none" otherwise.
workspace_plan() {
  local why
  if why="$(chatcn_reason)"; then echo "all $why"; elif [ -n "$crates" ]; then echo exclude; else echo none; fi
}
stamp_file() { printf '%s/check-stamp' "$(tools/bin/target-dir --used)"; }

if [ -n "${CHECK_SH_LIB:-}" ]; then return 0 2>/dev/null || exit 0; fi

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
 * Commit (D474): after this check passes, commit only your paths: git add <paths> && git commit -m MSG -- <paths>.
   A FAIL in a file you did not touch belongs to another task: file it as an issue, do not fix it.
-------------------------------------------------------------------------------------------------------------
EOF
}
remind

# With paths, the scope is your changed files under them; without, every changed file in the shared tree.
files="$(scope_files ${paths[@]+"${paths[@]}"} || true)"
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

# The build, lint and test steps; a reusable stamp (D374) skips them and keeps the scoreboard below.
run_steps() {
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
else
  # Type-checks every library and binary so a change that breaks a downstream crate fails here; tests and
  # examples are type-checked by clippy below for the touched crates only. Nothing is linked.
  plan="$(workspace_plan)"
  case "$plan" in
    "all "*)
      step "check (workspace libraries and binaries, no linking; chatcn: ${plan#all })"
      cargo check -q --workspace --locked || fail=1 ;;
    exclude)
      step "check (workspace libraries and binaries except chatcn, no linking)"
      cargo check -q --workspace --exclude chatcn --locked || fail=1
      skip "check chatcn" "no chatcn path, API snapshot, manifest, dependency crate, macro_export or must_use/deprecated change (D378)" ;;
  esac
fi

step "fmt (changed .rs files only; never cargo fmt --all in the shared tree)"
if [ -n "$changed" ]; then
  fmt_files=()
  while IFS= read -r f; do [ -f "$f" ] && fmt_files+=("$f"); done <<<"$changed"
  if [ "${#fmt_files[@]}" -gt 0 ]; then rustfmt --edition 2024 --check "${fmt_files[@]}" || fail=1; fi
else
  echo "no changed .rs files"
fi

# D426. D434 keeps the scalar private. Only ratio.rs (including its
# general-grid adapter) may name Taffy's property, even by method path.
if [ "$mode" = "--full" ] || touched gui || printf '%s\n' "$files" | grep -qx 'tools/check.sh'; then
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
fi

# D262, D269: a fn generic over a closure or element stays a shell. A standalone syn bin (no dependency of the
# library crates), about half a second warm; its allowlist is tools/edgescan/allow.tsv. A performance rule, so
# it runs only with --full at a major version (D475), or when edgescan itself changed.
if [ "$mode" = "--full" ] || printf '%s\n' "$files" | grep -q '^tools/edgescan/'; then
  step "generic-edge scan (gui, gui-tls, primitives, shadcn; tools/edgescan/allow.tsv)"
  cargo run -q --release --locked --manifest-path tools/edgescan/Cargo.toml || fail=1
  if printf '%s\n' "$files" | grep -q '^tools/edgescan/'; then
    cargo test -q --release --locked --manifest-path tools/edgescan/Cargo.toml || fail=1
  fi
else
  skip "generic-edge scan" "performance rule: runs only with --full at a major version (D475)"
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
}

# D374: the same key, paths, HEAD, check.sh and file contents as a passing run skip the steps above.
stamp=""; reused=0
if [ "$mode" != "--full" ]; then
  stamp="$(stamp_hash ${paths[@]+"${paths[@]}"})"
  if [ -f "$(stamp_file)" ] && [ "$(sed -n 1p "$(stamp_file)")" = "$stamp" ]; then reused=1; fi
fi
if [ "$reused" = 1 ]; then
  step "build, lint and test steps"
  echo "reused: an identical run (same HEAD, paths, tools/check.sh and file contents) passed at $(sed -n 2p "$(stamp_file)"); skipped"
else
  run_steps
fi

# score.py runs the design shape test itself.
step "scoreboard ratchets"
# D475: measure counts are performance and run only at a major version (--full, perf-check skill).
if [ "$mode" = "--flows" ]; then python3 tools/score.py --flows || fail=1
elif [ "$mode" = "--full" ]; then python3 tools/score.py --flows --measure || fail=1
else python3 tools/score.py || fail=1; fi

if [ "$fail" = 0 ]; then
  if [ -n "$stamp" ] && [ "$reused" = 0 ]; then printf '%s\n%s\n' "$stamp" "$(date '+%Y-%m-%d %H:%M:%S')" > "$(stamp_file)"; fi
  echo "check: PASS -- commit only your own paths (git add <paths>), never git add -A"
else
  echo "check: FAIL -- fix failures in your files; a failure only in another task's files is filed as a kanban issue"
  exit 1
fi
