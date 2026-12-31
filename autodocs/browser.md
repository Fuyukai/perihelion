# The game in a browser

The game runs in the window, or on a page in a browser, with or without the debugger. Both are the same program with the same
options and the same save file, and only one of them runs at a time:

```text
cargo run --release -p perihelion                  the window
cargo run --release -p perihelion -- --debugger    the window, and the debugger on a page
cargo browser                                      one page with both
```

`cargo browser` is an alias in `.cargo/config.toml`, for the feature `browser` and the options `--browser --debugger`. Without
`--debugger`, the page (`alone.html`) has nothing but the game.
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
| `GET /` | The debugger's page, with `browser.html` in place of `<!-- player -->`, or `alone.html` |
| `GET /host.js` | Gives the game its files from this server, and sends back what is to be kept, on both pages |
| `GET /play.js` | Starts the game and its sound. The page for any server uses it too |
| `GET /player.js`, `GET /player.wasm.zst` | The game. `play.js` unpacks it |
| `GET /fzstd.js` | What unpacks it |
| `GET /mixer.js`, `GET /speaker.js` | The two threads for its sound |
| `GET /rom`, `GET /save`, `GET /save/more`, `GET /start` | The ROM, the two files with saves, and the options |
| `GET /states`, `PUT /state/N` | The [save states](snapshots.md) |
| `PUT /save`, `PUT /settings` | Keep what has changed, in the same files as the window. Both files with saves come as one, the card first |
| `PUT /screenshot/SCENE` | Keeps a PNG file in the directory for screenshots, and answers where it is |

- A `Keeper` keeps saves and options: `Files` on the desktop, `PageKeeper` in the page. If the program does not
  answer, the bar below the game says so, and the page tries again every two seconds.
- Pictures are drawn with WebGL2, never with WebGPU (`Backends::GL` in `crates/web`).
- The page asks WebGL only for the limits that it offers. Firefox has offered 8 vertex attributes in place of 16
  after a reload, for a reason we do not know.
- Sound has two threads of its own, so that a busy page does not interrupt it. The page sends orders as JSON. A
  worker (`mixer.js`) has another instance of the game's WebAssembly with its own copy of the ROM, and mixes samples
  (`Sound` in `crates/web`). An audio worklet (`speaker.js`) asks the worker for them, keeps 40 ms ready, and plays them.
  On the desktop, `output.rs` does both with the same `Mixer`.
- Browsers only allow audio worklets at `localhost`, `127.0.0.1`, or with https. Elsewhere there is no sound.
  A message says so at the start, and "No sound" in the bar opens it again.
- The bar takes more rows on a narrow screen. To test this, start Chromium with `--force-device-scale-factor` and put
  the page in a narrow frame. Its emulation of phones gives the canvas too few pixels, so that all is too large and
  taps miss.
- Browsers only allow sound after a click, so the page starts with a button.
- The game is on the right. A button in the page's header moves it to the other side, and the browser remembers the side and the size.
- A second tab refuses to start, since two games would replace each other's saves.
- Keys belong to the game while it has the focus, and to the debugger otherwise. A click gives the focus.

## The page for any server

```text
cargo export target/site    writes the page to a directory
```

The directory works on any web server, also below another page, as all its links are relative. The server needs https for the sound, unless it is at `localhost`. Nothing of the game is in it.

- `site.rs` writes the files, and `site.html` is the page. The player chooses a ROM once. It stays in the browser, in the
  database `perihelion` with the store `files`: `rom`, `saves` (the card, and what is beside it), `settings`, and `state/0` to `state/8`. Nothing is sent anywhere.
- All files name each other with their build (`play.js?c83c7241`), a number made from what is in them. Browsers can keep them for as long
  as they like, since a new `index.html` asks for new ones. The page shows the version and the build.
- A ROM is only kept once the game has loaded from it.
- Saves can be downloaded as `perihelion.sav` and `perihelion.sav.more`, and loaded from such files.
  This is only offered before the game starts, so that nothing replaces the saves of a running game.
- Screenshots are downloaded.
- `Start::is_alone` makes the session forget what happened (`History::forget`) after every 1,000 records. Travelling
  adds about 17 MB per minute otherwise, and a page can only have 4 GB.
- On 2026-12-26 it was tried in Chromium from a plain server, in a directory below the root: a wrong file, choosing, reloading, a second
  tab, loading, saving, and the files with saves, which came back byte for byte. Firefox, Safari, and touch screens have not been tried.

## Building

`crates/app/build.rs` builds `crates/web` for `wasm32-unknown-unknown`, in `target/browser`, and runs the library of
`wasm-bindgen` on it, and then `zstd`. No other tools are needed. `rust-toolchain.toml` asks for the target. Without the feature, none of
this happens.

This build uses SIMD, and `lto = "fat"` with one codegen unit, which took 10 to 25% off the time for a frame. The stack has
4 MiB, because the views are large.

## Size

On 2026-12-28 `player.wasm` went from 11.0 to 6.3 MB, and from 2.83 to 2.00 MB after `zstd --ultra -22`:

- The profile `browser` in `Cargo.toml` compiles everything for size, except for the crates that work in every frame. With the
  libraries, the debugger, and the window made small, frames took as long as before in Chromium. With `game` made small as
  well, they took twice as long on SAVE, and with everything made small also on TITLE.
- WebGPU is left out, since the page only uses WebGL2. For that, `eframe` has `wgpu_no_default_features`, and `crates/web` and
  `crates/app` ask for what they need.
- The window has a single font, Ubuntu Light, also for text of fixed width. Whatever it lacks is shown as a box.
- `crates/script` reads the numbers in the labels by itself. `encoding_rs` brings the tables of all its encodings.
- The names of functions are removed. Panics still say where they happened, but stack traces in the browser's console have
  no names. For those, take `remove_name_section` out of `build.rs`.

`build.rs` compresses the file with level 19, which is as small as 22. The page unpacks it with `crates/app/src/fzstd.js`, a copy of
[fzstd](https://github.com/101arrowz/fzstd) 0.1.1, so that it does not depend on what the server supports. Chromium 159 only
unpacks gzip and deflate by itself, and gzip makes 2.44 MB. The server must not send the file with `Content-Encoding: zstd`, as the browser
would then unpack it first.

`wasm-opt` made the file 5% smaller, but not once it was compressed, so it is not used. Most of what is left is the game itself,
`naga` and `wgpu`, which translate shaders in the page, and what `egui` needs for text. The font is 150 kB of the compressed
file, and would be far smaller with only the letters that are used.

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

On 2026-12-30 the same was split up with `pace` in Node.js, before and after some more work. A step is every 60th of a
second, and "mesh" is needed for every picture, so a display with 120 Hz needs it twice as often.

| Scene | Step before | Step | Mesh before | Mesh |
|---|---|---|---|---|
| TITLE | 2.9 | 2.2 | 2.4 | 1.1 |
| SPACEPORT | 0.8 | 0.03 | 4.8 | 1.4 |
| MAP3 | 0.9 | 0.2 | 1.6 | 0.8 |
| NAVI | 3.0 | 1.3 | 5.5 | 1.6 |
| ENCOUNTER | 4.1 | 1.9 | 5.3 | 1.6 |
| GAME | 6.3 | 3.4 | 5.1 | 1.6 |

Most of what was left of a step on NAVI, ENCOUNTER, and GAME was the software renderer, for the monitor and the glints. Since 2026-12-31 the
graphics card makes them (see `sharpness.md`), which was not measured in a browser.

The page also needs about 2 ms to hand a picture to WebGL. How long the graphics card takes is not known for phones.
"Frame rate" in the options shows the pictures per second, and how long the processor takes for each. A low rate with
a short time means that the graphics card is what takes long.

Where it takes longer, fewer pictures are shown, but the game keeps its speed. Smooth without Sharp uses the software
renderer for every picture, and takes longer than with Sharp.

On 2026-12-30 the graphics chip was what took long in battles, on a phone (Mali-G68) and on a GTX 1050 Ti. A window with 4 pixels
for each one of the DS and 2 by 2 points for each of those has 64 times the points of the original. One point for each pixel
takes about a third of the time (Mesa's software Vulkan, both screens, in milliseconds):

| Scene | Antialiasing | Without |
|---|---|---|
| TEXT | 59 | 22 |
| SPACEPORT | 104 | 38 |
| NAVI | 100 | 38 |
| ENCOUNTER | 69 | 28 |
| GAME | 153 | 52 |

"Antialiasing" in the options chooses between them. Automatic starts with it, and turns it off after two seconds in which pictures came
later than 55 in a second would, and the processor was busy for less than three quarters of the time (`strain.rs`). It stays off until
the size of the screens changes, or the game is started again.

What keeps the time down:

- A scene only works out its polygons as the original draws them once something needs them, and then keeps them.
- The cockpit's monitor and the glints come from pictures that the graphics card keeps. Without hardware rendering, they only draw the rows that they use (`Rows`). Lines around polygons also need the rows
  next to those, but only their depths and groups.
- A surface of a model is a single command (`Shell`), which knows its polygons (`Plan`). A picture has a few hundred commands and
  not 18,000, and only works out where the points are, and the light on those that can be seen (`sketch.rs`). Polygons that need more,
  such as flat art and those that cross the near end, still take the way of the software renderer.
- Surfaces that are out of view as a whole are skipped. A box around each one tells.
- The graphics card cuts off what lies beside the screen. This changes a few pixels at its edge, by rounding.
- Scenes without outlines are drawn in one pass, and depths are never kept after the last one. Graphics chips of phones have to
  write everything to memory between two passes. Both screens are handed over together.
- Triangles share their corners, and only the rows of textures that have changed are loaded again.
- A `Command` has 16 bytes. Matrices are kept elsewhere, since a picture has thousands of commands for vertices.
- Compiling `wgpu` and `egui` for speed made the file 7% larger and hardly saved time.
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
- Protection against fingerprinting can spoil screenshots with hardware rendering, since they are read back with `readPixels`.
  The extension CanvasBlocker (1.13) makes them black: it calls `readPixels` on another WebGL context, where the buffer for the
  result is not bound, so the buffer stays empty. The page has to be allowed in the extension. In Firefox 162,
  `privacy.resistFingerprinting` replaces the picture with coloured stripes.
  A test pattern is therefore read back with every picture (`Painter::expose`), and if it has changed, the game shows an error and keeps nothing.

## Checks

`tools/digest/wasm.sh ROM SAVE` opens every scene natively and in WebAssembly, and compares pictures, sounds, and state. On
2026-12-25 all 29 runs were the same. `node wasm.mjs ROM SAVE pace` measures speed there, once `pace` is built for
`wasm32-wasip1`. More arguments name scenes.

On the same day the page was tried in Chromium 159 and Firefox 162, with graphics drawn in software: loading a save, touches, the debugger's
buttons and history, Sharp, and sound. In Firefox the sound went on without a gap while the page was blocked for two seconds. Saving, options, the wheel, resizing, and a second tab were only tried in Chromium. Typing the name
of a ship was not tried in the page. It has not run on a graphics card here.

Firefox needs a GL driver for WebGL. In the sandbox it only finds one if Mesa's directories are named
in `LIBGL_DRIVERS_PATH`, `__EGL_VENDOR_LIBRARY_FILENAMES`, and `LD_LIBRARY_PATH`.
