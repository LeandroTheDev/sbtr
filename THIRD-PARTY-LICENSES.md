# Third-party software bundled with sbtr

This release bundles two unmodified open-source programs as separate
executables, invoked over local HTTP/subprocess calls — sbtr does not link
against their code, and its own license (see `LICENSE.md`) applies only to
sbtr's own source.

## MKVToolNix (`mkvtoolnix/`)

- **License:** GNU General Public License v2.0 — full text in
  `mkvtoolnix/LICENSE.txt`.
- **Source:** https://github.com/mbunkus/mkvtoolnix (also mirrored on
  GitLab). Distributed here unmodified, built from the official portable
  Windows release published at https://mkvtoolnix.download/.
- Only `mkvmerge.exe` and `mkvextract.exe` are included — see
  `buildMkvtoolnix.sh`.

## LibreTranslate (`libretranslate/`)

- **License:** GNU Affero General Public License v3.0 — full text in
  `libretranslate/LICENSE.txt`.
- **Source:** https://github.com/LibreTranslate/LibreTranslate, vendored as
  the `src-libtranslate` git submodule at the commit this release was built
  from. Distributed here unmodified (packaged with PyInstaller — see
  `buildLibtranslate.sh` and `packaging/libretranslate/`).
- LibreTranslate itself bundles further third-party Python packages
  (Flask, Argos Translate, CTranslate2, ONNX Runtime, and others) under
  their own permissive (BSD/MIT/Apache-2.0-style) licenses; see each
  package's own project page for details.
- Runs bound to `127.0.0.1` only, for use by the same local user running
  sbtr — not exposed as a network service to third parties.
