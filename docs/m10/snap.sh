#!/bin/sh
# Usage: snap.sh <name>  -> saves the current checkout (tracked + untracked, honouring .gitignore)
# as refs/snapshots/<name> without touching HEAD, the index or the working tree.
set -e
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel 2>/dev/null || echo /Users/firegroup/projects/shadcn-rs)"
idx=$(mktemp /tmp/m10/idx.XXXXXX)
GIT_INDEX_FILE=$idx git read-tree HEAD
GIT_INDEX_FILE=$idx git add -A
t=$(GIT_INDEX_FILE=$idx git write-tree)
rm -f "$idx"
c=$(git commit-tree "$t" -p HEAD -m "snapshot $1")
git update-ref "refs/snapshots/$1" "$c"
echo "$c"
