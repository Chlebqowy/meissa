#!/usr/bin/env bash
# Writes THIRD_PARTY_NOTICES.txt (needs cargo-about: cargo install cargo-about --features cli).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
# Acrux's library brings its fonts: their licences are in the pinned checkout.
acrux=$(cargo metadata --format-version 1 --locked |
    python3 -c 'import json, os, sys; print(next(os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"] if p["name"] == "acrux-ai"))')
crates=$(mktemp)
trap 'rm -f "$crates"' EXIT
# -o: cargo-about refuses a redirected stdout under PowerShell.
cargo about generate --locked --fail -o "$crates" packaging/licenses/about.hbs
{
    cat "$crates"
    for file in "$acrux"/assets/fonts/*_OFL.txt "$acrux"/assets/fonts/NERD_FONTS_LICENSE.txt; do
        printf '\n================================================================================\n%s\n\n' "${file##*/}"
        cat "$file"
    done
} | tr -d '\r' >THIRD_PARTY_NOTICES.txt
