#!/usr/bin/env bash
# Regression check for the agent-dir prune in tools/bin/cargo and the `.used` mark of the nightly steps
# (BUILD-SHARE-DISK r2, review findings S1 and S2; D348 B6). It builds nothing: it runs `cargo --version`
# through the wrapper on a sandbox agents root under target/prune-check and checks what the background prune
# removed. macOS (D302). Usage: bash tools/test_cargo_prune.sh   (prints PASS or FAIL, exit 1 on FAIL)
set -u
repo="$(cd "$(dirname "$0")/.." && pwd -P)"
cd "$repo" || exit 1
box="$repo/target/prune-check"
rm -rf "$box"
mkdir -p "$box/agents" "$box/outside" "$box/cache/current"
fails=0
check() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; fails=1; fi; }
stale() { touch -t "$(date -v-2d +%Y%m%d%H%M)" "$@"; }
# A dir that looks unused for two days: `.used` and every top-level entry are two days old.
agent() { mkdir -p "$1/debug" && touch "$1/.used" && stale "$1/.used" "$1/debug"; }
wrapper() { env -u CARGO_TARGET_DIR -u CARGO_BUILD_BUILD_DIR -u __FORGE_WRAPPER -u SHADCN_RS_PLAIN_CARGO \
  SHADCN_RS_AGENT_ROOT="$box/agents" SHADCN_RS_AGENT=me "$@" "$repo/tools/bin/cargo" --version >/dev/null; }

agent "$box/agents/stale"                       # positive control: the prune removes it
agent "$box/agents/busy"; mkdir "$box/agents/busy/nightly"   # S1: a fresh top-level entry keeps it
agent "$box/agents/nomark"; rm "$box/agents/nomark/.used"   # D569: no marker, so it is marked and judged from then
agent "$box/agents/marked"                      # S1: the nightly steps mark `.used` when they start
agent "$box/outside/victim"; ln -s ../outside/victim "$box/agents/link"   # S2: a symlinked entry
agent "$box/cache/other"                        # S2: sibling of an explicit CARGO_TARGET_DIR

SHADCN_RS_AGENT_ROOT="$box/agents" SHADCN_RS_AGENT=marked tools/bin/target-dir --used >/dev/null
SHADCN_RS_AGENT_ROOT="$box/agents" SHADCN_RS_AGENT=marked2 python3 -c \
  'import sys; sys.path.insert(0, "tools"); import public_api; public_api.nightly_target_dir()'
check "public_api.py nightly_target_dir() marks .used" '[ -n "$(find "$box/agents/marked2/.used" -mmin -5 2>/dev/null)" ]'
check "release-check.sh nightly() marks .used" 'grep -q "target-dir --used" tools/release-check.sh'

# Run 1: the canonical agents root; the hourly stamp is absent, so the background prune runs.
wrapper
for _ in $(seq 50); do [ -d "$box/agents/stale" ] || break; sleep 0.1; done
check "prune removes a dir unused for two days" '[ ! -d "$box/agents/stale" ]'
check "prune keeps a dir with a fresh top-level entry (S1)" '[ -d "$box/agents/busy" ]'
check "prune keeps a dir whose nightly step marked .used (S1)" '[ -d "$box/agents/marked" ]'
check "prune marks a dir with no .used and keeps it (D569)" '[ -e "$box/agents/nomark/.used" ]'
check "prune skips a symlinked entry and its target (S2)" '[ -L "$box/agents/link" ] && [ -e "$box/outside/victim/.used" ]'

# Run 2: an explicit CARGO_TARGET_DIR outside the agents root: no prune of its siblings.
env -u CARGO_BUILD_BUILD_DIR -u __FORGE_WRAPPER -u SHADCN_RS_PLAIN_CARGO CARGO_TARGET_DIR="$box/cache/current" \
  SHADCN_RS_AGENT_ROOT="$box/agents" "$repo/tools/bin/cargo" --version >/dev/null
sleep 2
check "explicit CARGO_TARGET_DIR does not prune its siblings (S2)" '[ -d "$box/cache/other" ]'

rm -rf "$box"
if [ "$fails" = 0 ]; then echo "prune check: PASS"; else echo "prune check: FAIL"; exit 1; fi
