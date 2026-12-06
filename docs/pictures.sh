#!/usr/bin/env bash
# Draw the user guide's pictures: every docs/pictures/*.lua, run by the
# release gecko from that folder, writes its PNGs into docs/user-guide/img/.
#
# The pictures are committed, so the site does not need a gecko to build;
# run this again when what they show has changed. A script that fails stops
# the run, which is the point: a picture the guide shows and Gecko no longer
# draws is a page that has gone out of date.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release -q -p gecko-cli
gecko="$PWD/target/release/gecko"
mkdir -p docs/user-guide/img
cd docs/pictures
for script in *.lua; do
  [ "$script" = lib.lua ] && continue
  echo "── $script"
  "$gecko" run "$script"
done
# The tutorials that draw their own pictures, each from its own folder.
cd ../tutorials
for tour in */tour.lua; do
  echo "── tutorials/$tour"
  (cd "$(dirname "$tour")" && "$gecko" run tour.lua > /dev/null)
done
cd ../pictures

# The page itself, for what only the page draws: its panels, and the mesh
# coloured by every metric. With the page built (./build) and Node there.
cd ../..
if command -v node >/dev/null && [ -d front/node_modules/playwright ]; then
  echo "── page.mjs"
  node docs/pictures/page.mjs
else
  echo "── page.mjs skipped: no node, or no Playwright in front/node_modules"
fi
echo "pictures in docs/user-guide/img/"
