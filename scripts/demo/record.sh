#!/usr/bin/env bash
# Record the skillpath demo video (docs/demo/skillpath-demo.mp4).
#
# Usage, from anywhere:
#   scripts/demo/record.sh            # build release, record the three segments, encode
#   SKIP_BUILD=1 scripts/demo/record.sh   # reuse an existing `cargo leptos build --release`
#
# Needs: cargo-leptos, ffmpeg, node, and a global `npm i -g playwright` with Chromium
# installed (`playwright install chromium`). This is tooling only: the product has no JS build.
#
# Each segment runs the release server on 127.0.0.1:3100 from a scratch directory with a
# fresh SQLite database (the repo's own skillpath.db is never touched), because AGENT_FAULT
# is read once at startup:
#   1. offline   - no key, no fault: profile, gaps, path, check + versions, Tutor chat
#   2. timeout   - AGENT_FAULT=timeout: the graph fallback with the timeout notice
#   3. badjson   - AGENT_FAULT=badjson: the could-not-read fallback
# No API key is used; ANTHROPIC_API_KEY is unset for every run.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/../.." && pwd)"
PORT=3100
OUT="$REPO/docs/demo/skillpath-demo.mp4"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/skillpath-demo.XXXXXX")"
SERVER_PID=""

cleanup() {
  if [ -n "$SERVER_PID" ] && kill -0 "$SERVER_PID" 2>/dev/null; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -rf "$WORK"
}
trap cleanup EXIT

if [ "${SKIP_BUILD:-0}" != "1" ]; then
  # cargo-leptos downloads wasm-opt on a release build. With no network that last step fails
  # after the WASM bundle is already written to target/site/pkg (unoptimised); then build the
  # server binary with cargo directly and record with that bundle.
  if ! (cd "$REPO" && cargo leptos build --release); then
    [ -f "$REPO/target/site/pkg/skillpath.wasm" ] || { echo "no WASM bundle" >&2; exit 1; }
    echo "cargo leptos build --release failed (wasm-opt offline?); building the server only"
    (cd "$REPO" && LEPTOS_OUTPUT_NAME=skillpath cargo build --release --no-default-features --features ssr --bin skillpath)
  fi
fi

BIN="$REPO/target/release/skillpath"
[ -x "$BIN" ] || { echo "missing $BIN; run cargo leptos build --release" >&2; exit 1; }
if lsof -iTCP:"$PORT" -sTCP:LISTEN >/dev/null 2>&1; then
  echo "port $PORT is busy" >&2; exit 1
fi

PLAYWRIGHT_MODULE="$(npm root -g)/playwright"
export PLAYWRIGHT_MODULE

run_segment() {
  local name="$1" fault="$2"
  local dir="$WORK/$name"
  mkdir -p "$dir/video"
  cp "$REPO/Cargo.toml" "$REPO/skills.json" "$dir/"
  echo "segment $name: starting server (AGENT_FAULT=${fault:-none})"
  (
    cd "$dir"
    exec env -u ANTHROPIC_API_KEY \
      AGENT_FAULT="$fault" \
      LEPTOS_OUTPUT_NAME=skillpath \
      LEPTOS_SITE_ROOT="$REPO/target/site" \
      LEPTOS_SITE_PKG_DIR=pkg \
      LEPTOS_SITE_ADDR="127.0.0.1:$PORT" \
      LEPTOS_ENV=PROD \
      "$BIN" >"$dir/server.log" 2>&1
  ) &
  SERVER_PID=$!
  for _ in $(seq 1 100); do
    curl -fs "http://127.0.0.1:$PORT/" >/dev/null 2>&1 && break
    sleep 0.2
  done
  curl -fs "http://127.0.0.1:$PORT/" >/dev/null || { cat "$dir/server.log" >&2; exit 1; }
  node "$REPO/scripts/demo/record.mjs" "$name" "http://127.0.0.1:$PORT" "$dir/video"
  kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null || true; SERVER_PID=""
  while lsof -iTCP:"$PORT" -sTCP:LISTEN >/dev/null 2>&1; do sleep 0.2; done
}

run_segment offline ""
run_segment timeout timeout
run_segment badjson badjson

# Trim each segment's blank lead-in (written by record.mjs), join, and encode once.
LIST="$WORK/concat.txt"
: >"$LIST"
for name in offline timeout badjson; do
  dir="$WORK/$name/video"
  src="$(ls "$dir"/*.webm | head -1)"
  lead="$(cat "$dir/lead.txt")"
  length="$(cat "$dir/length.txt")"
  ffmpeg -v error -y -ss "$lead" -t "$length" -i "$src" -an \
    -vf "scale=1440:900:flags=lanczos,fps=30,format=yuv420p" \
    -c:v libx264 -preset slow -crf 20 "$WORK/$name.mp4"
  echo "file '$WORK/$name.mp4'" >>"$LIST"
done
mkdir -p "$(dirname "$OUT")"
ffmpeg -v error -y -f concat -safe 0 -i "$LIST" \
  -c:v libx264 -preset slow -crf 22 -pix_fmt yuv420p -movflags +faststart "$OUT"
ffprobe -v error -show_entries stream=codec_name,width,height,pix_fmt:format=duration,size "$OUT"
echo "wrote $OUT"
