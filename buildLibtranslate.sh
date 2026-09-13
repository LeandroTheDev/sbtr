#!/usr/bin/env bash
# Builds a self-contained, portable LibreTranslate distribution to bundle
# alongside sbtr releases. The result needs no system Python, pip, or Docker
# to run — it's a frozen executable with the Python runtime and all native
# dependencies (ctranslate2, onnxruntime, ...) embedded.
#
# Usage:
#   ./buildLibtranslate.sh [--langs en,pt] [--no-zip]
#
#   --langs   Comma-separated language codes to pre-download models for, so
#             the shipped build works fully offline out of the box for that
#             pair. Empty by default — sbtr downloads whatever language
#             pair it needs on first use instead (requires internet then),
#             which is what keeps the release archive small. Pass e.g.
#             --langs en,pt to bundle a pair up front and skip that
#             first-run download for it.
#   --no-zip  Skip zipping dist/libretranslate into a release archive.
#
# Requires: the src-libtranslate submodule (git submodule update --init) and
# Python 3.13 — ctranslate2's native wheels don't support 3.14+ yet, so a
# newer system Python won't work here even though it may be your default.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

LANGS=""
DO_ZIP=1

while [[ $# -gt 0 ]]; do
  case "$1" in
    --langs)
      LANGS="$2"
      shift 2
      ;;
    --no-zip)
      DO_ZIP=0
      shift
      ;;
    -h|--help)
      echo "Usage: $0 [--langs en,pt] [--no-zip]"
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

SUBMODULE_DIR="$SCRIPT_DIR/src-libtranslate"
BUILD_DIR="$SCRIPT_DIR/.build/libretranslate"
VENV_DIR="$BUILD_DIR/venv"
DIST_DIR="$SCRIPT_DIR/dist/libretranslate"
ENTRY_POINT="$SCRIPT_DIR/packaging/libretranslate/portable_main.py"

if [[ ! -f "$SUBMODULE_DIR/pyproject.toml" ]]; then
  echo "src-libtranslate submodule not initialized, running git submodule update --init..."
  git submodule update --init --recursive
fi

# ctranslate2 (LibreTranslate's translation engine) currently ships wheels
# only up to Python 3.13. Building with a newer interpreter silently
# produces a broken build (no models load at runtime).
find_python_313() {
  if command -v py >/dev/null 2>&1 && py -3.13 -c "" >/dev/null 2>&1; then
    echo "py -3.13"
    return
  fi
  if command -v python3.13 >/dev/null 2>&1; then
    echo "python3.13"
    return
  fi
  echo ""
}

PYTHON_CMD="$(find_python_313)"
USE_UV_VENV=0

if [[ -z "$PYTHON_CMD" ]]; then
  if command -v py >/dev/null 2>&1; then
    # Windows Python launcher.
    echo "Python 3.13 not found, installing via the Python launcher..."
    py install 3.13
    PYTHON_CMD="py -3.13"
  elif command -v uv >/dev/null 2>&1; then
    # uv (https://docs.astral.sh/uv/) fetches a standalone Python build with
    # no system install/root needed — the closest Linux/macOS equivalent of
    # the Windows launcher above. Most distros' default python3 is already
    # too new for ctranslate2 (the same problem as this machine's system
    # Python), so this is the path non-Windows builds are expected to take.
    echo "Python 3.13 not found, fetching it via uv..."
    uv python install 3.13
    USE_UV_VENV=1
  else
    echo "Error: Python 3.13 is required (ctranslate2 does not yet support newer versions)." >&2
    echo "Install it as 'python3.13' (e.g. via pyenv, or a deadsnakes-style package)," >&2
    echo "or install uv (https://docs.astral.sh/uv/) and re-run — it can fetch Python 3.13 on its own." >&2
    exit 1
  fi
fi

mkdir -p "$BUILD_DIR"

if [[ ! -d "$VENV_DIR" ]]; then
  echo "Creating build venv (Python 3.13)..."
  if [[ "$USE_UV_VENV" -eq 1 ]]; then
    uv venv --python 3.13 --seed "$VENV_DIR"
  else
    $PYTHON_CMD -m venv "$VENV_DIR"
  fi
fi

if [[ -f "$VENV_DIR/Scripts/python.exe" ]]; then
  VENV_PY="$VENV_DIR/Scripts/python.exe"
  VENV_PYINSTALLER="$VENV_DIR/Scripts/pyinstaller.exe"
  DATA_SEP=";"
  EXE_NAME="libretranslate.exe"
else
  VENV_PY="$VENV_DIR/bin/python"
  VENV_PYINSTALLER="$VENV_DIR/bin/pyinstaller"
  DATA_SEP=":"
  EXE_NAME="libretranslate"
fi

echo "Installing LibreTranslate (from src-libtranslate submodule) + PyInstaller..."
"$VENV_PY" -m pip install --upgrade pip >/dev/null
"$VENV_PY" -m pip install "$SUBMODULE_DIR"
"$VENV_PY" -m pip install pyinstaller

rm -rf "$SCRIPT_DIR/dist" "$BUILD_DIR/work" "$BUILD_DIR/specs"

# Git Bash/MSYS auto-converts POSIX-looking absolute paths in argv when
# calling a native Windows exe, but it mangles compound "src;dst" values
# (e.g. --add-data) into garbage like C:\c\Users\.... Pre-convert the source
# side to a native Windows path ourselves so MSYS has nothing left to touch.
winpath() {
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -w "$1"
  else
    echo "$1"
  fi
}

TEMPLATES_SRC="$(winpath "$SUBMODULE_DIR/libretranslate/templates")"
STATIC_SRC="$(winpath "$SUBMODULE_DIR/libretranslate/static")"
LOCALES_SRC="$(winpath "$SUBMODULE_DIR/libretranslate/locales")"

echo "Running PyInstaller..."
"$VENV_PYINSTALLER" "$ENTRY_POINT" \
  --name libretranslate \
  --onedir \
  --noconfirm \
  --distpath "$SCRIPT_DIR/dist" \
  --workpath "$BUILD_DIR/work" \
  --specpath "$BUILD_DIR/specs" \
  --collect-all ctranslate2 \
  --collect-all onnxruntime \
  --collect-all argostranslate \
  --collect-all argostranslatefiles \
  --collect-all flask_babel \
  --collect-all flask_swagger_ui \
  --collect-all flask_swagger \
  --collect-all flask_limiter \
  --collect-all minisbd \
  --collect-all sentencepiece \
  --collect-all lexilang \
  --collect-all langdetect \
  --add-data "${TEMPLATES_SRC}${DATA_SEP}libretranslate/templates" \
  --add-data "${STATIC_SRC}${DATA_SEP}libretranslate/static" \
  --add-data "${LOCALES_SRC}${DATA_SEP}libretranslate/locales"

cp "$SUBMODULE_DIR/LICENSE" "$DIST_DIR/LICENSE.txt"

if [[ -n "$LANGS" ]]; then
  echo "Pre-downloading language models: $LANGS"
  PACKAGES_DIR="$DIST_DIR/packages"
  mkdir -p "$PACKAGES_DIR"

  ARGOS_PACKAGES_DIR="$PACKAGES_DIR" PYTHONUTF8=1 PYTHONIOENCODING=utf-8 \
    "$DIST_DIR/$EXE_NAME" --host 127.0.0.1 --port 5057 --load-only "$LANGS" --update-models &
  BOOT_PID=$!

  deadline=$((SECONDS + 600))
  until curl -s -o /dev/null -w "%{http_code}" http://127.0.0.1:5057/languages 2>/dev/null | grep -q 200; do
    if [[ $SECONDS -ge $deadline ]]; then
      echo "Timed out waiting for model download." >&2
      kill "$BOOT_PID" 2>/dev/null || true
      exit 1
    fi
    sleep 3
  done

  kill "$BOOT_PID" 2>/dev/null || true
  wait "$BOOT_PID" 2>/dev/null || true
fi

if [[ "$DO_ZIP" -eq 1 ]]; then
  ZIP_PATH="$SCRIPT_DIR/dist/libretranslate-portable.zip"
  echo "Zipping to $ZIP_PATH"
  rm -f "$ZIP_PATH"
  (cd "$SCRIPT_DIR/dist" && "$VENV_PY" -c "import shutil; shutil.make_archive('libretranslate-portable', 'zip', 'libretranslate')")
fi

echo "Done. Portable build is in $DIST_DIR"
