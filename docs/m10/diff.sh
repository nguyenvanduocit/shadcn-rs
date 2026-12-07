#!/bin/sh
# Usage: diff.sh <snapshot-name> [git diff options] [-- paths]
# Shows what changed in the checkout since refs/snapshots/<name>, new untracked files included.
set -e
cd /Users/firegroup/projects/shadcn-rs
base=$1; shift
idx=$(mktemp /tmp/m10/idx.XXXXXX)
GIT_INDEX_FILE=$idx git read-tree HEAD
GIT_INDEX_FILE=$idx git add -A
t=$(GIT_INDEX_FILE=$idx git write-tree)
rm -f "$idx"
git diff "refs/snapshots/$base" "$t" "$@"
