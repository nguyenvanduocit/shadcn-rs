#!/usr/bin/env bash
# Function test for the chatcn triggers of tools/check.sh (D378, CHECK-SLIM, issue 969b). It builds nothing: it
# sources check.sh as a library (CHECK_SH_LIB=1), feeds chatcn_reason fixture inputs and checks whether chatcn
# is switched on. The two helpers that read git are overridden; the #[macro_export] grep runs on real files.
# Usage: bash tools/test_check_triggers.sh   (prints PASS or FAIL, exit 1 on FAIL)
repo="$(cd "$(dirname "$0")/.." && pwd -P)"
cd "$repo" || exit 1
CHECK_SH_LIB=1 source tools/check.sh
set +e +u
fails=0

# run NAME EXPECT(on|off) FILES [CRATES] [MODE]: files are the changed files; changed = their .rs files.
API=0
ADDED=""
api_snapshot_changed() { [ "$API" = 1 ]; }
added_lines() { printf '%s\n' "$ADDED"; }
run() {
  files="$3"; crates="${4:-}"; mode="${5:-}"
  changed="$(printf '%s\n' "$files" | grep '\.rs$' || true)"
  local got=off why
  if why="$(chatcn_reason)"; then got=on; fi
  if [ "$got" = "$2" ]; then echo "ok   $1 ($got${why:+: $why})"; else echo "FAIL $1: wanted $2, got $got ($why)"; fails=1; fi
  API=0; ADDED=""
}

run "plain gui .rs change keeps chatcn off" off "crates/gui/src/lib.rs" "gui"
run "shadcn and primitives .rs keep it off" off $'crates/shadcn/src/lib.rs\ncrates/primitives/src/lib.rs' "shadcn primitives"
run "tools-only change keeps it off" off "tools/check.sh" ""
run "--full turns it on" on "crates/gui/src/lib.rs" "gui" "--full"
run "(a) a chatcn path turns it on" on "crates/chatcn/src/lib.rs" "chatcn"
run "(a) a chatcn test turns it on" on "crates/chatcn/tests/writing.rs" "chatcn"
API=1; run "(b) a changed docs/api snapshot turns it on" on "crates/gui/src/lib.rs" "gui"
run "(c) Cargo.toml turns it on" on "crates/gui/Cargo.toml" "gui"
run "(c) Cargo.lock turns it on" on "Cargo.lock" ""
run "(c) rust-toolchain.toml turns it on" on "rust-toolchain.toml" ""
run "(c) .cargo/config.toml turns it on" on ".cargo/config.toml" ""
run "(c) a nested Cargo.toml turns it on" on "tools/edgescan/Cargo.toml" ""
run "(c) a .toml of another name stays off" off "crates/gui/clippy.toml" "gui"
run "(d) gui-display turns it on" on "crates/gui-display/src/lib.rs" "gui-display"
run "(d) gui-tls turns it on" on "crates/gui-tls/src/lib.rs" "gui-tls"
run "(d) gui-telemetry turns it on" on "crates/gui-telemetry/src/lib.rs" "gui-telemetry"
run "(e) a changed file with #[macro_export] turns it on" on "crates/gui/src/engine.rs" "gui"
run "(e) the second macro_export file turns it on" on "crates/gui/src/field.rs" "gui"
run "(e) a gui file without it stays off" off "crates/gui/src/lib.rs" "gui"
ADDED='    #[must_use]'; run "(f) an added #[must_use] turns it on" on "crates/gui/src/lib.rs" "gui"
ADDED='#[deprecated(note = "x")]'; run "(f) an added #[deprecated] turns it on" on "crates/shadcn/src/lib.rs" "shadcn"
ADDED=$'let x = 1;\nfn plain() {}'; run "(f) added lines without either stay off" off "crates/gui/src/lib.rs" "gui"
ADDED='#[must_use]'; run "(f) only gui/primitives/shadcn .rs files count" off "tools/check.sh" ""

# r2 fixtures. K1: the step decision, not only chatcn_reason. A root-only manifest change touches no crate.
plan() { files="$2"; crates="${3:-}"; mode=""; changed="$(printf '%s\n' "$files" | grep '\.rs$' || true)"; API=0; ADDED=""
  local got; got="$(workspace_plan)"
  case "$got" in "$4"*) echo "ok   $1 ($got)" ;; *) echo "FAIL $1: wanted $4, got $got"; fails=1 ;; esac; }
plan "K1 root Cargo.toml alone runs the workspace check with chatcn" "Cargo.toml" "" "all "
plan "K1 root Cargo.lock alone runs it" "Cargo.lock" "" "all "
plan "K1 rust-toolchain.toml alone runs it" "rust-toolchain.toml" "" "all "
plan "K1 .cargo/config.toml alone runs it" ".cargo/config.toml" "" "all "
plan "K1 a tools-only change runs no workspace check" "tools/check.sh" "" "none"
plan "K1 a gui change runs it without chatcn" "crates/gui/src/lib.rs" "gui" "exclude"
plan "K1 a chatcn change runs it with chatcn" "crates/chatcn/src/lib.rs" "chatcn" "all "

box="$repo/target/check-triggers"
rm -rf "$box"; mkdir -p "$box"
# K3: a name with a space must reach the content triggers whole.
printf '#[macro_export]\nmacro_rules! m { () => {}; }\n' > "$box/with space.rs"
printf 'fn plain() {}\n' > "$box/plain space.rs"
CHECK_LIB_RE='^target/check-triggers/.*\.rs$'
run "K3 a space in the name still finds #[macro_export]" on "target/check-triggers/with space.rs" "gui"
run "K3 a space in the name without it stays off" off "target/check-triggers/plain space.rs" "gui"
unset CHECK_LIB_RE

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
sb="$box/sandbox"; mkdir -p "$sb/crates/chatcn/src" "$sb/crates/gui/src"
(
  cd "$sb" || exit 1
  g() { git -c user.name=t -c user.email=t@t -c commit.gpgsign=false "$@"; }
  g init -q . && printf 'pub fn a() {}\npub fn b() {}\npub fn c() {}\n' > crates/chatcn/src/a.rs && g add . && g commit -qm one \
    && g mv crates/chatcn/src/a.rs crates/gui/src/a.rs
) >/dev/null 2>&1
out="$(cd "$sb" && scope_files)"
if printf '%s\n' "$out" | grep -x 'crates/chatcn/src/a.rs' >/dev/null && printf '%s\n' "$out" | grep -x 'crates/gui/src/a.rs' >/dev/null; then
  echo "ok   K2 a rename lists the removed chatcn path too"
else echo "FAIL K2 rename listed only: $out"; fails=1; fi
files="$out"; crates="gui"; changed="$(printf '%s\n' "$files" | grep '\.rs$')"; mode=""
if chatcn_reason >/dev/null; then echo "ok   K2 the moved-out chatcn file turns chatcn on"; else echo "FAIL K2 no trigger"; fails=1; fi
rm -rf "$box"

# The real helpers must at least run under set -e and pipefail without error.
unset -f added_lines api_snapshot_changed
CHECK_SH_LIB=1 source tools/check.sh
set -eo pipefail
added_lines crates/gui/src/lib.rs >/dev/null && echo "ok   real added_lines runs" || { echo "FAIL real added_lines errored"; fails=1; }
set +e
api_snapshot_changed; [ $? -le 1 ] && echo "ok   real api_snapshot_changed runs" || { echo "FAIL real api_snapshot_changed errored"; fails=1; }

if [ "$fails" = 0 ]; then echo "PASS"; else echo "FAIL"; exit 1; fi
