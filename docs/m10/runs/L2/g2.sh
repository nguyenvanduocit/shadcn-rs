#!/bin/bash
# G2 (D092): stress, every scene, 3 interleaved runs per binary per schedule.
cd /Users/firegroup/projects/shadcn-rs
out=docs/m10/runs/L2/g2-set$1
mkdir -p $out
echo "start $(uptime)" > $out/loads
for i in 1 2 3; do
  for b in before after; do
    for t in pool one; do
      f=$out/$b-$t-$i.log
      if [ $t = one ]; then export GUI_LAYOUT_THREADS=1; else unset GUI_LAYOUT_THREADS; fi
      { /usr/bin/time -p target/l2-$b/stress --run --cycles=0 --monkey=0; } > $f 2>&1
      echo "$b $t $i $(uptime)" >> $out/loads
    done
  done
done
echo "end $(uptime)" >> $out/loads
