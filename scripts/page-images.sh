#!/usr/bin/env bash
# Render an .angst document to per-page PNG images for visual review.
#
# Default: prints the browser editor's print view (same CSS and fonts as
# Print -> Save as PDF) through headless Chromium. --docx renders the Word
# export through LibreOffice instead, so editor and Word views can be compared.
#
# Rendering happens in a private temporary directory and is published to
# OUTDIR only after the requested pages were produced. A failed or repeated
# render never erases the previous good preview; stale page images from the
# previous manifest are replaced, unrelated files are left alone.
#
# Needs: the angstrom binary (ANGSTROM_BIN, default target/release/angstrom),
# chromium (CHROMIUM, default /bin/chromium), pdftoppm/pdfinfo (Poppler),
# python3 for the manifest, and for --docx also soffice (LibreOffice).
# No Node or Playwright. RENDER_TIMEOUT (seconds, default 90) bounds each
# renderer invocation; failure logs are kept in OUTDIR/render-failure.log.
#
# Usage: scripts/page-images.sh [--dpi N] [--pages SPEC] [--docx] INPUT.angst OUTDIR
#   --dpi N      resolution in dots per inch (default 110)
#   --pages SPEC 1-based page selection, e.g. 2 or 2-4 (default: all pages)
#   --docx       render the DOCX export via LibreOffice instead of browser print
set -euo pipefail

dpi=110
pages=""
mode=browser
while [[ $# -gt 0 ]]; do
  case "$1" in
    --dpi) dpi="${2:?--dpi needs a number}"; shift 2 ;;
    --pages) pages="${2:?--pages needs a page or range like 2-4}"; shift 2 ;;
    --docx) mode=docx; shift ;;
    -h|--help) sed -n '2,24p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    --) shift; break ;;
    -*) echo "page-images: unknown option '$1'" >&2; exit 2 ;;
    *) break ;;
  esac
done
if [[ $# -ne 2 ]]; then
  echo "usage: scripts/page-images.sh [--dpi N] [--pages SPEC] [--docx] INPUT.angst OUTDIR" >&2
  exit 2
fi
if ! [[ "$dpi" =~ ^[0-9]+$ ]] || [[ "$dpi" -lt 1 ]]; then
  echo "page-images: --dpi must be a positive integer" >&2
  exit 2
fi
if [[ -n "$pages" ]] && ! [[ "$pages" =~ ^[0-9]+(-[0-9]+)?$ ]]; then
  echo "page-images: --pages must be a page number or range like 2-4" >&2
  exit 2
fi

# Resolve paths against the caller's working directory, not the repo root.
caller_pwd="$PWD"
input_arg="$1"
outdir_arg="$2"
if [[ "$input_arg" = /* ]]; then input="$input_arg"; else input="$caller_pwd/$input_arg"; fi
if [[ "$outdir_arg" = /* ]]; then outdir="$outdir_arg"; else outdir="$caller_pwd/$outdir_arg"; fi
if [[ ! -f "$input" ]]; then
  echo "page-images: cannot read $input_arg" >&2
  exit 1
fi
input="$(cd "$(dirname "$input")" && pwd)/$(basename "$input")"
if [[ -d "$outdir" ]]; then
  outdir="$(cd "$outdir" && pwd)"
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${ANGSTROM_BIN:-$repo_root/target/release/angstrom}"
if [[ ! -x "$BIN" ]]; then
  echo "page-images: $BIN not found; build it with 'cargo build --release' or set ANGSTROM_BIN" >&2
  exit 1
fi
for tool in pdftoppm pdfinfo python3; do
  if ! command -v "$tool" >/dev/null; then
    echo "page-images: $tool is required" >&2
    exit 1
  fi
done
if [[ "$mode" == docx ]]; then
  SOFFICE="${SOFFICE:-soffice}"
  if ! command -v "$SOFFICE" >/dev/null; then
    echo "page-images: --docx needs LibreOffice (soffice)" >&2
    exit 1
  fi
else
  CHROMIUM="${CHROMIUM:-/bin/chromium}"
  if [[ ! -x "$CHROMIUM" ]] && ! command -v "$CHROMIUM" >/dev/null; then
    echo "page-images: Chromium is required (set CHROMIUM or install chromium)" >&2
    exit 1
  fi
fi

RENDER_TIMEOUT="${RENDER_TIMEOUT:-90}"
work="$(mktemp -d "${TMPDIR:-/tmp}/angstrom-pages.XXXXXX")"
server=''
cleanup() {
  if [[ -n "$server" ]]; then kill "$server" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT

# Keep renderer logs when a render fails so the caller can see why.
fail() {
  local message="$1"
  mkdir -p "$outdir" 2>/dev/null || true
  if [[ -d "$outdir" ]]; then
    {
      echo "page-images failure: $message"
      for log in "$work"/*.log; do
        [[ -f "$log" ]] || continue
        echo "--- $(basename "$log") ---"
        tail -n 80 "$log"
      done
    } >"$outdir/render-failure.log" 2>/dev/null || true
  fi
  echo "page-images: $message" >&2
  if [[ -f "$outdir/render-failure.log" ]]; then
    echo "page-images: failure log kept at $outdir/render-failure.log" >&2
  fi
  exit 1
}

pdf="$work/print.pdf"
extra_files=()

if [[ "$mode" == docx ]]; then
  renderer="libreoffice"
  renderer_version="$("$SOFFICE" --version 2>/dev/null | head -n 1 || true)"
  if ! timeout --kill-after=5 "$RENDER_TIMEOUT" "$BIN" export-docx "$input" "$work/export.docx" \
      >"$work/angstrom.log" 2>&1; then
    fail "angstrom export-docx failed"
  fi
  if ! timeout --kill-after=5 "$RENDER_TIMEOUT" "$SOFFICE" \
      "-env:UserInstallation=file://$work/lo-profile" --headless \
      --convert-to pdf --outdir "$work" "$work/export.docx" >"$work/soffice.log" 2>&1; then
    fail "LibreOffice conversion failed or timed out after ${RENDER_TIMEOUT}s"
  fi
  if [[ ! -s "$work/export.pdf" ]]; then
    fail "LibreOffice did not produce a PDF"
  fi
  mv "$work/export.pdf" "$pdf"
  extra_files=(export.docx)
else
  renderer="chromium"
  renderer_version="$("$CHROMIUM" --version 2>/dev/null | head -n 1 || true)"
  # Serve a copy so the input is never written back by the server.
  served="$work/served.angst"
  cp "$input" "$served"
  port="${ANGSTROM_TEST_PORT:-$(( 32000 + RANDOM % 1000 ))}"
  "$BIN" serve --host 127.0.0.1 --port "$port" --no-open --file "$served" >"$work/serve.log" 2>&1 &
  server=$!
  url="http://127.0.0.1:$port"
  ready=0
  for ((attempt = 0; attempt < 80; attempt++)); do
    if ! kill -0 "$server" 2>/dev/null; then
      fail "angstrom serve exited before it was ready"
    fi
    if curl -fsS "$url/api/doc" >/dev/null 2>&1; then ready=1; break; fi
    sleep 0.1
  done
  if [[ "$ready" != 1 ]]; then
    fail "angstrom serve did not become ready"
  fi
  # --virtual-time-budget lets fonts and layout settle before printing.
  print_with() {
    local headless="$1"
    timeout --kill-after=5 "$RENDER_TIMEOUT" "$CHROMIUM" "$headless" --no-sandbox --disable-gpu \
      --no-pdf-header-footer --virtual-time-budget=4000 --print-to-pdf="$pdf" "$url" \
      >"$work/chromium.log" 2>&1
  }
  rc=0
  print_with --headless=new || rc=$?
  if [[ "$rc" == 124 || "$rc" == 137 ]]; then
    fail "Chromium timed out after ${RENDER_TIMEOUT}s"
  fi
  if [[ "$rc" != 0 || ! -s "$pdf" ]]; then
    rc=0
    print_with --headless || rc=$?
    if [[ "$rc" == 124 || "$rc" == 137 ]]; then
      fail "Chromium timed out after ${RENDER_TIMEOUT}s"
    fi
  fi
  kill "$server" 2>/dev/null || true
  wait "$server" 2>/dev/null || true
  server=''
  if [[ "$rc" != 0 || ! -s "$pdf" ]]; then
    fail "Chromium did not produce a PDF (set CHROMIUM to a working binary)"
  fi
fi

total="$(pdfinfo "$pdf" | awk '/^Pages:/ {print $2}')"
if ! [[ "$total" =~ ^[0-9]+$ ]] || [[ "$total" -lt 1 ]]; then
  fail "could not read the page count from the rendered PDF"
fi
if [[ -n "$pages" ]]; then
  first="${pages%%-*}"
  last="${pages##*-}"
  if [[ "$first" -lt 1 || "$last" -lt "$first" ]]; then
    fail "--pages '$pages' is not a valid 1-based range"
  fi
  if [[ "$last" -gt "$total" ]]; then
    fail "requested page $last but the document renders to $total page(s)"
  fi
else
  first=1
  last="$total"
fi

args=(-png -r "$dpi")
if [[ -n "$pages" ]]; then
  args+=(-f "$first" -l "$last")
fi
if ! pdftoppm "${args[@]}" "$pdf" "$work/page" >"$work/pdftoppm.log" 2>&1; then
  fail "pdftoppm could not rasterise the PDF"
fi

# Poppler zero-pads page numbers to the width of the total page count
# (page-01.png for an 11-page document, page-001.png for 100+). Parse each
# numeric suffix in base 10 inside the staging directory, reject missing or
# duplicate pages, and rename to canonical page-N.png before publishing.
canonical="$(python3 - "$work" "$first" "$last" 2>"$work/pdftoppm.log" <<'PY'
import os, re, sys
work, first, last = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
found = {}
for name in sorted(os.listdir(work)):
    match = re.fullmatch(r"page-0*([0-9]+)\.png", name)
    if not match:
        continue
    number = int(match.group(1))
    if number in found:
        sys.exit(f"duplicate rendered page number {number} ({found[number]} and {name})")
    found[number] = name
expected = list(range(first, last + 1))
missing = [n for n in expected if n not in found]
extra = [n for n in sorted(found) if n not in expected]
if missing:
    sys.exit("missing rendered page(s): " + ", ".join(map(str, missing)))
if extra:
    sys.exit("unexpected rendered page(s): " + ", ".join(map(str, extra)))
for number in expected:
    os.replace(os.path.join(work, found[number]), os.path.join(work, f"page-{number}.png"))
print("\n".join(f"page-{number}.png" for number in expected))
PY
)" || fail "page rasterisation produced unexpected page files: $(cat "$work/pdftoppm.log")"
mapfile -t page_files <<<"$canonical"
rendered=()
for ((page = first; page <= last; page++)); do
  rendered+=("$page")
done

input_sha="$(sha256sum "$input" | awk '{print $1}')"
if [[ -z "$renderer_version" ]]; then renderer_version="unknown"; fi
files=(print.pdf "${extra_files[@]}" "${page_files[@]}" manifest.json)
python3 - "$work/manifest.json" "$renderer" "$renderer_version" "$mode" "$input_arg" \
  "$input_sha" "$dpi" "$total" "${rendered[*]}" "${files[*]}" <<'PY'
import json, sys
out, renderer, version, view, input_name, sha, dpi, total, rendered, files = sys.argv[1:]
rendered_pages = [int(n) for n in rendered.split()]
all_files = files.split()
json.dump({
    "tool": "angstrom page-images",
    "renderer": renderer,
    "renderer_version": version,
    "view": view,
    "input": input_name,
    "input_sha256": sha,
    "dpi": int(dpi),
    "pages_total": int(total),
    "pages_rendered": rendered_pages,
    "page_files": {str(page): f"page-{page}.png" for page in rendered_pages},
    "files": all_files,
}, open(out, "w"), indent=2, sort_keys=True)
open(out, "a").write("\n")
PY

# Publish only now: copy the completed generation, then drop stale files that
# the previous manifest listed and this one does not. Unrelated files survive.
mkdir -p "$outdir"
stale=""
if [[ -f "$outdir/manifest.json" ]]; then
  stale="$(python3 - "$outdir/manifest.json" <<'PY' 2>/dev/null || true
import json, sys
try:
    manifest = json.load(open(sys.argv[1]))
    print("\n".join(str(name) for name in manifest.get("files", [])))
except Exception:
    pass
PY
)"
fi
for file in "${files[@]}"; do
  cp "$work/$file" "$outdir/.$file.tmp.$$"
  mv -f "$outdir/.$file.tmp.$$" "$outdir/$file"
done
while IFS= read -r old; do
  [[ -n "$old" ]] || continue
  case "$old" in
    */*|.*|"") continue ;;
  esac
  keep=0
  for file in "${files[@]}"; do
    if [[ "$old" == "$file" ]]; then keep=1; break; fi
  done
  if [[ "$keep" == 0 ]]; then rm -f "$outdir/$old"; fi
done <<<"$stale"
rm -f "$outdir/render-failure.log"

for file in "${page_files[@]}"; do
  echo "$outdir/$file"
done
echo "page-images: $total page(s), rendered ${first}-${last} ($mode view, ${dpi} dpi) in $outdir" >&2
