#!/bin/bash
# IMA-EXTENT #1149: Chrome 145's boxes for the d446 controls (depth_chrome.html?case=d446) at widths 0 and 400,
# written to docs/m10/ima-extent-1149/chrome-<width>.json (one array of [x, y, w, h] per control, in preorder).
set -e
cd "$(dirname "$0")/../.."
C=$(find ~/.cloakbrowser/chromium-145.0.7632.109.2 -name Chromium -type f -perm -u+x | head -1)
out=docs/m10/ima-extent-1149
mkdir -p "$out"
page="file://$PWD/crates/gui/tests/typed_layout/depth_chrome.html"
for w in 0 400; do
  # Headless Chromium 145 may not exit after --dump-dom; one profile per width and a kill after 60 s.
  "$C" --headless=new --disable-gpu --no-first-run --user-data-dir="$PWD/$out/profile-$w" --window-size=800,600 \
    --dump-dom "$page?case=d446&width=$w" 2>/dev/null >"$out/dom-$w.html" &
  pid=$!
  for _ in $(seq 60); do grep -q '</body>' "$out/dom-$w.html" 2>/dev/null && break; sleep 1; done
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  python3 - "$out/dom-$w.html" "$out/chrome-$w.json" <<'EOF'
import sys, re, json, html
s = open(sys.argv[1]).read()
t = html.unescape(re.search(r'<body[^>]*>(.*)</body>', s, re.S).group(1)).strip()
d = json.loads(t)
json.dump(d, open(sys.argv[2], 'w'))
print(sys.argv[2], len(d), [len(x) for x in d])
EOF
done
