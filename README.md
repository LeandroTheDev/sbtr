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
    [--libreTranslatePackagesDir <path>]
    [--libreTranslateLangs <codes>]
    [--subtitleIndex <0-based index>]
    [--subtitleLang <language code, e.g. eng>]
    [--sourceLang <language code, e.g. en>]
    [--targetLang <language code, e.g. pt>]

- `--libreTranslatePath <path>`: use a portable LibreTranslate build from a
  custom location instead of the default `libretranslate/` folder next to
  the sbtr executable.
- `--libreTranslatePackagesDir <path>`: store/read downloaded language
  models at a custom location instead of the default. By default that's
  `%APPDATA%\sbtr\libtranslate_packages` on Windows, or
  `$XDG_DATA_HOME/sbtr/libtranslate_packages` (usually
  `~/.local/share/sbtr/libtranslate_packages`) on Linux/macOS — kept outside
  the LibreTranslate build's own folder so models survive replacing/
  upgrading that build, and can be shared across multiple sbtr installs.
  If the build was made with `buildLibtranslate.sh --langs ...` and already
  has pre-bundled models next to its executable, that folder is used
  instead so the pre-bundle is actually found.
- `--libreTranslateLangs <codes>`: comma-separated language codes to load
  when the local server starts (default `en,pt`); see `--load-only` in
  [LibreTranslate's docs](https://github.com/LibreTranslate/LibreTranslate).
- `--libreTranslateApi <url>`: point at any other LibreTranslate instance
  (self-hosted or remote) instead of the managed local one.
- `--subtitleIndex <index>` / `--subtitleLang <code>`: pick which subtitle
  track to translate when a video has more than one, instead of the
  interactive prompt. `--subtitleIndex` takes precedence if both are given.
- `--sourceLang <code>` / `--targetLang <code>`: the translation language
  pair. If either is omitted, sbtr lists the languages currently loaded and
  asks you to pick interactively — you can also type any other code (e.g.
  `fr`, `zh`) that isn't in that list.

If the chosen source/target language isn't already loaded on the managed
local server, sbtr automatically restarts it with `--update-models` to
download the missing model(s) from LibreTranslate's package index before
translating — this needs internet access and can take a while depending on
model size. This only applies to the local, sbtr-managed server; if you
pointed `--libreTranslateApi` at some other instance, sbtr can't make it
download anything and exits with an error telling you to load that
language on it yourself.

Input must be a video file (currently `.mkv`) containing an embedded subtitle
track — sbtr extracts that track and translates it, it does not accept a
standalone `.srt` file directly.

## Examples
Translate the embedded subtitle of a single video, picking source/target
language interactively (writes `movie.translated.srt` next to it):
```
sbtr movie.mkv
```

Translate English → Portuguese without any prompts:
```
sbtr movie.mkv --sourceLang en --targetLang pt
```

Translate every `.mkv` in a folder, picking the subtitle track whose
language tag is `eng` on each file (avoids the subtitle-track prompt when
track order varies between files):
```
sbtr *.mkv --subtitleLang eng --sourceLang en --targetLang pt
```

Translate all `.mkv` files recursively under the current directory,
always using the 2nd subtitle track (0-based index) of each:
```
sbtr **/*.mkv --subtitleIndex 1 --sourceLang en --targetLang pt
```

Translate to a language not bundled by default (e.g. French) — the model
is downloaded automatically on first use:
```
sbtr movie.mkv --sourceLang en --targetLang fr
```

## Dependencies

### Linux
- [mkvtoolnix-cli](https://archlinux.org/packages/extra/x86_64/mkvtoolnix-cli/)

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