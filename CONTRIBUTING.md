# Contributing to bot_killer

Thanks for helping out! Bug reports, ideas and pull requests are all welcome.

## Reporting bugs and requesting features

Use the issue templates. For bugs, include `bot_killer --version`, your OS and terminal, and what you expected to
happen. For download problems, the full error from the Downloads page (or the output of
`bot_killer --hf-download <org/repo> <file> <dir>`) helps a lot. Security problems go through
[SECURITY.md](SECURITY.md), not public issues.

## Development

Requires Rust 1.88 or newer.

```bash
cargo run                    # interactive UI
cargo run -- --list          # plain listing of detected models
```

Before opening a pull request, run the same checks CI does:

```bash
cargo fmt --all
```
```bash
cargo clippy --all-targets -- -D warnings
```
```bash
cargo test
```

### Changing dependencies

Every crate compiled into the binaries must be under a license compatible with distribution, and its notice must
appear in `THIRD-PARTY-NOTICES.txt`. After adding, removing or updating a dependency, regenerate the file and
commit it with your change (CI fails if it is stale):

```bash
python3 packaging/third_party_notices.py THIRD-PARTY-NOTICES.txt
```

Avoid adding copyleft (GPL, LGPL, AGPL) dependencies.

### Packaging

`packaging/build.sh` builds every release package (Linux and Windows) from a Linux host; its header lists the
tools it needs. The "Release builds" workflow in GitHub Actions does the same, plus macOS, and uploads the
results as an artifact.

## License of contributions

bot_killer is licensed under MIT OR Apache-2.0. Unless you explicitly state otherwise, any contribution
intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual
licensed as above, without any additional terms or conditions.
