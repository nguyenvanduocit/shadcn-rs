#!/bin/zsh
tag=$1
cd /Users/firegroup/projects/shadcn-rs
out=$(CARGO_BUILD_JOBS=4 cargo test -p gui --lib --release --no-run 2>&1)
if echo "$out" | grep -q "^error"; then echo "BUILD FAILED"; echo "$out" | grep -A5 "^error" | head -30; exit 1; fi
bin=$(echo "$out" | grep Executable | sed 's/.*(\(.*\))/\1/')
cp "$bin" /tmp/m10/rp/bin-$tag && echo "built $tag"
