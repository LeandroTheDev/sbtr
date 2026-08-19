# Subtitles Translate (SBTR)
Automatically translates the subtitles from videos

## Currently Supported Formats
- mkv

## Usage
program <video_path> 
    [--mkvtoolnixPath <path>] 
    [--libreTranslateApi <url>] 
    [--libreTranslateKey <key>]
    [--libreTranslatePath <path>]
    [--libreTranslateLangs <codes>]

By default sbtr needs no translation server set up at all: if nothing is
already listening at `http://127.0.0.1:5000`, it automatically starts the
portable LibreTranslate build bundled in the release next to the sbtr
executable (a `libretranslate/` folder) and stops it again once the
translation is done. No Python, pip, or Docker involved.

- `--libreTranslatePath <path>`: use a portable LibreTranslate build from a
  custom location instead of the default `libretranslate/` folder next to
  the sbtr executable.
- `--libreTranslateLangs <codes>`: comma-separated language codes to load
  (default `en,pt`). Requesting a pair that isn't bundled yet downloads it
  on first use (requires internet); see `--load-only`/`--update-models` in
  [LibreTranslate's docs](https://github.com/LibreTranslate/LibreTranslate).
- `--libreTranslateApi <url>`: point at any other LibreTranslate instance
  (self-hosted or remote) instead of the managed local one.

## Dependencies

### Windows
- [mkvtoolnix](https://mkvtoolnix.download/downloads.html#windows)
- Nothing else — the release bundle includes a portable LibreTranslate build.

### Arch Linux
- [mkvtoolnix-cli](https://archlinux.org/packages/extra/x86_64/mkvtoolnix-cli/)
- Nothing else — the release bundle includes a portable LibreTranslate build.

### Alternatively
You can skip the bundled local server entirely and use the
``https://libretranslate.com/`` public API with `--libreTranslateApi`; you'll
need an [api key](https://portal.libretranslate.com/) with `--libreTranslateKey`.

# Building
- Install [rust](https://rust-lang.org/tools/install/)
- `cargo build --release`
- `./buildLibtranslate.sh` builds the portable LibreTranslate bundle (see
  `packaging/libretranslate/README.md`) — ship its `dist/libretranslate/`
  output alongside `sbtr.exe` in releases.

FTM License