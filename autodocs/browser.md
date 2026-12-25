# The game in a browser

The game runs in the window, or on the debugger's page in a browser. Both are the same program with the same
options and the same save file, and only one of them runs at a time:

```text
cargo run --release -p perihelion    the window, with the debugger's page beside it
cargo browser                        one page with both
```

`cargo browser` is an alias in `.cargo/config.toml`, for the feature `browser` and the option `--browser`.
Arguments go after it, such as `cargo browser --save FILE`.

## How it works

- `crates/window` is the window without anything around it. `crates/app` puts it on the desktop, and
  `crates/web` puts it in a `canvas`.
- In the page, the game and its history run in WebAssembly. The debugger asks them directly
  (`request` in `page.html`), and not the server. On the desktop the same questions go over HTTP.
  `Session::answer` gives the answers in both cases.
- The program on the computer only serves files (`crates/app/src/browser.rs`):

| Request | Purpose |
|---|---|
| `GET /` | The page, with `browser.html` in place of `<!-- player -->` |
| `GET /player.js`, `GET /player.wasm` | The game |
| `GET /rom`, `GET /save`, `GET /start` | The ROM, the save file, and the options with the names |
| `PUT /save`, `PUT /settings` | Keep what has changed, in the same files as the window |

- A `Keeper` keeps saves and options: `Files` on the desktop, `PageKeeper` in the page. If the program does not
  answer, the bar below the game says so, and the page tries again every two seconds.
- Pictures are drawn with WebGL2, never with WebGPU (`Backends::GL` in `crates/web`).
- Browsers only allow sound after a click, so the page starts with a button.
- A second tab refuses to start, since two games would replace each other's saves.
- Keys belong to the game while it has the focus, and to the debugger otherwise. A click gives the focus.

## Building

`crates/app/build.rs` builds `crates/web` for `wasm32-unknown-unknown`, in `target/browser`, and runs the library of
`wasm-bindgen` on it. No other tools are needed. `rust-toolchain.toml` asks for the target. Without the feature, none of
this happens.

This build uses SIMD, and `lto = "fat"` with one codegen unit, which took 10 to 25% off the time for a frame. The stack has
4 MiB, because the views are large.

## Speed

There are no threads in the page, so everything has to fit into one. On 2026-12-25 a frame with both Smooth and Sharp took 3 to
12 ms of the processor in most scenes, 15 in GAME, 17 in NAVI, and 19 in ENCOUNTER. At 60 Hz there are 16.7. Where it takes longer,
fewer pictures are shown, but the game keeps its speed. Smooth without Sharp uses the software renderer for every picture, and
takes longer than with Sharp.

## Limits

- Sound is about 85 ms late, and can click while the page is busy.
- A page has at most 4 GB of memory. The history grows by about 25 MB per minute on voyages.
- The game stands still while its tab is hidden.
- The page needs the program. It does not work from a plain web server.

## Checks

`tools/digest/wasm.sh ROM SAVE` opens every scene natively and in WebAssembly, and compares pictures, sounds, and state. On
2026-12-25 all 29 runs were the same.

On the same day the page was tried in Chromium 159 and Firefox 162, with graphics drawn in software: loading a save, touches, the debugger's
buttons and history, Sharp, and sound. Saving, options, the wheel, resizing, and a second tab were only tried in Chromium. Typing the name
of a ship was not tried in the page. It has not run on a graphics card here.

Firefox needs a GL driver for WebGL. In the sandbox it only finds one if Mesa's directories are named
in `LIBGL_DRIVERS_PATH`, `__EGL_VENDOR_LIBRARY_FILENAMES`, and `LD_LIBRARY_PATH`.
