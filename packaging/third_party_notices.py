#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Generate THIRD-PARTY-NOTICES.txt for the bot_killer release binaries.

Lists every crate compiled into the shipped binaries (normal dependencies, no
build-only or proc-macro crates) for the release targets, with the license
texts each crate ships, plus the Rust standard library and the C runtimes that
are linked in statically (musl on Linux, the MinGW-w64 CRT on Windows).

Usage: python3 packaging/third_party_notices.py [OUTPUT]   (default: stdout)
"""
import hashlib
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LIC = ROOT / "packaging" / "licenses"
TARGETS = [
    "x86_64-unknown-linux-musl",
    "x86_64-pc-windows-gnu",
    "x86_64-apple-darwin",
    "aarch64-apple-darwin",
]
LICENSE_FILE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)", re.I)


def run(*args):
    return subprocess.run(args, cwd=ROOT, check=True, capture_output=True, text=True).stdout


def shipped_crates():
    seen = set()
    for t in TARGETS:
        out = run("cargo", "tree", "-q", "--locked", "--target", t, "-e", "normal,no-proc-macro",
                  "--prefix", "none", "--format", "{p}")
        for line in out.splitlines():
            parts = line.split()
            if len(parts) >= 2 and parts[0] != "bot_killer":
                seen.add((parts[0], parts[1].lstrip("v")))
    return seen


def main():
    run("cargo", "fetch", "--locked")  # make sure every crate's source (and license files) is present
    meta = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked"))
    pkgs = {(p["name"], p["version"]): p for p in meta["packages"]}
    crates = sorted(shipped_crates(), key=lambda c: (c[0].lower(), c[1]))
    mit, apache = (LIC / "MIT.txt").read_text(), (LIC / "Apache-2.0.txt").read_text()

    groups = {}  # text hash -> (text, [crate labels])
    rows = []
    for name, ver in crates:
        p = pkgs[(name, ver)]
        d = pathlib.Path(p["manifest_path"]).parent
        texts = [f.read_text(errors="replace").strip() for f in sorted(d.iterdir())
                 if f.is_file() and LICENSE_FILE.match(f.name)]
        if not texts:
            # Crate ships no license file: use the standard texts for its declared license.
            spdx = (p.get("license") or "").replace("/", " OR ")
            authors = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in p.get("authors") or []) or f"the {name} authors"
            if "MIT" in spdx:
                texts.append(f"Copyright (c) {authors}\n\n{mit.strip()}")
            if "Apache-2.0" in spdx:
                texts.append(apache.strip())
            if not texts:
                sys.exit(f"no license text available for {name} {ver} ({spdx}); add one to packaging/licenses")
        label = f"{name} {ver}"
        for t in texts:
            h = hashlib.sha256(t.encode()).hexdigest()
            groups.setdefault(h, (t, []))[1].append(label)
        src = p.get("repository") or f"https://crates.io/crates/{name}/{ver}"
        rows.append((name, ver, p.get("license") or "see text", src))

    w = max(len(f"{n} {v}") for n, v, _, _ in rows) + 2
    out = []
    out.append("bot_killer: third-party notices")
    out.append("=" * 31)
    out.append("")
    out.append("bot_killer is Copyright (c) 2026 kaiju_killer and licensed under MIT OR Apache-2.0")
    out.append("(see LICENSE-MIT and LICENSE-APACHE).")
    out.append("")
    out.append("The bot_killer binaries include the third-party components listed below. Each is")
    out.append("used under the license shown; the full license texts follow. Source code for every")
    out.append("Rust crate is available at the address listed, and on https://crates.io.")
    out.append("")
    out.append("Rust crates")
    out.append("-----------")
    for n, v, lic, src in rows:
        out.append(f"{(n + ' ' + v).ljust(w)}{lic}")
        out.append(f"{' ' * w}{src}")
    out.append("")
    out.append("Other components")
    out.append("----------------")
    out.append("Rust standard library        MIT OR Apache-2.0   https://github.com/rust-lang/rust")
    out.append("musl libc (Linux builds)     MIT                 https://musl.libc.org")
    out.append("MinGW-w64 runtime (Windows)  ZPL-2.1 and others  https://www.mingw-w64.org")
    out.append("GCC runtime library (Windows builds) is used under the GCC Runtime Library Exception,")
    out.append("which places no requirements on the distributed program.")
    out.append("")

    def section(title, body):
        out.append("")
        out.append("=" * 78)
        out.append(title)
        out.append("=" * 78)
        out.append("")
        out.append(body.strip())
        out.append("")

    for text, users in sorted(groups.values(), key=lambda g: g[1][0].lower()):
        section("Used by: " + ", ".join(users), text)
    section("Rust standard library (MIT OR Apache-2.0)\nCopyright (c) The Rust Project Contributors",
            mit + "\n\n" + apache)
    section("musl libc: statically linked into the Linux builds", (LIC / "musl.txt").read_text())
    section("MinGW-w64 runtime: startup code linked into the Windows builds", (LIC / "mingw-w64.txt").read_text())

    text = "\n".join(out).rstrip() + "\n"
    if len(sys.argv) > 1:
        pathlib.Path(sys.argv[1]).write_text(text)
    else:
        sys.stdout.write(text)


if __name__ == "__main__":
    main()
