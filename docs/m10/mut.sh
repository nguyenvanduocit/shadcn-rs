#!/bin/zsh
# Run the V4 mutant suite; print failing tests (no-fail-fast, aborts shown).
cd /Users/firegroup/projects/shadcn-rs
{ cargo test -p gui --lib -- --test-threads=1 engine:: list::view focus:: 2>&1; cargo test -p gui --test fork_doom 2>&1; } | grep -E "^test .*FAILED|^error\[|test result|fatal runtime|didn't exit" | sort | uniq | head -${1:-12} | cut -c1-200
