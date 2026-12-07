#!/bin/zsh
tag=$1; shift
cd /tmp/m10/rp
./bin-$tag compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays --exact --nocapture > full-$tag.log 2>&1
echo "exit $?"
grep -E "cases of" full-$tag.log | cut -c1-700
grep -oE "^case [0-9]+ \[[^]]*\]: .{0,160}" full-$tag.log > cases-$tag.txt
echo "found cases: $(wc -l < cases-$tag.txt)"
sed -E 's/^case [0-9]+ \[[^]]*\]: //' cases-$tag.txt | cut -c1-50 | sort | uniq -c | sort -rn | head -8
grep -E "^hop p99|^the UI's take|hops measured" full-$tag.log | head -3
