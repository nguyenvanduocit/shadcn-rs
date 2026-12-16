#!/bin/bash
# IMA-EXTENT D448: 7 interleaved pairs, alternating order, one layout thread.
# Usage: bash docs/m10/ima-extent-d448.sh <before-binary> <after-binary>
for i in 1 2 3 4 5 6 7; do
  if [ $((i % 2)) = 1 ]; then pair=("$1" "$2"); else pair=("$2" "$1"); fi
  for b in "${pair[@]}"; do
    n=$(GUI_LAYOUT_THREADS=1 /usr/bin/time -l "$b" 5000 cold1 7 2>&1 >/dev/null | awk '/instructions retired/{print $1}')
    echo "$i $(basename "$b") $n"
  done
done
uptime
