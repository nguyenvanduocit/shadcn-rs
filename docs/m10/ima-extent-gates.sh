#!/bin/bash
# IMA-EXTENT r1 gates on the final tree: filtered tests only (D238), each plain and with GUI_COLD_CHECK=1.
# Usage: bash docs/m10/ima-extent-gates.sh > docs/m10/ima-extent-gates.log 2>&1
cd "$(dirname "$0")/../.."
export SHADCN_RS_AGENT=IMA-EXTENT RUST_MIN_STACK=33554432
fails=0
run() {
  local label=$1; shift
  for cold in "" 1; do
    local start=$SECONDS
    out=$(GUI_COLD_CHECK=$cold "$@" 2>&1)
    code=$?
    summary=$(echo "$out" | grep -E "^test result" | awk '{p+=$4; f+=$6} END {print p " passed, " f " failed"}')
    echo "$label cold=${cold:-0} exit=$code $summary $((SECONDS - start))s"
    if [ $code != 0 ]; then fails=$((fails + 1)); echo "$out" | grep -E "panicked|FAILED|failures:|error" | head -20; fi
  done
}
R=(cargo test -q --release --locked -p gui --features testing)
D=(cargo test -q --locked -p gui --features testing)
run "lib domain/boxstyle/calc/user (release)" "${R[@]}" --lib -- domain::tests boxstyle::tests calc::tests cache::user::tests::user_layout_measure
run "lib domain/boxstyle/calc (debug)" "${D[@]}" --lib -- domain::tests boxstyle::tests calc::tests
run "typed_layout depth:: (release)" "${R[@]}" --test typed_layout -- depth::
run "typed_layout extent (debug)" "${D[@]}" --test typed_layout -- depth::lengths_stay depth::each_extent depth::measure_guard depth::ratio_transfer depth::extent_boundary
run "typed_layout keys:: forwarding::" "${R[@]}" --test typed_layout -- keys:: forwarding::
for i in 0 1 2 3; do
  TYPED_ALL=1 TYPED_SEEDS=300 TYPED_SHARD=$i/4 run "typed generator shard $i/4" "${R[@]}" --test typed_layout -- typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit
done
run "taffy_fixtures" "${R[@]}" --test taffy_fixtures
run "chrome_layout" "${R[@]}" --test chrome_layout
run "flex_rows" "${R[@]}" --test flex_rows
run "flex_columns" "${R[@]}" --test flex_columns
run "flex_wrap" "${R[@]}" --test flex_wrap -- wrapping_flex_lays_out_as_taffy_after_every_change wrapping_flex_replays_limit_reads oracle_regression_wrapping_edit
run "grid_rows" "${R[@]}" --test grid_rows
run "block" "${R[@]}" --test block
echo "failed steps: $fails"
uptime
