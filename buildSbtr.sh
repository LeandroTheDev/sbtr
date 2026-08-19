#!/usr/bin/env bash
# Builds the sbtr release binary and assembles it together with the
# portable LibreTranslate server (see buildLibtranslate.sh) into a
# ready-to-ship folder/zip. This is the actual release artifact: sbtr looks
# for LibreTranslate in a `libretranslate/` folder next to its own
# executable by default (see src/local_translate_server.rs), so the two
# have to be shipped side by side.
#
# Usage:
#   ./buildSbtr.sh [--langs en,pt] [--rebuild-libretranslate] [--rebuild-mkvtoolnix] [--no-zip]
#
#   --langs                    Forwarded to buildLibtranslate.sh: which
#                               language pairs to pre-download into the
#                               bundle. Only used when the portable
#                               LibreTranslate build actually (re)runs.
#   --rebuild-libretranslate    Force-rebuild the portable LibreTranslate
#                               server even if dist/libretranslate already
#                               exists. Without this flag an existing build
#                               is reused as-is, since rebuilding it takes
#                               several minutes and is only needed after
#                               changing --langs or updating the
#                               src-libtranslate submodule.
#   --rebuild-mkvtoolnix        Force re-download of the portable MKVToolNix
#                               build even if dist/mkvtoolnix already exists.
#   --no-zip                    Skip zipping the final release folder.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

LANGS="en,pt"
DO_ZIP=1
REBUILD_LIBRETRANSLATE=0
REBUILD_MKVTOOLNIX=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --langs)
      LANGS="$2"
      shift 2
      ;;
    --rebuild-libretranslate)
      REBUILD_LIBRETRANSLATE=1
      shift
      ;;
    --rebuild-mkvtoolnix)
      REBUILD_MKVTOOLNIX=1
      shift
      ;;
    --no-zip)
      DO_ZIP=0
      shift
      ;;
    -h|--help)
      echo "Usage: $0 [--langs en,pt] [--rebuild-libretranslate] [--rebuild-mkvtoolnix] [--no-zip]"
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

LIBRETRANSLATE_DIST="$SCRIPT_DIR/dist/libretranslate"
MKVTOOLNIX_DIST="$SCRIPT_DIR/dist/mkvtoolnix"
RELEASE_DIR="$SCRIPT_DIR/release/sbtr"

if [[ "$REBUILD_LIBRETRANSLATE" -eq 1 || ! -d "$LIBRETRANSLATE_DIST" ]]; then
  echo "Building portable LibreTranslate server..."
  "$SCRIPT_DIR/buildLibtranslate.sh" --langs "$LANGS" --no-zip
else
  echo "Reusing existing portable LibreTranslate build at $LIBRETRANSLATE_DIST"
  echo "(pass --rebuild-libretranslate to force a fresh build)."
fi

if [[ "$REBUILD_MKVTOOLNIX" -eq 1 ]]; then
  "$SCRIPT_DIR/buildMkvtoolnix.sh" --force
else
  "$SCRIPT_DIR/buildMkvtoolnix.sh"
fi

echo "Building sbtr (release)..."
cargo build --release

if [[ -f "$SCRIPT_DIR/target/release/sbtr.exe" ]]; then
  SBTR_BIN="$SCRIPT_DIR/target/release/sbtr.exe"
elif [[ -f "$SCRIPT_DIR/target/release/sbtr" ]]; then
  SBTR_BIN="$SCRIPT_DIR/target/release/sbtr"
else
  echo "Error: cargo build did not produce a release binary under target/release/." >&2
  exit 1
fi

echo "Assembling release bundle..."
rm -rf "$RELEASE_DIR"
mkdir -p "$RELEASE_DIR"
cp "$SBTR_BIN" "$RELEASE_DIR/"
cp -r "$LIBRETRANSLATE_DIST" "$RELEASE_DIR/libretranslate"
if [[ -d "$MKVTOOLNIX_DIST" ]]; then
  cp -r "$MKVTOOLNIX_DIST" "$RELEASE_DIR/mkvtoolnix"
else
  echo "No bundled MKVToolNix build (expected outside Windows) — the release"
  echo "will rely on mkvmerge/mkvextract being installed via the package manager."
fi
cp "$SCRIPT_DIR/README.md" "$RELEASE_DIR/" 2>/dev/null || true
cp "$SCRIPT_DIR/LICENSE.md" "$RELEASE_DIR/" 2>/dev/null || true
cp "$SCRIPT_DIR/THIRD-PARTY-LICENSES.md" "$RELEASE_DIR/" 2>/dev/null || true

if [[ "$DO_ZIP" -eq 1 ]]; then
  find_python() {
    for candidate in "py" "python3" "python"; do
      if command -v "$candidate" >/dev/null 2>&1; then
        echo "$candidate"
        return
      fi
    done
    echo ""
  }

  PYTHON_CMD="$(find_python)"
  if [[ -z "$PYTHON_CMD" ]]; then
    echo "Warning: no Python interpreter found, skipping zip step." >&2
  else
    ZIP_PATH="$SCRIPT_DIR/release/sbtr-release.zip"
    echo "Zipping to $ZIP_PATH"
    rm -f "$ZIP_PATH"
    (cd "$SCRIPT_DIR/release" && "$PYTHON_CMD" -c "import shutil; shutil.make_archive('sbtr-release', 'zip', 'sbtr')")
  fi
fi

echo "Done. Release bundle is in $RELEASE_DIR"
