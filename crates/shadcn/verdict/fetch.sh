#!/usr/bin/env bash
# Fetch both pinned reference trees and the native gallery's photo fixtures.
# Photo fixtures live in .photos/<name>.png for the gallery's `photo(name)`.
# Idempotent and offline once complete: run.sh calls it every run.
set -euo pipefail
cd "$(dirname "$0")"
react_pin=45bbf9ba23c9c0f63d38887947e5fb06f59c7da3
react_tree=react/.shadcn-ui
if [ ! -e "$react_tree/.git" ]; then
  git clone -q --filter=blob:none --no-checkout --depth 1 --revision="$react_pin" https://github.com/shadcn-ui/ui "$react_tree"
fi
if [ ! -f "$react_tree/apps/v4/public/avatars/02.png" ] || [ "$(git -C "$react_tree" rev-parse HEAD)" != "$react_pin" ]; then
  git -C "$react_tree" sparse-checkout set --no-cone /apps/v4/examples/radix /apps/v4/registry/bases/radix /apps/v4/registry/styles /apps/v4/registry/icons /apps/v4/registry/themes.ts /apps/v4/components /apps/v4/hooks /apps/v4/lib /packages/shadcn/src/tailwind.css '/apps/v4/app/(app)/(typeset)/typeset.css' /apps/v4/public/avatars
  git -C "$react_tree" cat-file -e "$react_pin^{commit}" || git -C "$react_tree" fetch -q origin "$react_pin"
  git -C "$react_tree" reset -q --hard "$react_pin"
fi
# Framework examples live outside the Radix examples directory at this pin.
if [ ! -f "$react_tree/apps/v4/registry/new-york-v4/examples/form-formisch-demo.tsx" ]; then
  git -C "$react_tree" sparse-checkout add '/apps/v4/registry/new-york-v4/examples/form-formisch-*.tsx' \
    '/apps/v4/registry/new-york-v4/examples/form-tanstack-*.tsx' '/apps/v4/registry/new-york-v4/examples/form-rhf-*.tsx'
fi
PIN=d1bf1b3a2d1a824b19f32d7253a28a43797b8253
if [ ! -d .shadcn-vue/.git ]; then
  git clone -q --filter=blob:none --no-checkout https://github.com/unovue/shadcn-vue .shadcn-vue
fi
git -C .shadcn-vue sparse-checkout set --no-cone \
  /apps/v4/registry /apps/v4/components/demo /apps/v4/lib /apps/v4/styles /packages/cli/src/tailwind.css \
  /apps/v4/components/MessageAnimated.vue /apps/v4/components/Markdown.vue /apps/v4/components/MarkdownCodeBlock.vue \
  /apps/v4/public/typeset.css
# The clone starts with an empty index (--no-checkout), so the tree is set from
# the pin every run, not only when HEAD differs: HEAD may already be the pin.
git -C .shadcn-vue cat-file -e "$PIN^{commit}" 2>/dev/null || git -C .shadcn-vue fetch -q origin "$PIN"
git -C .shadcn-vue reset -q --hard "$PIN"

# Photos are third-party, so never committed. Named after the URL: a GitHub
# login (`github.com/shadcn.png` → shadcn) or an Unsplash id. GitHub serves
# avatars as JPEG or PNG, so each is converted (sips, macOS, as shoot.mjs's
# browser is); a photo is written whole or not at all.
mkdir -p .photos
# SidebarDemo uses the React registry's local portrait.
sidebar_photo=.photos/react-sidebar-shadcn.png
if [ ! -f "$sidebar_photo" ]; then
  tmp="$(mktemp -d .photos/download.XXXXXX)"
  trap 'rm -rf "$tmp"' EXIT
  sips -s format png "$react_tree/apps/v4/public/avatars/shadcn.jpg" --out "$tmp/sidebar.png" >/dev/null
  mv "$tmp/sidebar.png" "$sidebar_photo"
  rmdir "$tmp"
  trap - EXIT
fi
# Pin the exact reference bytes of the React aspect-ratio example's gradient.
gradient_sha=82a889804014e7d2669ca3ccb9a0d44985c08dfacafb719195d97de423d25cc3
gradient=.photos/react-aspect-ratio.png
if [ ! -f "$gradient" ] || ! printf '%s  %s\n' "$gradient_sha" "$gradient" | shasum -a 256 --status -c; then
  tmp="$(mktemp -d .photos/download.XXXXXX)"
  trap 'rm -rf "$tmp"' EXIT
  curl -fsSL https://avatar.vercel.sh/shadcn1 -o "$tmp/gradient.png"
  printf '%s  %s\n' "$gradient_sha" "$tmp/gradient.png" | shasum -a 256 -c
  mv "$tmp/gradient.png" "$gradient"
  rmdir "$tmp"
  trap - EXIT
fi
grep -rhoE 'https://(github\.com/[A-Za-z0-9-]+\.png|images\.unsplash\.com/photo-[0-9a-f-]+\?[^"'\'' ]*)' \
  .shadcn-vue/apps/v4/components/demo | sort -u | while read -r url; do
  name="$(basename "${url%%\?*}" .png)"
  [ -f ".photos/$name.png" ] && continue
  case "$url" in *unsplash*) url="$url&fm=png" ;; esac
  tmp="$(mktemp -d .photos/download.XXXXXX)"
  curl -sfL "$url" -o "$tmp/raw"
  sips -s format png "$tmp/raw" --out "$tmp/$name.png" >/dev/null
  mv "$tmp/$name.png" ".photos/$name.png"
  rm -rf "$tmp"
  echo "photo $name"
done
# avatar.vercel.sh/<name> draws a gradient from <name>; ItemImageDemo builds
# that URL from each song's title, so no literal URL is there to find.
grep -oE "title: '[^']+'" .shadcn-vue/apps/v4/components/demo/ItemImageDemo.vue | cut -d"'" -f2 | while read -r name; do
  [ -f ".photos/$name.png" ] && continue
  tmp="$(mktemp -d .photos/download.XXXXXX)"
  curl -sfL "https://avatar.vercel.sh/$(printf %s "$name" | sed 's/ /%20/g')" -o "$tmp/$name.png"
  mv "$tmp/$name.png" ".photos/$name.png"
  rm -rf "$tmp"
  echo "photo $name"
done
