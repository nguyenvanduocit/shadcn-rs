#!/usr/bin/env bash
# Function test for the workspace-check decision and the scope helpers of tools/check.sh (CHECK-SLIM). It builds
# nothing: it sources check.sh as a library (CHECK_SH_LIB=1) and feeds workspace_plan, shape_plan, scope_files and
# stamp_hash fixture inputs.
# Usage: bash tools/test_check_triggers.sh   (prints PASS or FAIL, exit 1 on FAIL)
repo="$(cd "$(dirname "$0")/.." && pwd -P)"
cd "$repo" || exit 1
CHECK_SH_LIB=1 source tools/check.sh
set +e +u
fails=0

# K1: plan NAME FILES CRATES MODE EXPECT-PREFIX. A root-only manifest change touches no crate.
plan() { files="$2"; crates="${3:-}"; mode="${4:-}"
  local got; got="$(workspace_plan)"
  case "$got" in "$5"*) echo "ok   $1 ($got)" ;; *) echo "FAIL $1: wanted $5, got $got"; fails=1 ;; esac; }
plan "K1 --full runs the workspace check" "tools/check.sh" "" "--full" "all "
plan "K1 a gui change runs it" "crates/gui/src/lib.rs" "gui" "" "all "
plan "K1 root Cargo.toml alone runs it" "Cargo.toml" "" "" "all "
plan "K1 root Cargo.lock alone runs it" "Cargo.lock" "" "" "all "
plan "K1 rust-toolchain.toml alone runs it" "rust-toolchain.toml" "" "" "all "
plan "K1 .cargo/config.toml alone runs it" ".cargo/config.toml" "" "" "all "
plan "K1 a nested Cargo.toml runs it" "tools/edgescan/Cargo.toml" "" "" "all "
plan "K1 a .toml of another name runs nothing" "clippy.toml" "" "" "none"
plan "K1 a tools-only change runs no workspace check" "tools/check.sh" "" "" "none"

# The design shape test: shape NAME FILES MODE EXPECT-PREFIX.
shape() { files="$2"; mode="$3"
  local got; got="$(shape_plan)"
  case "$got" in "$4"*) echo "ok   $1 ($got)" ;; *) echo "FAIL $1: wanted $4, got $got"; fails=1 ;; esac; }
shape "shape --full runs it with nothing changed" "" "--full" "run "
for f in crates/shadcn/src/design/vega.rs crates/shadcn/src/design/tests/roles.tsv crates/gui/src/lib.rs \
  crates/primitives/src/gone.rs crates/gui-tls/Cargo.toml Cargo.toml Cargo.lock rust-toolchain.toml .cargo/config.toml \
  docs/decisions.tsv tools/score.py tools/check.sh tools/bin/cargo tools/link-gate.py; do
  shape "shape $f runs it" "$f" "" "run "
  shape "shape $f among others runs it" "README.md"$'\n'"$f"$'\n'"tools/kanban.py" "" "run "
done
shape "shape --flows keeps the scope" "docs/decisions.tsv" "--flows" "run "
shape "shape tools, docs and board only skips it" $'tools/public_api.py\ndocs/adr/README.md\n.kanban/board.md\nAGENTS.md' "" "skip "
shape "shape no changed file skips it" "" "" "skip "

box="$repo/target/check-triggers"
rm -rf "$box"; mkdir -p "$box"
printf 'fn plain() {}\n' > "$box/plain space.rs"

# K4: one deleted file with a space must not hash like two deleted files; a changed file with a space must count.
files="target/check-triggers/gone x"; a="$(stamp_hash p)"
files=$'target/check-triggers/gone\nx'; b="$(stamp_hash p)"
if [ "$a" != "$b" ]; then echo "ok   K4 a deleted name with a space hashes apart from two names"; else echo "FAIL K4 deleted names collide"; fails=1; fi
files="target/check-triggers/plain space.rs"; a="$(stamp_hash p)"
printf 'fn changed() {}\n' > "$box/plain space.rs"; b="$(stamp_hash p)"
if [ "$a" != "$b" ]; then echo "ok   K4 a content change of a file with a space changes the stamp"; else echo "FAIL K4 content change not seen"; fails=1; fi

# K5: keys that target-dir maps to one dir must not share a stamp.
files=""; a="$(SHADCN_RS_AGENT=review.a stamp_hash p)"; b="$(SHADCN_RS_AGENT=review_a stamp_hash p)"
if [ "$a" != "$b" ]; then echo "ok   K5 review.a and review_a stamp apart"; else echo "FAIL K5 stamps equal"; fails=1; fi

# K2: a rename lists both ends, in a scratch repo under target/ (never the checkout).
sb="$box/sandbox"; mkdir -p "$sb/crates/shadcn/src" "$sb/crates/gui/src"
(
  cd "$sb" || exit 1
  g() { git -c user.name=t -c user.email=t@t -c commit.gpgsign=false "$@"; }
  g init -q . && printf 'pub fn a() {}\npub fn b() {}\npub fn c() {}\n' > crates/shadcn/src/a.rs && g add . && g commit -qm one \
    && g mv crates/shadcn/src/a.rs crates/gui/src/a.rs
) >/dev/null 2>&1
out="$(cd "$sb" && scope_files)"
if printf '%s\n' "$out" | grep -x 'crates/shadcn/src/a.rs' >/dev/null && printf '%s\n' "$out" | grep -x 'crates/gui/src/a.rs' >/dev/null; then
  echo "ok   K2 a rename lists the removed path too"
else echo "FAIL K2 rename listed only: $out"; fails=1; fi
rm -rf "$box"

if [ "$fails" = 0 ]; then echo "PASS"; else echo "FAIL"; exit 1; fi
