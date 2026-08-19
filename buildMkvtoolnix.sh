#!/usr/bin/env bash
# Downloads the official portable MKVToolNix build for Windows and stages
# it at dist/mkvtoolnix so it can ship inside the sbtr release bundle,
# removing the "install MKVToolNix yourself" step for Windows users.
#
# sbtr only ever calls mkvmerge/mkvextract, so only those two executables are
# pulled out of the archive (~40MB) instead of the full ~220MB portable
# install (GUI, mkvinfo, mkvpropedit, docs, locales...) — both run standalone
# with no extra DLLs or data files needed, confirmed by testing them in
# isolation.
#
# Usage:
#   ./buildMkvtoolnix.sh [--version 100.0] [--force]
#
# MKVToolNix only publishes Windows portable builds as .7z archives using the
# BCJ2 filter, which pure-Python extractors (py7zr et al.) don't support —
# this requires a real 7-Zip install to extract them.
#
# This is Windows-only on purpose: on Linux, mkvtoolnix-cli is trivially
# available via the system package manager (see README), and sbtr's own
# binary resolution already checks PATH before falling back to a bundled
# copy (src/mkvtoolnix.rs) — so there's nothing useful to bundle there.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) ;;
  *)
    echo "Not on Windows — skipping MKVToolNix bundling (install it via your package manager instead, see README)."
    exit 0
    ;;
esac

VERSION="100.0"
FORCE=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version)
      VERSION="$2"
      shift 2
      ;;
    --force)
      FORCE=1
      shift
      ;;
    -h|--help)
      echo "Usage: $0 [--version 100.0] [--force]"
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

DIST_DIR="$SCRIPT_DIR/dist/mkvtoolnix"
CACHE_DIR="$SCRIPT_DIR/.build/mkvtoolnix"
ARCHIVE_NAME="mkvtoolnix-64-bit-${VERSION}.7z"
ARCHIVE_URL="https://mkvtoolnix.download/windows/releases/${VERSION}/${ARCHIVE_NAME}"
ARCHIVE_PATH="$CACHE_DIR/$ARCHIVE_NAME"

if [[ -f "$DIST_DIR/mkvmerge.exe" && "$FORCE" -eq 0 ]]; then
  echo "MKVToolNix already staged at $DIST_DIR (pass --force to re-download)."
  exit 0
fi

mkdir -p "$CACHE_DIR"

if [[ ! -f "$ARCHIVE_PATH" || "$FORCE" -eq 1 ]]; then
  echo "Downloading MKVToolNix $VERSION..."
  curl -fL -o "$ARCHIVE_PATH" "$ARCHIVE_URL"
fi

find_7z() {
  if command -v 7z >/dev/null 2>&1; then
    echo "7z"
    return
  fi
  if command -v 7za >/dev/null 2>&1; then
    echo "7za"
    return
  fi
  if [[ -f "C:/Program Files/7-Zip/7z.exe" ]]; then
    echo "C:/Program Files/7-Zip/7z.exe"
    return
  fi
  echo ""
}

SEVENZIP_CMD="$(find_7z)"
if [[ -z "$SEVENZIP_CMD" ]]; then
  echo "Error: 7-Zip is required to extract the MKVToolNix .7z archive." >&2
  echo "Install it from https://www.7-zip.org/ and re-run." >&2
  exit 1
fi

echo "Extracting mkvmerge.exe, mkvextract.exe and license to $DIST_DIR..."
rm -rf "$DIST_DIR"
mkdir -p "$DIST_DIR"
# 'e' (not 'x') discards the archive's internal folder structure, so the
# files land directly in $DIST_DIR regardless of how deep they're nested.
# COPYING.txt (GPLv2) is required for redistribution, not just the binaries.
"$SEVENZIP_CMD" e -y -o"$DIST_DIR" "$ARCHIVE_PATH" -r mkvmerge.exe mkvextract.exe COPYING.txt >/dev/null
mv "$DIST_DIR/COPYING.txt" "$DIST_DIR/LICENSE.txt"

if [[ ! -f "$DIST_DIR/mkvmerge.exe" ]]; then
  echo "Error: mkvmerge.exe not found after extraction, archive layout may have changed." >&2
  exit 1
fi

echo "Done. MKVToolNix $VERSION staged at $DIST_DIR"
