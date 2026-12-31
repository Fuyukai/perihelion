#!/usr/bin/env python3
"""Packs the programs that scripts/build.sh made, and publishes them.

Usage: scripts/release.py check|package|publish

`check` fails if the tag that CI runs for is not the version in Cargo.toml.
`package` tests both programs, and writes the archives to dist/.
`publish` makes a release of dist/ on Forgejo, for a tag.

CI sets FORGEJO_REF, FORGEJO_SERVER_URL, FORGEJO_REPOSITORY, and, to publish, FORGEJO_TOKEN.
"""

import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tomllib
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

from licenses import license_files

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
LINUX = ROOT / "target/x86_64-unknown-linux-gnu/release/perihelion"
WINDOWS = ROOT / "target/x86_64-pc-windows-gnu/release/perihelion.exe"
DOCUMENTS = ("README.md", "LICENSE")

# Debian 11, Ubuntu 20.04, and everything after them have this version of the C library.
OLDEST_GLIBC = (2, 31)
LINUX_LIBRARIES = {
    "ld-linux-x86-64.so.2",
    "libasound.so.2",
    "libc.so.6",
    "libdl.so.2",
    "libm.so.6",
    "libpthread.so.0",
}

NOTES = """\
Perihelion needs your own dump of the USA or European ROM of Infinite Space. Put it next to the program, and start the program.

- `{name}-linux-x86_64.tar.gz`: Linux with glibc 2.31 or later (2020), and ALSA
- `{name}-windows-x86_64.zip`: 64-bit Windows

`SHA256SUMS` has the checksums of both.
"""


def run(*command: str | Path, **variables: str) -> str:
    """Runs a command, and returns what it printed."""
    return subprocess.run(
        command, check=True, stdout=subprocess.PIPE, text=True, env=os.environ | variables
    ).stdout


def version() -> str:
    """The version in Cargo.toml."""
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text())
    return manifest["workspace"]["package"]["version"]


def released_tag() -> str | None:
    """The tag that CI runs for."""
    reference = os.environ.get("FORGEJO_REF", "")
    if not reference.startswith("refs/tags/"):
        return None
    return reference.removeprefix("refs/tags/")


def check() -> None:
    """Fails if the tag is not the version."""
    tag = released_tag()
    if tag is not None and tag != f"v{version()}":
        sys.exit(f"The tag is {tag}, but Cargo.toml has version {version()}")


def full_name() -> str:
    """What the archives are called. Without a tag, it has the commit too."""
    if released_tag() is not None:
        return f"perihelion-{version()}"
    commit = run("git", "-C", ROOT, "rev-parse", "--short=8", "HEAD").strip()
    return f"perihelion-{version()}-{commit}"


def test_linux() -> None:
    """Checks what the program needs from a system, and that it starts."""
    needed = set(re.findall(r"\(NEEDED\).*\[(.+)\]", run("readelf", "--dynamic", LINUX)))
    if unexpected := needed - LINUX_LIBRARIES:
        sys.exit(f"The program for Linux needs {', '.join(sorted(unexpected))}")

    symbols = run("readelf", "--version-info", LINUX)
    newest = max((int(a), int(b)) for a, b in re.findall(r"GLIBC_(\d+)\.(\d+)", symbols))
    if newest > OLDEST_GLIBC:
        sys.exit(f"The program for Linux needs glibc {newest[0]}.{newest[1]}")

    libraries = ROOT / "target/alsa/usr/lib/x86_64-linux-gnu"
    run(LINUX, "--help", LD_LIBRARY_PATH=str(libraries))


def test_windows() -> None:
    """Checks that the program needs no library of the compiler."""
    imports = run("x86_64-w64-mingw32-objdump", "--private-headers", WINDOWS)
    libraries = re.findall(r"DLL Name: (\S+)", imports)
    if ours := [name for name in libraries if name.startswith("lib")]:
        sys.exit(f"The program for Windows needs {', '.join(ours)}")


def contents(program: Path) -> list[tuple[str, bytes, int]]:
    """The names, data, and permissions of the files in an archive."""
    documents = [(name, (ROOT / name).read_bytes(), 0o644) for name in DOCUMENTS]
    licenses = [(name, data, 0o644) for name, data in license_files(for_windows=program == WINDOWS)]
    return [(program.name, program.read_bytes(), 0o755), *documents, *licenses]


def package() -> None:
    """Tests the programs, and writes the archives and their checksums."""
    test_linux()
    test_windows()

    name = full_name()
    DIST.mkdir(exist_ok=True)
    for old in DIST.iterdir():
        old.unlink()

    time = int(run("git", "-C", ROOT, "log", "-1", "--format=%ct"))
    linux = DIST / f"{name}-linux-x86_64.tar.gz"
    with tarfile.open(linux, "w:gz") as archive:
        for file, data, mode in contents(LINUX):
            entry = tarfile.TarInfo(f"{name}/{file}")
            entry.size, entry.mode, entry.mtime = len(data), mode, time
            archive.addfile(entry, io.BytesIO(data))

    windows = DIST / f"{name}-windows-x86_64.zip"
    with zipfile.ZipFile(windows, "w", zipfile.ZIP_DEFLATED) as archive:
        for file, data, _ in contents(WINDOWS):
            archive.writestr(f"{name}/{file}", data)

    sums = [f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n" for path in (linux, windows)]
    (DIST / "SHA256SUMS").write_text("".join(sums))
    print("".join(sums), end="")


def request(method: str, path: str, data: bytes = b"", kind: str = "application/json") -> dict:
    """Asks Forgejo for something about the repository's releases."""
    server, repository = os.environ["FORGEJO_SERVER_URL"], os.environ["FORGEJO_REPOSITORY"]
    message = urllib.request.Request(
        f"{server}/api/v1/repos/{repository}/releases{path}",
        data=data or None,
        method=method,
        headers={"Authorization": f"token {os.environ['FORGEJO_TOKEN']}", "Content-Type": kind},
    )
    with urllib.request.urlopen(message, timeout=300) as reply:
        return json.loads(reply.read() or b"{}")


def upload(release: int, path: Path) -> None:
    """Adds a file to a release."""
    boundary = "perihelion-release-file"
    head = (
        f"--{boundary}\r\n"
        f'Content-Disposition: form-data; name="attachment"; filename="{path.name}"\r\n'
        "Content-Type: application/octet-stream\r\n\r\n"
    )
    body = head.encode() + path.read_bytes() + f"\r\n--{boundary}--\r\n".encode()
    request("POST", f"/{release}/assets?name={path.name}", body, f"multipart/form-data; boundary={boundary}")


def publish() -> None:
    """Makes a release of the tag, which only appears once it has all files."""
    check()
    tag = released_tag()
    if tag is None:
        sys.exit("Only tags are published")

    draft = {
        "tag_name": tag,
        "name": f"Perihelion {version()}",
        "body": NOTES.format(name=full_name()),
        "draft": True,
    }
    release = request("POST", "", json.dumps(draft).encode())["id"]

    try:
        for path in sorted(DIST.iterdir()):
            upload(release, path)
        request("PATCH", f"/{release}", json.dumps({"draft": False}).encode())
    except urllib.error.URLError:
        # Another attempt starts from nothing.
        request("DELETE", f"/{release}")
        raise
    print(f"Published {tag}")


if __name__ == "__main__":
    commands = {"check": check, "package": package, "publish": publish}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    commands[sys.argv[1]]()
