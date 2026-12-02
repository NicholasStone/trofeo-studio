#!/bin/sh
# API v1 curl example. Token content goes through a private header file, never argv.
set -eu
: "${TROFEO_TOKEN_FILE:?Set the path to an owner-only application credential file}"
: "${TROFEO_EXTERNAL_PORT:?Set the local Studio HTTP port}"
case "$TROFEO_EXTERNAL_PORT" in ''|*[!0-9]*) exit 2;; esac
[ "$TROFEO_EXTERNAL_PORT" -ge 1 ] && [ "$TROFEO_EXTERNAL_PORT" -le 65535 ]
umask 077
headers=$(mktemp)
trap 'rm -f "$headers"' EXIT HUP INT TERM
{ printf 'Authorization: Bearer '; tr -d '\r\n' < "$TROFEO_TOKEN_FILE"; printf '\n'; } > "$headers"
curl --noproxy '*' --fail-with-body --silent --show-error --max-time 5 \
  --request PUT --header "@$headers" --header 'Content-Type: application/json' \
  --data-binary '{"values":{"message":{"type":"string","value":"原创灯塔模拟：curl 已就绪","ttl_ms":30000}}}' \
  "http://127.0.0.1:$TROFEO_EXTERNAL_PORT/api/v1/external/values"
