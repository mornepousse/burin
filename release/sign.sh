#!/usr/bin/env bash
# Signs the release files in dist/ with the project's key (minisign), asking its password once,
# and writes <file>.minisig beside each. Burin checks these before an update replaces it: a file
# they don't match is thrown away. Run it by hand, in a terminal, after release/build.sh.
# The key is ~/.config/burin-release/burin.key (or BURIN_SIGNING_KEY); its public half is in
# src/ui/update/install.rs.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
KEY=${BURIN_SIGNING_KEY:-$HOME/.config/burin-release/burin.key}
[ -f "$KEY" ] || { echo "No signing key at $KEY." >&2; exit 1; }
shopt -s nullglob
files=(dist/Burin-*.AppImage dist/Burin-*.exe dist/Burin-*.deb dist/Burin-*.rpm dist/Burin-*.zip)
[ ${#files[@]} -gt 0 ] || { echo "Nothing to sign in dist/: run release/build.sh first." >&2; exit 1; }
nix shell nixpkgs#minisign -c minisign -S -s "$KEY" -m "${files[@]}"
echo "Signed: ${files[*]}"
