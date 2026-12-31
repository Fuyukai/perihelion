# CI and releases

`.forgejo/workflows/ci.yml` runs on Forgejo for pushes to `mizuki`, tags `v*`, and pull requests. Pushes that only change `autodocs/` or
Markdown files at the top do not start it.

| Job | What it does |
|---|---|
| `checks` | `cargo fmt`, Clippy with warnings as errors, and the tests. They need no ROM. |
| `programs` | After `checks`, and not for pull requests: builds, tests, and packs the programs for Linux and Windows |

The archives are kept for 14 days as the artifact `perihelion` of the run. They contain the program with the game for browsers in it
(`--browser`), the README, our licence (GPL), and the licences of what is linked into the programs, in `licenses/`.

## Making a release

1. Set `version` in `Cargo.toml`, run `cargo check` for `Cargo.lock`, and push.
2. Push the tag `v` + version, such as `v25.1.0`. CI fails early if the two differ.

CI then builds as always, and publishes a release with both archives and `SHA256SUMS`. It is a draft until all files are there. If
something fails while uploading, the draft is deleted, and the job can run again. A published release has to be deleted by hand first.

## The programs

`scripts/build.sh linux|windows` builds them, and `scripts/release.py package` tests and packs both. Neither needs CI.

- **Linux**: Zig links it (`cargo-zigbuild`), so that it runs with glibc 2.31, of 2020. The runner's own glibc is much newer, and a normal
  build would need that. ALSA comes from Debian's packages, unpacked into `target/alsa`, because Zig must not find the runner's glibc next
  to it. This ALSA needs a newer glibc than the program, which the linker is told to ignore: players use the ALSA of their system.
  `release.py` checks which libraries and which glibc the program needs, and that `--help` works.
- **Windows**: Debian's MinGW with `win32` threads. `release.py` checks that no library of the compiler is needed.
  [windows.md](windows.md) has more, and a way to build with Nix.

## Licences of others

`scripts/licenses.py` collects them while packing, so a new dependency needs nothing by hand.

- `crates.txt`: every crate in the programs or in the game for browsers, with the licence files that it comes with. Crates that only
  help to build are left out. Some, such as egui's, have no such file. They are listed under the Apache License, and packing fails if such
  a crate does not allow that.
- `fzstd.txt`: that of the script which unpacks the game in browsers, from the start of `fzstd.js`.
- `rust-library.html`: the notices of Rust's standard library, from the toolchain.
- `mingw-w64.txt`: those of MinGW's runtime, from Debian's package. Only in the archive for Windows.

## The runner

Jobs run on `rust-ci`, as root in a Debian 13 container with rustup, uv, and Python. ALSA and MinGW are not in it, so the jobs install them
with `apt-get`. The toolchain, the dependencies, and `target` are cached. `target` is stored once for each `Cargo.lock`, so our own crates
are always compiled again.
