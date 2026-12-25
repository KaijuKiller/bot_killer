# bot_killer

[![CI](https://github.com/KaijuKiller/bot_killer/actions/workflows/ci.yml/badge.svg)](https://github.com/KaijuKiller/bot_killer/actions/workflows/ci.yml)

A terminal browser for the LLMs installed on your machine, built with Rust and [ratatui](https://ratatui.rs).

It finds models from Ollama, LM Studio, the Hugging Face cache, GPT4All, Jan, llama.cpp and loose files, shows them
in a grid with each one's format (GGUF, GGML, OLLAMA, SAFETENSORS), and opens a detail page with specs read straight
from the model file. Optionally, it can browse and download models from Hugging Face and the Ollama library.

![bot_killer model grid, Entropy theme](docs/screenshots/main.png)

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
| NixOS / Nix | `nix profile install github:KaijuKiller/bot_killer` (see below) | `nix run github:KaijuKiller/bot_killer` |
| macOS | build from source (below); no prebuilt package yet | |

Verify downloads against `SHA256SUMS.txt`. The Windows installer is not code-signed, so SmartScreen will warn:
choose "More info", then "Run anyway".

### NixOS

The repository is a flake. To add bot_killer to a NixOS configuration:

```nix
{
  inputs.bot_killer.url = "github:KaijuKiller/bot_killer";
  # in your configuration:
  #   environment.systemPackages = [ inputs.bot_killer.packages.${pkgs.stdenv.hostPlatform.system}.default ];
  # or add inputs.bot_killer.overlays.default to nixpkgs.overlays and use pkgs.bot_killer
}
```

The package installs the binary, the desktop entry and the icon. `nix develop` gives a shell with the Rust
toolchain for working on the code.

### Build from source

Requires Rust 1.90 or newer.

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
| Everywhere | `F1` help · `Esc` back · `o` options · `q` quit (not while typing) · `Ctrl+Q` quit |
| Model grid | arrows/hjkl move · Enter details · `/` search · `1`–`9` filter by format · `s` sort · `a` get models (when enabled) · `d` downloads · `r` rescan · `Tab` buttons |
| Model details | ←→ previous / next model · `c` copy path · `x` delete |
| Get models | `1` Hugging Face · `2` Ollama · `s` sort · `g` age · `m` min downloads · `/` search · `r` refresh |
| Remote details | ↑↓ choose file / tag · Enter download |
| Downloads | ↑↓ select · Enter retry · `x` cancel · `c` clear finished |
| Options | ↑↓ select · ←→ / Enter change |

The mouse works too: click a button or tab, click a card to select it, double-click to open it.

## Options

Saved to `config.json` in the OS config folder: `~/.config/bot_killer/` on Linux, `%APPDATA%\bot_killer\` on
Windows, and `~/Library/Application Support/bot_killer/` on macOS.

* **Theme**: System (default), Entropy, Cobalt, Emerald, Amber, Amethyst or Mono. **Bright details** switches
  the chosen theme to its bright variant (stronger accents, thick border on the focused pane). System follows
  the desktop palette in `$XDG_CONFIG_HOME/entropy/palette.toml`, then `/etc/entropy/theme/palette.toml`, and
  falls back to Entropy; it reloads when the file changes or when bot_killer gets `SIGUSR1`. In terminals
  without truecolor, colors are mapped to the 256-color palette.
* **Model and software logos**: Auto shows full-resolution pictures where the terminal supports them (kitty
  graphics in Ghostty and kitty, iTerm2 images, sixel) and half-block pictures elsewhere; Half-blocks forces
  those; Off shows the maker's initials.
* **Fetch model logos from Hugging Face**: on by default, but only used while remote pulling is on.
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
CDN it redirects to), `ollama.com` and your own Ollama daemon. With logo fetching on, it also asks
`huggingface.co` for the avatar of each model's organisation, once; avatars are cached in
`~/.cache/bot_killer/logos/`. Your Hugging Face token is sent only to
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

Model logos are not shipped with bot_killer. They are the organisations' own Hugging Face profile pictures,
downloaded on your machine when logo fetching is on, and shown only to identify who published a model. They
belong to their owners.
