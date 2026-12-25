# Changelog

All notable changes to bot_killer are listed here. Versions follow [Semantic Versioning](https://semver.org).

## [Unreleased]

## [1.1.0] - 2026-12-25

### Added
- New look following the Entropy style guide: square borders, a header box with buttons, numbered filter tabs,
  a status bar and a key-hint footer on every screen. Options, help and confirmations open as popups.
- Six themes (Entropy, Cobalt, Emerald, Amber, Amethyst, Mono), each with a calm and a "bright" variant, plus
  **System**, the new default: it follows the desktop palette in `$XDG_CONFIG_HOME/entropy/palette.toml` or
  `/etc/entropy/theme/palette.toml`, and reloads when that file changes or on `SIGUSR1`. Old theme names in
  existing configs still work. Terminals without truecolor get the nearest 256-color values.
- Full-resolution model logos in terminals that can show pictures (Ghostty, kitty, WezTerm, iTerm2, foot and
  other sixel terminals), with half-block pictures elsewhere. Options → Images: Auto, Half-blocks or Off.
- Each model shows its maker's logo (Alibaba for Qwen, Meta for Llama, Google for Gemma, …), taken from the
  organisation's Hugging Face avatar and cached in `~/.cache/bot_killer/logos/`. Only fetched while remote
  pulling is on; Options → "Fetch model logos" turns it off.
- App icon and an updated desktop entry; every package installs the icon.
- Nix flake: `nix run github:KaijuKiller/bot_killer`, or use `packages.<system>.default` / `overlays.default`
  in a NixOS configuration.
- Delete models from the detail page (`x`, with confirmation): GGUF files, and Ollama models through the
  Ollama daemon.
- Filter tabs (`1`–`9`) and a sort setting (recent, name, size) on the model grid, plus `/` search.
- Copy a model's path with `c` (works over SSH through OSC 52).
- Retry a failed or cancelled download with Enter on the Downloads page; partial files resume.
- `F1` help everywhere; `Ctrl+Q` quits from anywhere; `Esc` goes back and no longer quits.

### Security
- Updated `serde_json` to 1.0.157 (RUSTSEC-2026-0650, RUSTSEC-2026-0649, RUSTSEC-2026-0659). The first is a
  stack overflow when parsing deeply nested JSON, which bot_killer reads from Hugging Face and ollama.com.
- Updated `serde` past a yanked release.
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
- The minimum supported Rust version is now 1.90 (needed by the image libraries).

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
