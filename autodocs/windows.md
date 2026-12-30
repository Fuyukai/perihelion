# The game on Windows

`tools/windows.sh` builds `target/x86_64-pc-windows-gnu/release/perihelion.exe` on Linux, for 64-bit Windows. It takes the compiler
from Nix, and rustup installs the target with the toolchain. Arguments go to cargo, so `--features browser` works in principle, but
has not been tried.

The program is a single file. It only needs libraries that Windows has. Paths of the computer that built it are taken out of it.

- **Terminal**: The program is marked as one with windows, so none opens next to the game. `crates/app/src/terminal.rs` writes to the
  terminal that it was started from, if there is one. Without one, whatever ends the program appears in a message box: a missing ROM,
  a wrong argument, or a panic.
- **Icon**: `crates/app/icon/icon.png` is `static/icon-large.png` of the database's website, which draws it itself. `icon.ico` has it in six
  sizes. `build.rs` puts it into the program, and `main.rs` gives it to the window, on every system.
- **Files**: Saves go to `%LOCALAPPDATA%\perihelion`, options to `%APPDATA%\perihelion`, and screenshots to `Pictures\Perihelion`. The ROM is
  looked for in the current directory, which is the one of the program after a double click.

## How it was checked

Under Wine 11 on 2026-12-30, with Vulkan in software: the opening film, the title menu, clicks, the options, a screenshot, the debugger's
page, and the message about a missing ROM. There was no sound device. It has not run on Windows itself yet, so Direct3D 12, sound, and
output to a terminal of Windows are untested.
