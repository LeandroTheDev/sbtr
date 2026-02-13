# Subtitles Translate (SBTR)
Automatically translates the subtitles from videos

## Currently Supported Formats
- mkv

## Usage
program <video_path> 
    [--mkvtoolnixPath <path>] 
    [--libreTranslateApi <url>] 
    [--libreTranslateKey <key>]

## Dependencies

### Windows
- [mkvtoolnix](https://mkvtoolnix.download/downloads.html#windows)
- Setup a [LibreTranslate Server](https://docs.libretranslate.com/guides/installation/) in ports 5000, you can change the api using the parameter ``--libreTranslateApi``

### Arch Linux
- [mkvtoolnix-cli](https://archlinux.org/packages/extra/x86_64/mkvtoolnix-cli/)
- Setup a [LibreTranslate Server](https://docs.libretranslate.com/guides/installation/) in ports 5000, you can change the api using the parameter ``--libreTranslateApi``

### Alternatively
You don't need to setup a [LibreTranslate Server](https://docs.libretranslate.com/guides/installation/) if you use ``https://libretranslate.com/`` official api but you will need a [api key](https://portal.libretranslate.com/) with the parameter ``--libreTranslateKey``

# Building
- Install [rust](https://rust-lang.org/tools/install/)
- cargo builder --release

FTM License