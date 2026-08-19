# Portable LibreTranslate build (for sbtr)

Produces a self-contained `libretranslate` executable that needs no system
Python, no pip, and no Docker. This is the "local" translation backend
consumed by sbtr: it downloads this build once (as a GitHub release asset),
extracts it, and spawns it as a child process.

LibreTranslate's source lives in this repo as the `src-libtranslate` git
submodule (pinned to upstream https://github.com/LibreTranslate/LibreTranslate).
It is kept pristine/unmodified — everything sbtr-specific (this entry point,
the build script) lives outside of it, in `packaging/` and `buildLibtranslate.sh`
at the repo root, so updating the submodule to a newer upstream commit never
conflicts with local changes.

## Why this exists

LibreTranslate is normally installed via pip/Docker, which is too much
friction for an average sbtr user. PyInstaller freezes the whole Python
runtime + LibreTranslate + its native deps (ctranslate2, onnxruntime) into
one folder that just runs.

## Prerequisites

- The `src-libtranslate` submodule checked out: `git submodule update --init`
- ctranslate2 (LibreTranslate's translation engine) ships wheels only up to
  **Python 3.13** — building with 3.14+ fails at runtime with
  `IndexError: list index out of range` (no models loaded) because the
  native wheel resolution silently falls back to nothing installable.
  `buildLibtranslate.sh` gets 3.13 automatically: via the `py` launcher on
  Windows, or via [uv](https://docs.astral.sh/uv/) (`uv python install 3.13`)
  on Linux/macOS if `python3.13` isn't already on PATH — most distros' default
  `python3` is already too new, the same problem as a stock Windows install.

## Platform status

Only built and tested on Windows so far. The script is written to be
cross-platform (it branches on venv layout to pick `;` vs `:` for
`--add-data` and the `.exe` suffix), and there's nothing in the PyInstaller
invocation itself that's Windows-specific, but the Linux/macOS path
(`--collect-all` correctly picking up ctranslate2/onnxruntime's `.so` files,
the frozen binary actually running, glibc compatibility across distros) has
not been verified end to end. Treat a first Linux build as needing a real
test run, not as a known-working path.

## Build

```
./buildLibtranslate.sh
```

This will:
1. Create a build venv (Python 3.13) under `.build/libretranslate/venv` and
   `pip install` the `src-libtranslate` submodule + `pyinstaller` into it.
2. Run PyInstaller (`--onedir`) with `--collect-all` for every package that
   ships native binaries or non-`.py` data (ctranslate2, onnxruntime,
   argostranslate, flask_babel, flask_swagger_ui, minisbd, sentencepiece,
   lexilang, langdetect) and `--add-data` for LibreTranslate's own
   templates/static/locales, none of which PyInstaller's import-graph
   analysis discovers on its own.
3. If `--langs` was given a non-empty value, boot the frozen exe briefly
   with `--load-only <langs> --update-models` to pre-download those models
   into `dist/libretranslate/packages` so the shipped build works fully
   offline out of the box for that pair. Skipped by default (see below).
4. Zip the result to `dist/libretranslate-portable.zip`, ready to upload as
   a release asset.

Output: `dist/libretranslate/` (a lean build with no models is a few tens of
MB; each pre-bundled language pair via `--langs` adds to that).

By default no language is pre-downloaded — sbtr fetches whatever pair it
needs the first time it's actually used (see "Downloading additional
languages at runtime" below), which keeps the release archive small at the
cost of requiring internet on that first run. Pass e.g. `--langs en,pt` to
bundle a pair up front instead and skip that first-run download for it, or
`--no-zip` to skip producing the archive.

## How portability is achieved

`portable_main.py` is the actual PyInstaller entry point (not
`libretranslate.main` directly). Before importing anything from
LibreTranslate/Argos Translate, it points every data/cache/config directory
at folders next to the executable instead of the user's home directory:

| Env var             | Purpose                                   |
|----------------------|--------------------------------------------|
| `XDG_DATA_HOME`      | Argos Translate's package index cache      |
| `XDG_CACHE_HOME`     | Argos Translate download cache             |
| `XDG_CONFIG_HOME`    | Argos Translate `settings.json`            |
| `ARGOS_PACKAGES_DIR` | Where installed language models live       |

This is what makes the build relocatable/portable (extract anywhere, no
writes outside its own folder) and lets us ship pre-downloaded models by
simply dropping them in `dist/libretranslate/packages/` before zipping.

It also reconfigures stdout/stderr to UTF-8 — the default Windows console
codepage (cp1252) crashes on the `→` character LibreTranslate prints when
listing/updating models.

## Downloading additional languages at runtime (no rebuild needed)

The frozen exe still has LibreTranslate's own model manager built in. Since
`ARGOS_PACKAGES_DIR` already points at `<exe folder>/packages`, requesting
more languages is just a matter of passing extra CLI flags when launching
it — no custom download code needed on the sbtr/Rust side:

```
libretranslate(.exe) --load-only en,pt,es,fr --update-models
```

This hits Argos Translate's public package index and downloads only the
missing pairs into the same `packages/` folder, then proceeds to serve
normally. Requires internet on that first run for each new language; already
downloaded pairs are left alone (no re-download) unless `--force-update-models`
is used. This means sbtr can expose a `--libreTranslateLangs` flag that gets
forwarded as `--load-only` when it starts the managed local instance, without
sbtr needing to know anything about how/where models are stored.

## Known constraints

- Windows-only build as tested; the same approach should work on Linux with
  `--onedir` PyInstaller output (untested here) — the README's Arch Linux
  install path would need its own build.
- Package size scales with number of language pairs bundled ahead of time
  via `--langs`; the default build bundles none.
