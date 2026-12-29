#!/usr/bin/env bash
# Makes the `shadcn-forge` rustup toolchain that rust-toolchain.toml pins (D236, D237). It is the real 1.100.1
# toolchain (the rustc Forge's backend plugin is built for) with one change: its `cargo` is tools/bin/cargo, which
# compiles through Forge into this agent's own target directory. Because rustup's `cargo` proxy picks the
# toolchain from rust-toolchain.toml, every `cargo` run in this repo gets it, whatever PATH the shell has.
# Run once per machine, and again after the base toolchain changes. Idempotent.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd -P)"
base="1.100.1"
host="$(rustc +"$base" -vV 2>/dev/null | sed -n 's/^host: //p' || true)"
[ -n "$host" ] || { rustup toolchain install "$base" --profile minimal --component clippy --component rustfmt; host="$(rustc +"$base" -vV | sed -n 's/^host: //p')"; }
rustup component add --toolchain "$base" clippy rustfmt >/dev/null
real="$(rustup run "$base" rustc --print sysroot)"
dir="${SHADCN_RS_TOOLCHAIN_DIR:-/Volumes/Build/shadcn-rs/toolchain}"
rm -rf "$dir"
mkdir -p "$dir/bin"
for entry in "$real"/*; do
  [ "$(basename "$entry")" = bin ] || ln -s "$entry" "$dir/$(basename "$entry")"
done
for tool in "$real"/bin/*; do
  [ "$(basename "$tool")" = cargo ] || ln -s "$tool" "$dir/bin/$(basename "$tool")"
done
ln -s "$root/tools/bin/cargo" "$dir/bin/cargo"
printf '%s\n' "$real/bin/cargo" > "$dir/real-cargo"
rustup toolchain link shadcn-forge "$dir"
command -v forge >/dev/null || [ -x "$HOME/.forge/bin/forge" ] || echo "note: Forge is not installed (curl -fsSL https://raw.githubusercontent.com/0xtlt/forge/main/install.sh | sh)"
echo "shadcn-forge -> $dir (base $base, $host)"
if [ "$(uname -s)" = Darwin ]; then
  python3 "$root/tools/metal.py" doctor || echo "Metal tools incomplete. See docs/metal-simd.md for setup."
fi
