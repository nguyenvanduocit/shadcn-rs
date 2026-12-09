#!/bin/sh
# G1: layout_bench 5000 rows, 7 interleaved before/after runs. Usage: g1.sh <set>
cd /Users/firegroup/projects/shadcn-rs || exit 1
L=docs/m10/runs/L2/g1-set$1.log
{
  echo "start $(uptime)"
  for i in 1 2 3 4 5 6 7; do
    for b in before after; do
      echo "=== $b run $i"
      target/l2-$b/layout_bench 5000 2>&1 | grep -A1 "^cold"
    done
  done
  echo "end $(uptime)"
} > "$L" 2>&1
python3 docs/m10/runs/L2/g1parse.py "$L"
