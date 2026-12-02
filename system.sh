#!/usr/bin/env bash
# The heavy tier: scripts that build a whole model and take seconds each,
# too slow for every push. Not part of `./check.sh`; CI runs it on demand
# and on a tag (.github/workflows/system.yml).
#
# A test is a Lua script, run by `gecko run`, that passes when it gets to the
# end: it checks what it claims with Lua's `assert`. Two places hold them:
#
#   tests/system/*.lua        tests and nothing else
#   docs/tutorials/*/*.lua    the tutorials, whose claims are checked here
#
# A module such as `box.lua` runs too: it defines a function and hands it
# back, which takes no time and at least proves it parses.
#
# Each script runs in a scratch copy of its own directory, so it can read the
# data files beside it and write what it likes without touching the
# repository. The copies are kept under $GECKO_SYSTEM_OUT (default
# target/system) to look at afterwards.
#
#   ./system.sh            everything
#   ./system.sh half       only the scripts whose path contains "half"
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

filter="${1:-}"
out="${GECKO_SYSTEM_OUT:-target/system}"

echo "── the command line, optimised ───────────────────────────────"
cargo build --release -p gecko-cli
gecko="$PWD/target/release/gecko"

scripts=()
for f in tests/system/*.lua docs/tutorials/*/*.lua; do
  [ -f "$f" ] || continue
  [[ -z "$filter" || "$f" == *"$filter"* ]] || continue
  scripts+=("$f")
done
if [ ${#scripts[@]} -eq 0 ]; then
  echo "no script matches '${filter}'" >&2
  exit 1
fi

rm -rf "$out"
mkdir -p "$out"
failed=()
for f in "${scripts[@]}"; do
  dir="$(dirname "$f")"
  name="$(basename "$f" .lua)"
  copy="$out/${dir//\//_}"
  [ -d "$copy" ] || cp -R "$dir" "$copy"
  printf '── %-50s' "$f"
  start=$SECONDS
  if (cd "$copy" && "$gecko" run "$name.lua") > "$copy/$name.log" 2>&1; then
    echo " ok   $((SECONDS - start)) s"
  else
    echo " FAIL $((SECONDS - start)) s"
    sed 's/^/   | /' "$copy/$name.log" | tail -20
    failed+=("$f")
  fi
done

if [ ${#failed[@]} -gt 0 ]; then
  echo
  echo "${#failed[@]} of ${#scripts[@]} failed: ${failed[*]}" >&2
  echo "their output and files are in $out" >&2
  exit 1
fi
echo
echo "all ${#scripts[@]} passed"
