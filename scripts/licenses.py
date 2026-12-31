"""Collects the licences of everything that the programs contain besides our own code."""

import os
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent
BUILDS = (
    ("perihelion", "x86_64-unknown-linux-gnu", "--features=browser"),
    ("perihelion", "x86_64-pc-windows-gnu", "--features=browser"),
    ("perihelion-web", "wasm32-unknown-unknown"),
)

NOTICE = re.compile(r"licen[sc]e|copying|copyright|notice|^(ofl|ufl)\b", re.IGNORECASE)
CODE = {".rs", ".toml", ".html"}

# Unpacks the game in browsers. Its licence is the comment at its start.
UNPACKER = ROOT / "crates/app/src/fzstd.js"

# Debian's compiler for Windows comes with this.
MINGW = Path("/usr/share/doc/mingw-w64-common/copyright")

HEAD = """\
Perihelion contains the following libraries. This covers the programs for Linux and Windows, and the game for browsers in them.
Below the list are the texts of their licences, each with the libraries that it came with.
"""


class Crate(NamedTuple):
    """A library that a program contains."""

    name: str
    version: str
    license: str
    repository: str


def run(*command: str) -> str:
    """Runs a command, and returns what it printed."""
    return subprocess.run(command, check=True, stdout=subprocess.PIPE, text=True, cwd=ROOT).stdout


def rust_documents() -> Path:
    """Where the toolchain keeps its notices."""
    return Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust"


def crates() -> list[Crate]:
    """The crates in any of the programs, without our own and those that only help to build."""
    found = set()
    for package, target, *options in BUILDS:
        tree = run(
            "cargo", "tree", "--locked", "--edges=normal", "--prefix=none", "--no-dedupe",
            "--format={p}|{l}|{r}", f"--package={package}", f"--target={target}", *options,
        )
        for line in filter(None, tree.splitlines()):
            identity, terms, repository = line.split("|")
            name, version = identity.split()[:2]
            if not name.startswith("perihelion"):
                found.add(Crate(name, version.removeprefix("v"), terms, repository))
    return sorted(found)


def notices(crate: Crate, apache: str) -> list[str]:
    """The texts in a crate. A few have none, and are used under the Apache License."""
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    source = next(home.glob(f"registry/src/*/{crate.name}-{crate.version}"))
    files = sorted(
        path
        for path in source.rglob("*")
        if path.is_file() and NOTICE.search(path.name) and path.suffix not in CODE
    )
    if files:
        return [path.read_text(errors="replace") for path in files]

    if "Apache-2.0" not in crate.license:
        sys.exit(f"{crate.name} has no licence file, and its licence is {crate.license}")
    return [apache]


def crate_licenses() -> str:
    """Lists the crates, and then every different text once."""
    apache = (rust_documents() / "licenses/Apache-2.0.txt").read_text()
    used = crates()

    texts: dict[str, str] = {}
    users = defaultdict(list)
    for crate in used:
        for text in notices(crate, apache):
            key = " ".join(text.split())
            texts.setdefault(key, text.strip())
            if crate not in users[key]:
                users[key].append(crate)

    parts = [HEAD, *(f"{name} {version}: {terms}, {url}" for name, version, terms, url in used)]
    for key, text in texts.items():
        names = ", ".join(f"{crate.name} {crate.version}" for crate in users[key])
        parts += ["", "=" * 80, names, "=" * 80, "", text]
    return "\n".join(parts) + "\n"


def license_files(for_windows: bool) -> list[tuple[str, bytes]]:
    """The names and contents of the files for an archive."""
    unpacker = UNPACKER.read_text().removeprefix("/*!").partition("*/")[0].strip() + "\n"
    files = [
        ("licenses/fzstd.txt", unpacker.encode()),
        ("licenses/crates.txt", crate_licenses().encode()),
        ("licenses/rust-library.html", (rust_documents() / "COPYRIGHT-library.html").read_bytes()),
    ]
    if for_windows:
        files.append(("licenses/mingw-w64.txt", MINGW.read_bytes()))
    return files
