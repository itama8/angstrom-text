#!/usr/bin/env bash
# Render an .angst document to per-page PNG images for visual review.
#
# Default: prints the browser editor's print view (same CSS and fonts as
# Print -> Save as PDF) through headless Chromium. --docx renders the Word
# export through LibreOffice instead, so editor and Word views can be compared.
#
# Needs: the angstrom binary (ANGSTROM_BIN, default target/release/angstrom),
# chromium (CHROMIUM, default /bin/chromium), pdftoppm (Poppler), and for
# --docx also soffice (LibreOffice). No Node or Playwright.
#
# Usage: scripts/page-images.sh [--dpi N] [--pages SPEC] [--docx] INPUT.angst OUTDIR
#   --dpi N      resolution in dots per inch (default 110)
#   --pages SPEC 1-based page selection, e.g. 2 or 2-4 (default: all pages)
#   --docx       render the DOCX export via LibreOffice instead of browser print
set -euo pipefail
cd "$(dirname "$0")/.."

dpi=110
pages=""
mode=browser
while [[ $# -gt 0 ]]; do
  case "$1" in
    --dpi) dpi="${2:?--dpi needs a number}"; shift 2 ;;
    --pages) pages="${2:?--pages needs a page or range like 2-4}"; shift 2 ;;
    --docx) mode=docx; shift ;;
    -h|--help) sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    --) shift; break ;;
    -*) echo "page-images: unknown option '$1'" >&2; exit 2 ;;
    *) break ;;
  esac
done
if [[ $# -ne 2 ]]; then
  echo "usage: scripts/page-images.sh [--dpi N] [--pages SPEC] [--docx] INPUT.angst OUTDIR" >&2
  exit 2
fi
input="$1"
outdir="$2"
if [[ ! -f "$input" ]]; then
  echo "page-images: cannot read $input" >&2
  exit 1
fi

BIN="${ANGSTROM_BIN:-$PWD/target/release/angstrom}"
if [[ ! -x "$BIN" ]]; then
  echo "page-images: $BIN not found; build it with 'cargo build --release' or set ANGSTROM_BIN" >&2
  exit 1
fi
if ! command -v pdftoppm >/dev/null; then
  echo "page-images: pdftoppm (Poppler) is required" >&2
  exit 1
fi
mkdir -p "$outdir"
outdir="$(cd "$outdir" && pwd)"
input="$(cd "$(dirname "$input")" && pwd)/$(basename "$input")"
pdf="$outdir/print.pdf"
rm -f "$pdf" "$outdir"/page-*.png

if [[ "$mode" == docx ]]; then
  SOFFICE="${SOFFICE:-soffice}"
  if ! command -v "$SOFFICE" >/dev/null; then
    echo "page-images: --docx needs LibreOffice (soffice)" >&2
    exit 1
  fi
  "$BIN" export-docx "$input" "$outdir/export.docx" >/dev/null
  "$SOFFICE" "-env:UserInstallation=file://$outdir/lo-profile" --headless \
    --convert-to pdf --outdir "$outdir" "$outdir/export.docx" >/dev/null
  mv "$outdir/export.pdf" "$pdf"
  rm -rf "$outdir/lo-profile"
else
  CHROMIUM="${CHROMIUM:-/bin/chromium}"
  if [[ ! -x "$CHROMIUM" ]] && ! command -v "$CHROMIUM" >/dev/null; then
    echo "page-images: Chromium is required (set CHROMIUM or install chromium)" >&2
    exit 1
  fi
  # Serve a copy so the input is never written back by the server.
  served="$outdir/served.angst"
  cp "$input" "$served"
  port="${ANGSTROM_TEST_PORT:-$(( 32000 + RANDOM % 1000 ))}"
  server=''
  trap 'if [[ -n "$server" ]]; then kill "$server" 2>/dev/null || true; fi' EXIT
  "$BIN" serve --host 127.0.0.1 --port "$port" --no-open --file "$served" >"$outdir/serve.log" 2>&1 &
  server=$!
  url="http://127.0.0.1:$port"
  ready=0
  for ((attempt = 0; attempt < 80; attempt++)); do
    kill -0 "$server" 2>/dev/null || { cat "$outdir/serve.log" >&2; exit 1; }
    if curl -fsS "$url/api/doc" >/dev/null 2>&1; then ready=1; break; fi
    sleep 0.1
  done
  if [[ "$ready" != 1 ]]; then
    echo "page-images: server did not become ready" >&2
    exit 1
  fi
  # --virtual-time-budget lets fonts and layout settle before printing.
  if ! "$CHROMIUM" --headless=new --no-sandbox --disable-gpu --no-pdf-header-footer \
      --virtual-time-budget=4000 --print-to-pdf="$pdf" "$url" >"$outdir/chromium.log" 2>&1; then
    "$CHROMIUM" --headless --no-sandbox --disable-gpu --no-pdf-header-footer \
      --virtual-time-budget=4000 --print-to-pdf="$pdf" "$url" >"$outdir/chromium.log" 2>&1
  fi
  kill "$server" 2>/dev/null || true
  wait "$server" 2>/dev/null || true
  server=''
  rm -f "$served" "$outdir/serve.log" "$outdir/chromium.log"
  if [[ ! -s "$pdf" ]]; then
    echo "page-images: Chromium did not produce a PDF" >&2
    exit 1
  fi
fi

args=(-png -r "$dpi")
if [[ -n "$pages" ]]; then
  first="${pages%%-*}"
  last="${pages##*-}"
  args+=(-f "$first" -l "$last")
fi
pdftoppm "${args[@]}" "$pdf" "$outdir/page"
total="$(pdfinfo "$pdf" | awk '/^Pages:/ {print $2}')"
for image in "$outdir"/page-*.png; do
  echo "$image"
done
echo "page-images: $total page(s) in $pdf ($mode view, ${dpi} dpi)" >&2
