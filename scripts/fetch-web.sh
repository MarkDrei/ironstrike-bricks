#!/usr/bin/env bash
# Downloads the web build of the latest successful CI run on main (or a given run id) into a folder.
#   scripts/fetch-web.sh [out-dir] [run-id]
set -euo pipefail
out=${1:-/tmp/claude-1000/bricks-web}
run=${2:-$(gh run list -w CI -b main -s success -L 1 --json databaseId -q '.[0].databaseId')}
rm -rf "$out" && mkdir -p "$out"
gh run download "$run" -n web -D "$out"
echo "run $run -> $out"; ls -l "$out"
