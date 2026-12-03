# Changelog

All notable changes to bot_killer are listed here. Versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

### Security
- Updated `url` to 2.5.9 (RUSTSEC-2026-0592). bot_killer never calls the affected function, so 1.0.1 is not
  exploitable through it.
- Updated ratatui to 0.30, which brings `lru` 0.18 and fixes two soundness advisories (RUSTSEC-2026-0002,
  RUSTSEC-2026-0253) in the layout cache.
- Updated the HTTP client `ureq` to 3.x, which drops the unmaintained `rustls-pemfile` crate.
- Updated `pin-project-lite` past a yanked release.

### Changed
- Dropped the unmaintained `chrono` dependency (RUSTSEC-2026-0543); Hugging Face dates are parsed directly.
- Fewer crates compiled in: ratatui is built with only the features bot_killer uses.
- Certificates are checked with the operating system's own verifier (Windows and macOS certificate stores,
  the system CA bundle on Linux).
- HTTP connections to Hugging Face and ollama.com are reused between requests.
- Pulling from Ollama ignores `HTTPS_PROXY` (the daemon is local) and shows Ollama's own error message
  when it refuses a pull.
- `--hf-download` prints a plain error message and exits with status 1 when the download fails.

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
