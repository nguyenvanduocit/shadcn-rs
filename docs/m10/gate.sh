#!/bin/bash
cd /Users/firegroup/projects/shadcn-rs
run(){ echo "== $1"; shift; "$@" 2>&1 | grep -E "^(test result|error|warning: unused|FAILED|failures:|---- )|panicked|PASS|FAIL|/100" | tail -60; echo "== exit ${PIPESTATUS[0]}"; }
run fmt cargo fmt --all --check
run clippy cargo clippy --workspace --all-targets -- -D warnings
run tests cargo test -p gui-tls -p gui -p primitives -p shadcn
run cold-gui env GUI_COLD_CHECK=1 cargo test -p gui --lib
run cold-prim env GUI_COLD_CHECK=1 cargo test -p primitives
run release cargo check -p gui --release
echo "== DONE"
