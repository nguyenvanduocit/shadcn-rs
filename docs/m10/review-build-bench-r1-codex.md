# BUILD-BENCH round 1

1. **Background cleanup can abandon a running build.** At `tools/buildbench.sh:189`, make the scratch volume run out of space after both loops start, then interrupt the lead sleep. If creating the absent `bg-stop` fails, its nonzero status triggers `set -e` before line 190 signals either group. The EXIT trap retries the same failing write. A loop already waiting on Cargo can leave Cargo and rustc compiling after the script exits. There is also a signal window between launch at line 180 and PID registration at line 181. A TERM delivered there makes the trap miss the newly launched group.

2. **Concurrent runs can delete each other's active directories and corrupt timings.** Start two invocations with `--case cold --bg 0 --runs 1`. Line 232 gives both the same key. Line 235 in the second invocation deletes the first invocation's live target directory. Lines 202–203 also assign both measurements the same time file and log. The prefix check proves neither ownership nor exclusive use.

3. **An inherited Cargo override directs cleanup into another agent's target.** With `CARGO_TARGET_DIR=/Volumes/Build/shadcn-rs/agents/OTHER` and `--case cold --bg 2`, line 157 runs `cargo clean -p gui` against OTHER. The wrapper preserves that override at `tools/bin/cargo:29`. All three builds also share that target, invalidating the cold and concurrent workload labels.

4. **Even default Cargo invocations can recursively delete unrelated agent directories.** Run `--case cold --bg 0` when the build root has no `.pruned` stamp and a sibling agent directory has a four-day-old `.used` marker. Line 236 invokes the wrapper, whose sweep at `tools/bin/cargo:42–46` removes that sibling regardless of its name. This bypasses the harness's deletion guard entirely.

5. **Scratch and deletion accept roots inside the checkout or under /tmp.** I ran `SHADCN_RS_AGENT_ROOT=/tmp /bin/bash tools/buildbench.sh --dry-run --case cold --bg 2`. It printed scratch under `/tmp/BUILDBENCH-scratch` and `rm -rf /tmp/BUILDBENCH-cold-1`. Lines 93 and 144 would delete and write there on a real run passing preflight. Setting the root to the checkout similarly targets a pre-existing `BUILDBENCH-cold-1` there. Line 92 checks only the basename.

FAIL
