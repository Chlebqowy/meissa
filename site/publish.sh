#!/usr/bin/env bash
# Publishes site/ to https://chlebqowy.github.io/meissa/ (the meissa/ folder of the public
# Chlebqowy/chlebqowy.github.io repo). Only when releasing: once this page is live, the Acrux and
# Orbit pages, the home page and the Orbit app start showing Meissa by themselves.
#
#   bash site/publish.sh [commit message]
set -euo pipefail

MSG="${1:-Publish the Meissa page}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CHECKOUT="${TMPDIR:-/tmp}/chlebqowy.github.io"

if [[ -d "$CHECKOUT/.git" ]]; then
  git -C "$CHECKOUT" pull --ff-only -q
else
  rm -rf "$CHECKOUT"
  gh repo clone Chlebqowy/chlebqowy.github.io "$CHECKOUT" -- -q
fi

mkdir -p "$CHECKOUT/meissa"
rsync -a --delete --exclude='.shots/' --exclude='.gitignore' --exclude='publish.sh' \
  "$ROOT/site/" "$CHECKOUT/meissa/"

git -C "$CHECKOUT" add -A meissa
if git -C "$CHECKOUT" diff --cached --quiet; then
  echo "Nothing to publish."
  exit 0
fi

git -C "$CHECKOUT" commit -q -m "$MSG"
git -C "$CHECKOUT" push -q
echo "Published: https://chlebqowy.github.io/meissa/"
