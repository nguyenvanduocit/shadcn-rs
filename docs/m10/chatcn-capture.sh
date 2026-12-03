#!/bin/sh
# Capture chatcn's live examples (client-rendered) for the chatcn port: for each preview URL in
# references/chatcn-docs/preview-urls.txt, the rendered DOM without scripts and a screenshot, in
# references/chatcn-docs/previews/<name>.{html,png}. Usage: chatcn-capture.sh <shard> <shards>
# (run several shards at once, each in its own browser session). Skips previews already captured.
set -u
shard=${1:-0}
shards=${2:-1}
root=$(cd "$(dirname "$0")/../.." && pwd)
dir="$root/references/chatcn-docs"
out="$dir/previews"
mkdir -p "$out"
export AGENT_BROWSER_EXECUTABLE_PATH="$HOME/.cloakbrowser/chromium-145.0.7632.109.2/Chromium.app/Contents/MacOS/Chromium"
s="chatcn$shard"
ab() { agent-browser --session "$s" "$@"; }
ab set viewport 1280 900 >/dev/null 2>&1
n=0
while read -r url; do
  n=$((n + 1))
  [ $((n % shards)) -eq "$shard" ] || continue
  name=$(basename "$url")
  [ -s "$out/$name.html" ] && continue
  ab open "$url" >/dev/null 2>&1 || { echo "FAIL open $name"; continue; }
  ab wait 5000 >/dev/null 2>&1
  ab eval "(() => { const c = document.documentElement.cloneNode(true); c.querySelectorAll('script,link[rel=preload],link[rel=modulepreload]').forEach(e => e.remove()); return c.outerHTML })()" > "$out/$name.html.tmp" 2>/dev/null \
    && mv "$out/$name.html.tmp" "$out/$name.html"
  ab screenshot --full "$out/$name.png" >/dev/null 2>&1 || ab screenshot "$out/$name.png" >/dev/null 2>&1
  echo "ok $name"
done < "$dir/preview-urls.txt"
ab close >/dev/null 2>&1
