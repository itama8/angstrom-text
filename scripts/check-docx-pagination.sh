#!/usr/bin/env bash
# Adapted from the experiment's corpus -> serve -> print -> convert -> compare loop.
# Build WASM and the release binary first. Set NODE_PATH to a playwright-core install.
set -euo pipefail
cd "$(dirname "$0")/.."
SOFFICE="${SOFFICE:-soffice}"
if ! command -v "$SOFFICE" >/dev/null; then
  echo 'SKIP: LibreOffice (soffice) is not installed.'
  exit 0
fi
BIN="${ANGSTROM_BIN:-$PWD/target/release/angstrom}"
if [[ ! -x "$BIN" ]]; then
  echo 'Build the release binary (including the rebuilt WASM) first.' >&2
  exit 1
fi
OUT="$(mktemp -d "${TMPDIR:-/tmp}/angstrom-docx.XXXXXX")"
echo "Artifacts: $OUT"
server=''
trap 'if [[ -n "$server" ]]; then kill "$server" 2>/dev/null || true; fi' EXIT
python3 scripts/docx/make_corpus.py "$BIN" "$OUT"
docs=("$@")
if [[ ${#docs[@]} -eq 0 ]]; then docs=(report proposal airy trim long); fi
port="${ANGSTROM_TEST_PORT:-31042}"
for name in "${docs[@]}"; do
  dir="$OUT/$name"
  cp "$dir/report.omakase" "$dir/served.omakase"
  "$BIN" serve --host 127.0.0.1 --port "$port" --no-open --file "$dir/served.omakase" >"$dir/serve.log" 2>&1 &
  server=$!
  url="http://127.0.0.1:$port"
  for ((attempt=0; attempt<50; attempt++)); do
    kill -0 "$server" || { cat "$dir/serve.log" >&2; exit 1; }
    if curl -fsS "$url/api/doc" >"$dir/initial.json" 2>/dev/null; then break; fi
    sleep 0.1
  done
  cmp "$dir/report.omakase" "$dir/initial.json" || {
    # The server may normalize the source JSON on load.
    python3 -c 'import json,sys; a,b=[json.load(open(f)) for f in sys.argv[1:]]; assert a == b' "$dir/report.omakase" "$dir/initial.json"
  }
  "$BIN" export-docx "$dir/report.omakase" "$dir/export.docx"
  if [[ "${ANGSTROM_DOCX_CLICK:-0}" == 1 && "$name" == report ]]; then
    node scripts/docx/capture.cjs "$url" "$dir" click
    cmp "$dir/browser.docx" "$dir/export.docx"
    "$SOFFICE" "-env:UserInstallation=file://$OUT/lo-profile" --headless --convert-to pdf --outdir "$dir" "$dir/browser.docx"
    cp "$dir/browser.pdf" "$dir/export.pdf"
  else
    node scripts/docx/capture.cjs "$url" "$dir"
    "$SOFFICE" "-env:UserInstallation=file://$OUT/lo-profile" --headless --convert-to pdf --outdir "$dir" "$dir/export.docx"
  fi
  kill "$server"; wait "$server" || true; server=''
  "$BIN" numbers "$dir/report.omakase" >"$dir/numbers.tsv"
  port=$((port + 1))
done
python3 scripts/docx/compare.py "$OUT" "${docs[@]}"
