#!/usr/bin/env bash
# Moves Meissa to a newer Acrux engine (run before each release, then make the UI compatible).
#
#   bash scripts/sync-acrux.sh [commit|tag|branch]    # default: main
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

url=https://github.com/Chlebqowy/acrux
ref=${1:-main}
# An annotated tag lists its commit as `^{}`; a full hash isn't listed at all.
rev=$(git ls-remote "$url" "$ref" "$ref^{}" | tail -n 1 | cut -f 1)
[[ -n $rev ]] || rev=$ref
[[ $rev =~ ^[0-9a-f]{40}$ ]] || { echo "No such Acrux commit, tag or branch: $ref" >&2; exit 1; }

old=$(sed -n 's/^acrux = .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml)
if [[ $old == "$rev" ]]; then
    echo "Already on Acrux $rev"
else
    sed -i.bak "s/^\(acrux = .*rev = \"\)[0-9a-f]*\"/\1$rev\"/" Cargo.toml && rm Cargo.toml.bak
    echo "Acrux ${old:0:7} -> ${rev:0:7}: $url/compare/${old:0:7}...${rev:0:7}"
fi

features=()
# Termux: Acrux's window library needs an activity backend to compile there.
[[ $(uname -o) != Android ]] || features=(--features native-activity)
cargo build --all-targets "${features[@]}"
cargo test "${features[@]}"
cargo clippy --all-targets "${features[@]}"
