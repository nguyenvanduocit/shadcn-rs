#!/usr/bin/env bash
# Build-loop bench (D348, issue 967; P0 of docs/m10/build-speed-plan-2026-12-11.md). Measures the loops the
# plan's targets G1-G5 are judged by and appends one row per measurement to docs/m10/build-speed.tsv.
# Runs only on request, never from tools/check.sh. Take it only on a quiet machine.
#
#   tools/buildbench.sh [--case cold|incr|check]... [--bg 0|2]... [--runs N] [--file PATH]
#                       [--cleanup] [--force] [--dry-run]
#   tools/buildbench.sh --selftest-bg   # review aid: starts the background loops on `sleep` stand-ins with an
#                                       # unwritable stop file, then TERMs itself; prints the groups to check
#
# Cases (default all three, each solo and with two background `gui` builds):
#   cold   `cargo test -p gui --lib --no-run` in a fresh agent dir (removed again after the measurement)
#   incr   the same after `touch PATH` in a warm agent dir (cargo rebuilds a path dep on a newer mtime; rustc's
#          incremental cache then sees unchanged source, so this is the floor of a one-line edit)
#   check  `tools/check.sh PATH` after `touch PATH`, warm; check.sh scopes itself by `git diff`, so PATH must
#          already differ from HEAD, else the case is skipped
# PATH defaults to the first changed .rs file under crates/gui/src (else crates/gui/src/lib.rs, check skipped).
#
# Background (--bg 2): two loops, each in its own agent dir (BUILDBENCH-bg-1, -2), run `cargo clean -p gui` then
# `cargo test -p gui --lib --no-run` until the measured command ends, so they are compiling `gui` throughout.
# They start --lead seconds before the measured command and are killed (whole process group) right after it,
# and by the EXIT, INT and TERM traps.
#
# Columns: date, git sha, case, bg, wall s, user+sys CPU s and peak RSS MB (/usr/bin/time -l, the measured
# command and every child it waited for), swapouts delta (vm_stat, machine-wide), 1-minute load read before the
# background builders start, CPU count, exit code, note.
#
# Agent dirs: SHADCN_RS_AGENT=BUILDBENCH-<case>-<n> under the agents root (the parent of what tools/bin/target-dir
# prints; it must be an existing absolute dir outside the checkout and outside /tmp). An inherited
# CARGO_TARGET_DIR, CARGO_BUILD_TARGET_DIR, CARGO_BUILD_BUILD_DIR or SHADCN_RS_PLAIN_CARGO is dropped, so every
# build lands in its own key's dir. One run at a time: the run holds <agents root>/BUILDBENCH-lock. The script
# deletes only <agents root>/BUILDBENCH-*: the cold dir before and after each cold run, and with --cleanup every
# build dir it made. Scratch (time output, logs) goes in <agents root>/BUILDBENCH-scratch, never /tmp, and
# --cleanup keeps it; the next run overwrites its files, except the bg loop logs, which grow. It never rewrites
# tracked source; it only touches PATH's mtime.
#
# Exit: 0 done, 1 usage or a failed step, 2 load >= CPU count (without --force), 3 build volume short of space
# (without --force), 4 another bench run holds the lock, 130/143 interrupted.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd -P)"
cd "$root"

tsv="docs/m10/build-speed.tsv"
header=$'date\tsha\tcase\tbg\twall_s\tcpu_s\tpeak_rss_mb\tswapouts\tload1\tncpu\texit\tnote'
min_free_gb=20
lead=5
cases=()
bgs=()
runs=1
file=""
force=0
dry=0
cleanup=0
selftest=0

die() { printf 'buildbench: %s\n' "$*" >&2; exit 1; }
usage() { sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'; }

while [ $# -gt 0 ]; do
  case "$1" in
    --case) [ $# -ge 2 ] || die "--case needs a value"
      case "$2" in cold|incr|check) cases+=("$2") ;; *) die "unknown case: $2" ;; esac; shift 2 ;;
    --bg) [ $# -ge 2 ] || die "--bg needs a value"
      case "$2" in 0|2) bgs+=("$2") ;; *) die "--bg is 0 or 2, not $2" ;; esac; shift 2 ;;
    --runs) [ $# -ge 2 ] || die "--runs needs a value"
      case "$2" in ''|*[!0-9]*|0) die "--runs is a positive number" ;; *) runs="$2" ;; esac; shift 2 ;;
    --lead) [ $# -ge 2 ] || die "--lead needs a value"
      case "$2" in ''|*[!0-9]*) die "--lead is whole seconds" ;; *) lead="$2" ;; esac; shift 2 ;;
    --file) [ $# -ge 2 ] || die "--file needs a value"; file="$2"; shift 2 ;;
    --cleanup) cleanup=1; shift ;;
    --force) force=1; shift ;;
    --dry-run) dry=1; shift ;;
    --selftest-bg) selftest=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) die "unknown argument: $1 (see --help)" ;;
  esac
done
[ ${#cases[@]} -gt 0 ] || cases=(cold incr check)
[ ${#bgs[@]} -gt 0 ] || bgs=(0 2)

say() { printf '== %s\n' "$*"; }
# Prints a command, then runs it unless --dry-run.
run() {
  printf '+'; printf ' %q' "$@"; printf '\n'
  [ "$dry" = 1 ] || "$@"
}
# runlog LOG CMD...: like run, with CMD's output going to LOG.
runlog() {
  local log="$1"
  shift
  printf '+'; printf ' %q' "$@"; printf ' >%q 2>&1\n' "$log"
  [ "$dry" = 1 ] || "$@" >"$log" 2>&1
}
load1() { sysctl -n vm.loadavg | awk '{print $2}'; }
swapouts() { vm_stat | awk '/^Swapouts:/ {gsub(/\./, "", $2); print $2}'; }
ncpu="$(sysctl -n hw.ncpu)"

# -- F3: builds go only to their own key's dir ----------------------------------------------------------------
for v in CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR SHADCN_RS_PLAIN_CARGO; do
  if [ -n "${!v:-}" ]; then say "dropping inherited $v=${!v} (each build uses its SHADCN_RS_AGENT dir)"; fi
  unset "$v"
done

# -- F5: the agents root is an existing absolute dir outside the checkout and /tmp ----------------------------
agents_root_raw="$(dirname "$(SHADCN_RS_AGENT=BUILDBENCH-scratch tools/bin/target-dir)")"
case "$agents_root_raw" in /*) ;; *) die "agents root is not absolute: $agents_root_raw" ;; esac
[ -d "$agents_root_raw" ] || die "agents root does not exist: $agents_root_raw"
agents_root="$(cd "$agents_root_raw" && pwd -P)"
[ "$agents_root" != / ] || die "refusing agents root /"
case "$agents_root/" in
  /tmp/*|/private/tmp/*|/var/folders/*|/private/var/folders/*|"$root"/*)
    die "refusing agents root $agents_root (under /tmp, a temp dir or the checkout)" ;;
esac
# own KEY: the dir of an agent key this script made, checked to be exactly <agents root>/KEY.
own() {
  local key="$1" d
  case "$key" in BUILDBENCH-*) ;; *) die "not a bench key: $key" ;; esac
  case "$key" in *[!A-Za-z0-9_-]*) die "bad key: $key" ;; esac
  d="$(SHADCN_RS_AGENT="$key" tools/bin/target-dir)"
  [ "$(basename "$d")" = "$key" ] || die "target-dir maps $key to $d"
  [ "$(cd "$(dirname "$d")" && pwd -P)" = "$agents_root" ] || die "target-dir puts $key outside $agents_root: $d"
  printf '%s\n' "$agents_root/$key"
}
rm_own() {
  local d
  d="$(own "$1")"
  if [ "$dry" = 1 ] || [ -e "$d" ]; then run rm -rf "$d"; fi
}
free_gb() { df -k "$agents_root" | awk 'NR==2 {printf "%d", $4 / 1048576}'; }

made=()
remember() {
  local k
  for k in ${made[@]+"${made[@]}"}; do [ "$k" = "$1" ] && return 0; done
  made+=("$1")
}

# -- background builders --------------------------------------------------------------------------------------
scratch="$(own BUILDBENCH-scratch)"
bg_pids=()
bg_warm=0
bg_loop() {
  local key="$1" stop="$2" log="$3" i=0
  while [ ! -e "$stop" ]; do
    i=$((i + 1))
    { printf 'iter %d start %s\n' "$i" "$(date +%s)" >>"$log"; } 2>/dev/null || true
    if [ "$selftest" = 1 ]; then sleep 1 || true; continue; fi
    { SHADCN_RS_AGENT="$key" cargo clean -p gui >>"$log" 2>&1; } 2>/dev/null || true
    [ -e "$stop" ] && break
    { SHADCN_RS_AGENT="$key" cargo test -p gui --lib --no-run >>"$log" 2>&1; } 2>/dev/null || true
    { printf 'iter %d end %s\n' "$i" "$(date +%s)" >>"$log"; } 2>/dev/null || true
  done
}

# F1: a signal that lands inside a critical section (between launching a loop and recording its PID, or taking
# the lock and recording it) is held until the section ends, then handled.
crit=0
pending=""
end_crit() {
  crit=0
  if [ -n "$pending" ]; then on_signal "$pending"; fi
}
bg_start() {
  local k
  if [ "$bg_warm" = 0 ]; then
    say "warming the background dirs (unmeasured, one after the other)"
    for k in 1 2; do
      remember "BUILDBENCH-bg-$k"
      runlog "$scratch/bg-$k-warm.log" env SHADCN_RS_AGENT="BUILDBENCH-bg-$k" cargo test -p gui --lib --no-run
    done
    bg_warm=1
  fi
  say "starting 2 background gui builds, ${lead}s lead"
  [ "$dry" = 1 ] || rm -f "$scratch/bg-stop" 2>/dev/null || true
  for k in 1 2; do
    printf '+ (loop) SHADCN_RS_AGENT=BUILDBENCH-bg-%s cargo clean -p gui; cargo test -p gui --lib --no-run\n' "$k"
    [ "$dry" = 1 ] && continue
    # Job control puts each loop in its own process group, so bg_stop can kill cargo and every rustc under it.
    crit=1
    set -m
    bg_loop "BUILDBENCH-bg-$k" "$scratch/bg-stop" "$scratch/bg-$k.log" &
    bg_pids+=("$!")
    set +m
    end_crit
  done
  [ "$dry" = 1 ] || sleep "$lead"
}
# Idempotent and never fails: kills every recorded group first (TERM, then KILL for what is left after 5 s),
# writes the stop file only as a best effort, and forgets the groups only once they are gone.
bg_stop() {
  local p i
  [ ${#bg_pids[@]} -gt 0 ] || return 0
  for p in "${bg_pids[@]}"; do kill -TERM -- "-$p" 2>/dev/null || true; done
  touch "$scratch/bg-stop" 2>/dev/null || true
  for p in "${bg_pids[@]}"; do
    i=0
    # macOS pgrep needs a pattern; "." matches every process of the group.
    while pgrep -g "$p" . >/dev/null 2>&1 && [ "$i" -lt 20 ]; do sleep 0.25 || true; i=$((i + 1)); done
    kill -KILL -- "-$p" 2>/dev/null || true
    wait "$p" 2>/dev/null || true
  done
  bg_pids=()
}

# -- F2: one run at a time ------------------------------------------------------------------------------------
lock="$agents_root/BUILDBENCH-lock"
have_lock=0
cleanup_all() {
  set +e
  bg_stop
  if [ "$have_lock" = 1 ]; then rm -rf "$lock"; have_lock=0; fi
  return 0
}
on_signal() {
  if [ "$crit" = 1 ]; then pending="$1"; return 0; fi
  cleanup_all
  trap - EXIT
  exit "$1"
}
trap cleanup_all EXIT
trap 'on_signal 130' INT
trap 'on_signal 143' TERM

crit=1
if mkdir "$lock" 2>/dev/null; then
  have_lock=1
  end_crit
  printf '%s\n' "$$" >"$lock/pid"
else
  end_crit
  holder="$(cat "$lock/pid" 2>/dev/null || echo "?")"
  if [ "$holder" != "?" ] && kill -0 "$holder" 2>/dev/null; then state="running"; else state="not running: remove $lock if no bench runs"; fi
  printf 'buildbench: another run holds %s (pid %s, %s)\n' "$lock" "$holder" "$state" >&2
  exit 4
fi

if [ "$selftest" = 1 ]; then
  # Never created, so every write to it fails: the stop file cannot be written, the loops log nothing.
  scratch="$agents_root/BUILDBENCH-scratch/selftest-missing"
  bg_warm=1
  lead=1
  bg_start
  printf 'selftest: background process groups %s; TERM to self in 3 s\n' "${bg_pids[*]}"
  sleep 3
  kill -TERM "$$"
  die "selftest: TERM did not end the run"
fi

# -- preflight ------------------------------------------------------------------------------------------------
l="$(load1)"
if awk -v l="$l" -v n="$ncpu" 'BEGIN { exit !(l >= n) }'; then
  if [ "$dry" = 1 ]; then say "load $l >= $ncpu CPUs: a real run would exit 2 (dry-run goes on)"
  elif [ "$force" = 1 ]; then say "load $l >= $ncpu CPUs: --force, measuring anyway"
  else printf 'buildbench: 1-minute load %s >= %s CPUs: machine not quiet (--force to run anyway)\n' "$l" "$ncpu" >&2; exit 2
  fi
else
  say "load $l, $ncpu CPUs"
fi
g="$(free_gb)"
if [ "$g" -lt "$min_free_gb" ]; then
  if [ "$dry" = 1 ]; then say "build volume has ${g} GiB free < ${min_free_gb}: a real run would exit 3 (dry-run goes on)"
  elif [ "$force" = 1 ]; then say "build volume has ${g} GiB free < ${min_free_gb}: --force, measuring anyway"
  else printf 'buildbench: build volume has %s GiB free, needs %s (each agent dir takes ~2.5 GB; --force to run anyway)\n' "$g" "$min_free_gb" >&2; exit 3
  fi
else
  say "build volume: ${g} GiB free"
fi

if [ -z "$file" ]; then
  file="$(git diff --name-only HEAD -- crates/gui/src | grep '\.rs$' | head -1 || true)"
  [ -n "$file" ] || file="crates/gui/src/lib.rs"
fi
[ -f "$file" ] || die "no such file: $file"
case "$file" in crates/gui/*.rs) ;; *) die "--file must be a .rs file under crates/gui: $file" ;; esac
file_dirty=0
git diff --quiet HEAD -- "$file" || file_dirty=1
say "file $file ($([ "$file_dirty" = 1 ] && echo "differs from HEAD" || echo "same as HEAD: check case skipped"))"

# Not remembered: --cleanup keeps the logs (a few KB), so the background loops' iteration times stay checkable.
[ "$dry" = 1 ] || mkdir -p "$scratch"
say "agents root $agents_root; scratch and logs in $scratch"
sha="$(git rev-parse --short HEAD)"
if [ "$dry" = 0 ] && [ ! -s "$tsv" ]; then printf '%s\n' "$header" >"$tsv"; fi

# -- one measurement ------------------------------------------------------------------------------------------
# measure CASE BG KEY NOTE CMD...: times CMD under SHADCN_RS_AGENT=KEY and appends a row.
measure() {
  local case="$1" bg="$2" key="$3" note="$4" l0 s0 s1 rc=0 out log wall user sys rss dir
  shift 4
  dir="$(own "$key")"
  out="$scratch/time-$key-bg$bg.txt"
  log="$scratch/$key-bg$bg.log"
  l0="$(load1)"
  [ "$bg" = 2 ] && bg_start
  s0="$(swapouts)"
  say "measure $case bg=$bg ($dir), log $log"
  printf '+ /usr/bin/time -l env SHADCN_RS_AGENT=%s' "$key"; printf ' %q' "$@"; printf '\n'
  if [ "$dry" = 1 ]; then
    [ "$bg" = 2 ] && bg_stop
    return 0
  fi
  /usr/bin/time -l -o "$out" env SHADCN_RS_AGENT="$key" "$@" >"$log" 2>&1 || rc=$?
  s1="$(swapouts)"
  [ "$bg" = 2 ] && bg_stop
  wall="$(awk '/ real / {print $1; exit}' "$out")"
  user="$(awk '/ real / {print $3; exit}' "$out")"
  sys="$(awk '/ real / {print $5; exit}' "$out")"
  rss="$(awk '/maximum resident set size/ {printf "%d", $1 / 1048576; exit}' "$out")"
  [ -n "$wall" ] || die "no timing in $out"
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$sha" "$case" "$bg" "$wall" \
    "$(awk -v u="$user" -v s="$sys" 'BEGIN { printf "%.2f", u + s }')" "$rss" "$((s1 - s0))" "$l0" "$ncpu" \
    "$rc" "$note" >>"$tsv"
  say "$case bg=$bg: wall ${wall}s, cpu $(awk -v u="$user" -v s="$sys" 'BEGIN { printf "%.1f", u + s }')s, rss ${rss} MB, swapouts +$((s1 - s0)), exit $rc"
}

# -- cases ----------------------------------------------------------------------------------------------------
for bg in "${bgs[@]}"; do
  for case in "${cases[@]}"; do
    for n in $(seq 1 "$runs"); do
      key="BUILDBENCH-$case-$n"
      case "$case" in
        cold)
          rm_own "$key"
          measure cold "$bg" "$key" "fresh dir" cargo test -p gui --lib --no-run
          rm_own "$key"
          ;;
        incr)
          remember "$key"
          say "warming $key (unmeasured)"
          runlog "$scratch/$key-warm.log" env SHADCN_RS_AGENT="$key" cargo test -p gui --lib --no-run
          run touch "$file"
          measure incr "$bg" "$key" "touch $file" cargo test -p gui --lib --no-run
          ;;
        check)
          if [ "$file_dirty" = 0 ]; then say "check: $file is the same as HEAD, skipped (pass --file with a changed gui file)"; continue; fi
          remember "$key"
          say "warming $key with one check.sh run (unmeasured, its result ignored)"
          runlog "$scratch/$key-warm.log" env SHADCN_RS_AGENT="$key" tools/check.sh "$file" || true
          run touch "$file"
          measure check "$bg" "$key" "touch $file" tools/check.sh "$file"
          ;;
      esac
    done
  done
done

if [ "$cleanup" = 1 ]; then
  say "removing the agent dirs this run made"
  for k in ${made[@]+"${made[@]}"}; do rm_own "$k"; done
fi
[ "$dry" = 1 ] && say "dry-run: nothing measured, no row written" || say "rows appended to $tsv"
