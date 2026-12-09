#!/bin/sh
# A stand-in for `claude -p --output-format json --json-schema ...`, used by tests/web.rs so
# no test calls the real CLI. It reads the transcript on stdin and prints one canned
# envelope: a read_profile tool call on the first round, the final answer once a tool result
# is in the transcript, and a decline for a message about the weather.
[ "$1" = "-p" ] || exit 2
input=$(cat)
case "$input" in
*weather*)
  echo '{"type":"result","is_error":false,"structured_output":{"content":[{"type":"text","text":"{\"kind\": \"decline\", \"reason\": \"Sunny today.\"}"}]}}'
  ;;
*"Tool result"*)
  echo '{"type":"result","is_error":false,"structured_output":{"content":[{"type":"text","text":"{\"kind\": \"answer\", \"text\": \"From the fake CLI: read Rust as the stricter sibling.\", \"cites\": [5000]}"}]}}'
  ;;
*)
  echo '{"type":"result","is_error":false,"structured_output":{"content":[{"type":"tool_use","name":"read_profile","input":{}}]}}'
  ;;
esac
