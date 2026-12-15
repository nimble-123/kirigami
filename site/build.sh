#!/bin/sh
# Builds the website into site/dist: the static page, kirigami compiled to
# WebAssembly (crates/kirigami_wasm), and the views the page shows without
# scripting (filled from that WebAssembly by site/fill.mjs, so they always
# match the linter). Serve it with any static server, e.g.
#   sh site/build.sh && python3 -m http.server -d site/dist 8000
set -eu
cd "$(dirname "$0")/.."
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
cargo build --release --locked -p kirigami-wasm --target wasm32-unknown-unknown
rm -rf site/dist
mkdir -p site/dist/assets site/dist/samples site/dist/fonts
cp site/index.html site/style.css site/app.js site/render.js site/worker.js site/nav.js site/dist/
cp site/samples/* site/dist/samples/
cp site/fonts/*.woff2 site/dist/fonts/
cp target/wasm32-unknown-unknown/release/kirigami_wasm.wasm site/dist/kirigami.wasm
# Keywords for the highlighting: the words kirigami's parsers know.
abap=$(grep -rohE '"[A-Z][A-Z-]*[A-Z]"' crates/kirigami_parser/src/abap | tr -d '"' | sort -u | tr '\n' ' ')
cds=$(grep -rohE '"[a-z][a-z_]*[a-z]"' crates/kirigami_parser/src/cds | tr -d '"' | sort -u | tr '\n' ' ')
# The pipelines above have no pipefail: a moved source directory would give
# an empty list, so stop here instead.
[ -n "${abap% }" ] || { echo "build.sh: no ABAP keywords found in crates/kirigami_parser/src/abap" >&2; exit 1; }
[ -n "${cds% }" ] || { echo "build.sh: no CDS keywords found in crates/kirigami_parser/src/cds" >&2; exit 1; }
printf 'self.KEYWORDS = { abap: "%s", cds: "%s" };\n' "$abap" "$cds" > site/dist/keywords.js
for f in logo-dark.svg logo-small-dark.svg favicon.svg apple-touch-icon.png social-preview.png; do
  cp "docs/assets/$f" site/dist/assets/
done
node site/fill.mjs site/dist
echo "site/dist: $(du -sh site/dist | cut -f1)"
