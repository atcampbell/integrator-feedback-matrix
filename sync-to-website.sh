#!/usr/bin/env bash
# Build the Rust code for the browser and copy it, with the page's JS, into an
# experiment folder in the website (an Astro project).
#
# Usage: ./sync-to-website.sh <experiment-dir>
#    or: npm run build:website -- <experiment-dir>
#   e.g. ./sync-to-website.sh ../website/src/experiments/integrator-feedback-matrix
#
# Writes:
#   <experiment-dir>/pkg/       the wasm-pack output (--target web)
#   <experiment-dir>/scripts/   js/*.js as they are, and index.js as main.js
#   <experiment-dir>/styles/style.css   the <style> block in index.html
#
# index.js loads the webpack build of ./pkg. main.js is the same code changed
# to load the --target web build: it imports ../pkg/index.js and calls its
# init() before running, and the js/ imports point to the same folder.
#
# Not copied: the markup in index.html's <body>.

set -euo pipefail

if [[ $# -ne 1 ]]; then
    echo "Usage: $0 <experiment-dir>" >&2
    exit 1
fi

project_dir="$(cd "$(dirname "$0")" && pwd)"
target_dir="$(mkdir -p "$1" && cd "$1" && pwd)"

cd "$project_dir"

echo "Building Rust into $target_dir/pkg"
wasm-pack build --target web --release --out-name index --out-dir "$target_dir/pkg"
# wasm-pack adds a .gitignore that ignores everything; the website commits pkg/.
rm -f "$target_dir/pkg/.gitignore" "$target_dir/pkg/README.md"

echo "Copying JS into $target_dir/scripts"
mkdir -p "$target_dir/scripts"
cp js/*.js "$target_dir/scripts/"

main_js="$(mktemp)"
trap 'rm -f "$main_js"' EXIT

sed \
    -e "s#from './js/#from './#" \
    -e "s#^import('./pkg').catch(console.error).then((rust_module) => {\$#import init, * as rust_module from '../pkg/index.js';\\
\\
init().then(() => {#" \
    -e '$s#^});$#}).catch(console.error);#' \
    index.js > "$main_js"

# Stop if index.js no longer has the lines the edits above expect, rather
# than copying a main.js that fails in the browser.
if ! grep -q "^init().then(() => {\$" "$main_js" \
    || ! tail -n 1 "$main_js" | grep -q "^}).catch(console.error);\$" \
    || grep -q "from './js/" "$main_js"; then
    echo "error: index.js has changed shape; update the edits in $0" >&2
    exit 1
fi

cat "$main_js" > "$target_dir/scripts/main.js"

echo "Copying CSS into $target_dir/styles"
style_css="$(mktemp)"
trap 'rm -f "$main_js" "$style_css"' EXIT

# Everything between <style> and </style>, without the indentation it has
# inside index.html: the first non-blank line's leading whitespace is
# removed from every line that starts with it.
awk '
    /<style>/ { inside = 1; next }
    /<\/style>/ { inside = 0 }
    !inside { next }
    indent == "" && /[^[:space:]]/ { match($0, /^[[:space:]]*/); indent = substr($0, 1, RLENGTH) }
    indent != "" && substr($0, 1, length(indent)) == indent { $0 = substr($0, length(indent) + 1) }
    { print }
' index.html > "$style_css"

if [[ ! -s "$style_css" ]]; then
    echo "error: no <style> block found in index.html" >&2
    exit 1
fi

mkdir -p "$target_dir/styles"
cat "$style_css" > "$target_dir/styles/style.css"

echo "Done"
