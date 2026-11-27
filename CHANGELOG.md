# Changelog

All notable changes to bot_killer are listed here. Versions follow [Semantic Versioning](https://semver.org).

## [1.0.1] - 2026-11-27

### Added
- Hugging Face token setting in Options. `HF_TOKEN`, `HUGGING_FACE_HUB_TOKEN` and the
  `huggingface-cli login` token are also picked up. Needed for gated models.
- Detail pages warn when a Hugging Face model is gated.
- The Downloads page shows the full error for the selected failed download.
- Pasting into option fields (bracketed paste).
- `--version`, `--help`, `--licenses` and `--hf-download` command-line flags.
- License files, third-party notices and copyright metadata in every package.

### Changed
- Download errors name the server that refused the request and include its reason and a hint.
- TLS uses the operating system's certificate store, so corporate proxies with their own CA work.
- The token survives redirects within huggingface.co, but is never sent to the download CDN.
- File names in Hugging Face download URLs are percent-encoded.
- The config file is saved with owner-only permissions on Linux and macOS.
- More model folders on Windows (GPT4All, Jan).

### Fixed
- `--list` no longer panics when its output is piped into `head` or similar.

## [1.0.0] - 2026-11-17

First release: local model grid with software logos and format badges, GGUF spec pages, color themes
(Crimson default), optional Hugging Face / Ollama browsing and downloads, and a multi-download manager.
