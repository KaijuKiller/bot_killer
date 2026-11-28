# bot_killer

[![CI](https://github.com/KaijuKiller/bot_killer/actions/workflows/ci.yml/badge.svg)](https://github.com/KaijuKiller/bot_killer/actions/workflows/ci.yml)

A terminal browser for the LLMs installed on your machine, built with Rust and [ratatui](https://ratatui.rs).

It finds models from Ollama, LM Studio, the Hugging Face cache, GPT4All, Jan, llama.cpp and loose files, shows them
in a grid with each one's format (GGUF, GGML, OLLAMA, SAFETENSORS), and opens a detail page with specs read straight
from the model file. Optionally, it can browse and download models from Hugging Face and the Ollama library.

![bot_killer model grid, Crimson theme](docs/screenshots/main.png)

| Model details | Options |
|---|---|
| ![Model detail page with specs read from the GGUF header](docs/screenshots/detail.png) | ![Options menu](docs/screenshots/options.png) |

## Install

Download a package for your system from the [Releases](https://github.com/KaijuKiller/bot_killer/releases) page.
Linux builds are static, with no runtime dependencies.

| System | Installable | Portable |
|---|---|---|
| Arch Linux | `sudo pacman -U bot_killer-<ver>-1-x86_64.pkg.tar.zst` | `…-linux-x86_64-portable.tar.gz` |
| Debian / Ubuntu / Mint | `sudo apt install ./bot-killer_<ver>_amd64.deb` | `…-linux-x86_64-portable.tar.gz` |
| Other Linux | `./install.sh` from the portable archive (`--system` for all users) | run `./bot_killer` |
| Windows 10/11 | `bot_killer-<ver>-windows-x86_64-setup.zip` (unzip, run the installer) | `…-windows-x86_64-portable.zip` |
| macOS | build from source (below); no prebuilt package yet | |

Verify downloads against `SHA256SUMS.txt`. The Windows installer is not code-signed, so SmartScreen will warn:
choose "More info", then "Run anyway".

### Build from source

Requires Rust 1.88 or newer.

```bash
cargo install --locked --path .
```

```bash
cargo run --release              # interactive UI
cargo run --release -- --list    # plain listing of detected models
```

`packaging/build.sh` produces every release package (Linux and Windows) from a Linux host. The script's header
lists the tools it needs.

## What it finds

| Software | Where it looks | Formats |
|---|---|---|
| Ollama | `$OLLAMA_MODELS`, `~/.ollama/models`, `/usr/share/ollama/.ollama/models`, `/var/lib/ollama/.ollama/models` | OLLAMA (manifests, GGUF blobs) |
| LM Studio | `~/.lmstudio/models`, `~/.cache/lm-studio/models` | GGUF |
| Hugging Face | `$HF_HOME/hub` or `~/.cache/huggingface/hub` | GGUF, SAFETENSORS |
| GPT4All | `~/.local/share/nomic.ai/GPT4All` and the Windows / macOS equivalents | GGUF |
| Jan | `~/jan/models`, the Jan app data folder | GGUF |
| llama.cpp | `~/llama.cpp/models`, `~/.cache/llama.cpp` | GGUF, legacy GGML |
| bot_killer | the GGUF install path (default `~/Downloads/models`) | GGUF |
| Local file | `~/models`, `~/Downloads`, extra dirs from config | GGUF, GGML, SAFETENSORS |

Format is detected from the file's magic bytes, not just its extension. Specs (architecture, parameter count,
quantization, context length, layers, heads, tokenizer, license and more) are read from the GGUF header.

## Keys

| Screen | Keys |
|---|---|
| Model grid | arrows/hjkl move · Enter details · `a` add (when enabled) · `d` downloads · `o` options · `r` rescan · `q` quit · ↑ from the top row focuses the buttons |
| Get models | ↑ from top row → nav menu (←→ pick, Enter cycle) · `p` repository · `s` sort · `g` age · `m` min downloads · `/` search · `r` refresh |
| Remote details | ↑↓ choose file / tag · Enter download |
| Downloads | ↑↓ select · `x` cancel · `c` clear finished |
| Options | ↑↓ select · Enter / ←→ change |

The mouse works too: click a button, click a card to select it, double-click to open it.

## Options

Saved to `config.json` in the OS config folder: `~/.config/bot_killer/` on Linux, `%APPDATA%\bot_killer\` on
Windows, and `~/Library/Application Support/bot_killer/` on macOS.

* **Color theme**: Crimson (default, red on black), Midnight, Matrix, Amber, Mono.
* **Remote pulling**: off by default. Turning it on shows the grey download-arrow button at the top right above
  the grid.
* **GGUF install path**: where Hugging Face downloads go. Defaults to `~/Downloads/models`, which is created on
  startup.
* **Ollama host**: the daemon used for pulls (defaults to `$OLLAMA_HOST` or `http://127.0.0.1:11434`).
* **Hugging Face token**: needed for gated models (Llama, Gemma, …) and gives higher download limits. Create a
  read token at huggingface.co → Settings → Access Tokens, then Enter, paste, Enter. If none is set here,
  `HF_TOKEN`, `HUGGING_FACE_HUB_TOKEN` or the token saved by `huggingface-cli login` is used. The config file is
  saved with owner-only permissions on Linux and macOS.

## Remote sources

* **Hugging Face** uses the public API (`/api/models?filter=gguf`), sorted by downloads, likes, trending, newest or
  recently updated. Opening a repo lists its GGUF files (Q4_K_M first) with sizes. Downloads are resumable
  (`.part` files) and saved under `<install path>/<org>__<repo>/`.
* **Ollama** reads the ollama.com library listing, falling back to a built-in catalog when offline. Typing a
  search adds a "pull this exact name" card. Pulls go through your local Ollama daemon (`/api/pull`), so
  `ollama serve` must be running.

Several downloads can run at once. The Downloads page shows progress, speed and ETA for each, and the model
grid rescans automatically when one finishes.

### Network and privacy

Scanning local models never touches the network. bot_killer only connects out when remote pulling is enabled and
you open the Get models screen or start a download. It then talks to `huggingface.co` (plus the Hugging Face file
CDN it redirects to), `ollama.com` and your own Ollama daemon. Your Hugging Face token is sent only to
`huggingface.co`, never to the CDN or to any other host.

## Troubleshooting Hugging Face downloads

Failed downloads show the full error on the Downloads page (select it), including which server refused it:

* **401/403 from huggingface.co, "gated"**: open the model page on huggingface.co, accept the license (some need
  manual approval), and set a token from the same account.
* **403 from a `*.hf.co` CDN host**: usually a VPN, proxy or firewall in the way; retry without it.
* **429**: rate limited; wait a minute or add a token.

`bot_killer --hf-download <org/repo> <file> <dir>` runs a single download outside the UI and prints the result,
which helps when reporting problems.

## Model licenses

bot_killer is a browser and downloader. Each model you download has its own license (Llama, Gemma, Apache-2.0, MIT
and so on), shown under Specs where the model provides it. Check the model's page and license before use.

## License

bot_killer is licensed under either of

* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
* MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by
you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or
conditions.

The release binaries include third-party components (Rust crates, the Rust standard library, musl on Linux and
the MinGW-w64 runtime on Windows). They are all under permissive licenses, listed with their full texts in
[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt), which ships in every package. Regenerate it with
`python3 packaging/third_party_notices.py THIRD-PARTY-NOTICES.txt` after changing dependencies.

## Trademarks

Ollama, LM Studio, Hugging Face, GPT4All, Jan and llama.cpp are names of their respective owners. They are used
here only to identify where a model comes from. bot_killer is an independent project, not affiliated with or
endorsed by any of them, and the small block-character badges in the UI are original drawings, not their logos.
