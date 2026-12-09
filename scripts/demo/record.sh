#!/usr/bin/env bash
# Record the skillpath demo video (docs/demo/skillpath-demo.mp4).
#
# Usage, from anywhere:
#   ANTHROPIC_API_KEY=... scripts/demo/record.sh     # build release, record, encode
#   AGENT_BACKEND=claude-cli scripts/demo/record.sh  # same, live agent via the Claude Code CLI
#   SKIP_BUILD=1 ...                                 # reuse an existing release build
#   scripts/demo/record.sh --offline                 # rehearsal with no live agent; writes
#                                                    # target/demo/skillpath-demo-offline.mp4
#
# Needs: cargo-leptos, ffmpeg, node, and a global `npm i -g playwright` with Chromium
# installed (`playwright install chromium`). This is tooling only: the product has no JS build.
#
# Each segment runs the release server on 127.0.0.1:3100 from a scratch directory with a
# fresh SQLite database (the repo's own skillpath.db is never touched), because AGENT_FAULT
# is read once at startup:
#   1. main    - live agent, no fault: profile, gaps, path, check + versions, Tutor chat with
#                Claude (ANTHROPIC_API_KEY or AGENT_BACKEND=claude-cli passed through)
#   2. timeout - AGENT_FAULT=timeout, no key: the graph fallback with the timeout notice
# Without a key or AGENT_BACKEND the script refuses to record, unless --offline is given.
# The key is only passed to the server's environment; it is never printed or written.
# The final video must be 90 s or less; a longer result is not written.
set -euo pipefail

OFFLINE=0
for arg in "$@"; do
  case "$arg" in
    --offline) OFFLINE=1 ;;
    *) echo "usage: record.sh [--offline]" >&2; exit 2 ;;
  esac
done
key_set=0
case "${ANTHROPIC_API_KEY:-}" in *[![:space:]]*) key_set=1 ;; esac
if [ "$OFFLINE" = 0 ] && [ "$key_set" = 0 ] && [ "${AGENT_BACKEND:-}" != "claude-cli" ]; then
  echo "record.sh: the demo shows the live agent. Set ANTHROPIC_API_KEY or AGENT_BACKEND=claude-cli," >&2
  echo "or pass --offline for a rehearsal recording (written to target/demo/, not docs/demo/)." >&2
  exit 1
fi

REPO="$(cd "$(dirname "$0")/../.." && pwd)"
PORT=3100
OUT="$REPO/docs/demo/skillpath-demo.mp4"
[ "$OFFLINE" = 1 ] && OUT="$REPO/target/demo/skillpath-demo-offline.mp4"
MAX_SECONDS=90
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
  local name="$1" fault="$2" live="$3"
  local dir="$WORK/$name"
  local unset_live=()
  mkdir -p "$dir/video"
  cp "$REPO/Cargo.toml" "$REPO/skills.json" "$dir/"
  if [ "$live" = 1 ]; then
    echo "segment $name: starting server (live agent, no fault)"
  else
    unset_live=(-u ANTHROPIC_API_KEY -u AGENT_BACKEND)
    echo "segment $name: starting server (AGENT_FAULT=${fault:-none}, no live agent)"
  fi
  (
    cd "$dir"
    exec env ${unset_live[@]+"${unset_live[@]}"} \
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
  if [ "$live" = 1 ] && ! grep -q "^skillpath: agent on" "$dir/server.log"; then
    echo "record.sh: the server did not start the live agent; its log says:" >&2
    cat "$dir/server.log" >&2
    exit 1
  fi
  node "$REPO/scripts/demo/record.mjs" "$name" "http://127.0.0.1:$PORT" "$dir/video"
  kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null || true; SERVER_PID=""
  while lsof -iTCP:"$PORT" -sTCP:LISTEN >/dev/null 2>&1; do sleep 0.2; done
}

run_segment main "" $((1 - OFFLINE))
run_segment timeout timeout 0

# Trim each segment's blank lead-in, cut it to length and speed up the live waits (the
# filter written by record.mjs), join, and encode once.
LIST="$WORK/concat.txt"
: >"$LIST"
for name in main timeout; do
  dir="$WORK/$name/video"
  src="$(ls "$dir"/*.webm | head -1)"
  lead="$(cat "$dir/lead.txt")"
  ffmpeg -v error -y -ss "$lead" -i "$src" -an \
    -filter_complex "$(cat "$dir/filter.txt")" -map "[out]" \
    -c:v libx264 -preset slow -crf 20 "$WORK/$name.mp4"
  echo "file '$WORK/$name.mp4'" >>"$LIST"
done
ffmpeg -v error -y -f concat -safe 0 -i "$LIST" \
  -c:v libx264 -preset slow -crf 22 -pix_fmt yuv420p -movflags +faststart "$WORK/final.mp4"
duration="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$WORK/final.mp4")"
if ! awk -v d="$duration" -v m="$MAX_SECONDS" 'BEGIN { exit !(d <= m) }'; then
  echo "record.sh: the video is $duration s, over $MAX_SECONDS s; $OUT not written" >&2
  exit 1
fi
mkdir -p "$(dirname "$OUT")"
mv "$WORK/final.mp4" "$OUT"
ffprobe -v error -show_entries stream=codec_name,width,height,pix_fmt:format=duration,size "$OUT"
echo "wrote $OUT"
