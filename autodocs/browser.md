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
| `GET /mixer.js`, `GET /speaker.js` | The two threads for its sound |
| `GET /rom`, `GET /save`, `GET /save/more`, `GET /start` | The ROM, the two files with saves, and the options |
| `PUT /save`, `PUT /settings` | Keep what has changed, in the same files as the window. Both files with saves come as one, the card first |
| `PUT /screenshot/SCENE` | Keeps a PNG file in the directory for screenshots, and answers where it is |

- A `Keeper` keeps saves and options: `Files` on the desktop, `PageKeeper` in the page. If the program does not
  answer, the bar below the game says so, and the page tries again every two seconds.
- Pictures are drawn with WebGL2, never with WebGPU (`Backends::GL` in `crates/web`).
- The page asks WebGL only for the limits that it offers. Firefox has offered 8 vertex attributes in place of 16
  after a reload, for a reason we do not know.
- Sound has two threads of its own, so that a busy page does not interrupt it. The page sends orders as JSON. A
  worker (`mixer.js`) has another instance of `player.wasm` with its own copy of the ROM, and mixes samples
  (`Sound` in `crates/web`). An audio worklet (`speaker.js`) asks the worker for them, keeps 40 ms ready, and plays them.
  On the desktop, `output.rs` does both with the same `Mixer`.
- Browsers only allow audio worklets at `localhost`, `127.0.0.1`, or with https. Elsewhere there is no sound.
- Browsers only allow sound after a click, so the page starts with a button.
- The game is on the right. A button in the page's header moves it to the other side, and the browser remembers the side and the size.
- A second tab refuses to start, since two games would replace each other's saves.
- Keys belong to the game while it has the focus, and to the debugger otherwise. A click gives the focus.

## Building

`crates/app/build.rs` builds `crates/web` for `wasm32-unknown-unknown`, in `target/browser`, and runs the library of
`wasm-bindgen` on it. No other tools are needed. `rust-toolchain.toml` asks for the target. Without the feature, none of
this happens.

This build uses SIMD, and `lto = "fat"` with one codegen unit, which took 10 to 25% off the time for a frame. The stack has
4 MiB, because the views are large.

## Speed

The game, its pictures, and the debugger share one thread of the page. WebGL is quick here, and the time of the
processor is what counts. On 2026-12-25 a step of the game with a picture, both Smooth and Sharp, took this many milliseconds
in Node.js. At 60 Hz there are 16.7.

| Scene | Mean before | Mean | Longest |
|---|---|---|---|
| TITLE | 11.0 | 5.2 | 7 |
| SPACEPORT | 11.6 | 7.0 | 13 |
| MAP3 | 5.6 | 2.9 | 7 |
| NAVI | 16.7 | 9.1 | 20 |
| ENCOUNTER | 19.6 | 8.6 | 11 |
| GAME | 15.3 | 9.9 | 36 |

Where it takes longer, fewer pictures are shown, but the game keeps its speed. Smooth without Sharp uses the software
renderer for every picture, and takes longer than with Sharp.

What keeps the time down:

- A scene keeps its polygons, so its geometry runs once.
- The cockpit's monitor and the glints only draw the rows that they use (`Rows`).
- Flat layers are only drawn and loaded again when they have changed, which is at most every other frame.
- The debugger's page replaces only what has changed, looks less often where that takes long, and rests while it is hidden.
- While the game runs, the page only looks again once the game waits for the player, or after five seconds (`LAG` in `page.html`).
  Before, it did so at every step. That took up to 25 ms with the tab Script, and up to 320 ms with Quests, each time a page of text began, and
  several times a second on NAVI, where a script runs on every 16th pass. SPACEPORT and MAP3 hardly run scripts, so they were smooth.
- What leads to a place in the scripts is only worked out once (`Session::approaches`). An answer for Quests now takes 7 to 18 ms and not 130.

## Limits

- A page has at most 4 GB of memory. The history grows by about 25 MB per minute on voyages.
- The game stands still while its tab is hidden.
- The page needs the program. It does not work from a plain web server.

## Checks

`tools/digest/wasm.sh ROM SAVE` opens every scene natively and in WebAssembly, and compares pictures, sounds, and state. On
2026-12-25 all 29 runs were the same.

On the same day the page was tried in Chromium 159 and Firefox 162, with graphics drawn in software: loading a save, touches, the debugger's
buttons and history, Sharp, and sound. In Firefox the sound went on without a gap while the page was blocked for two seconds. Saving, options, the wheel, resizing, and a second tab were only tried in Chromium. Typing the name
of a ship was not tried in the page. It has not run on a graphics card here.

Firefox needs a GL driver for WebGL. In the sandbox it only finds one if Mesa's directories are named
in `LIBGL_DRIVERS_PATH`, `__EGL_VENDOR_LIBRARY_FILENAMES`, and `LD_LIBRARY_PATH`.
