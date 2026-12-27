# Perihelion

A native reimplementation of *Infinite Space* (Nintendo DS, 2009) in Rust, made
for debugging and analysing the game. It contains no game data and needs a
legally dumped USA ROM.

All scenes for one player run in a window, with their sound and films. A web page shows
what the game's scripts do. The scene for several players only shows its choices as buttons.

```bash
cargo run --release -p perihelion
```

It opens the first ROM of the game in the current directory, whatever its name is before `.nds`. `--rom` or
`PERIHELION_ROM` can name another file. The European version is taken too, but has not been tried.

To play in a browser instead, with the debugger beside the game:

```bash
cargo browser
```

Then open <http://127.0.0.1:7270/>. This needs WebGL2, and shares saves and options with the window.

To put the game on a website, without the debugger:

```bash
cargo export target/site
```

The directory works on any web server with https. Players choose their own ROM, which stays in their browser, and so do their saves.

On Linux, both need the development files of ALSA (`alsa-lib` or `libasound2-dev`).

The window takes these keys, and so does the page after a click on the game: Z is A, B is B, Enter is Start, Q is L, W or X is R, A is Y, the arrows are the
direction keys, and the mouse touches the lower screen. The wheel scrolls lists and the plan of a ship, changes the
area on the star map, and changes the distance of the camera in battle. The name of a new ship can be typed. Holding X skips dialogue. The slider sets how loud
the sound is. The debugger is at <http://127.0.0.1:7270/>.
"Options" has what differs from the original. It is kept in `~/.config/perihelion/settings.json`.

| Option | What it does |
|---|---|
| Smooth | Everything moves as smoothly as the display can show it, instead of in the original's 30 steps a second |
| Sharp | Ships, planets, and everything else in three dimensions is drawn in the size of the window, instead of in 256 by 192 pixels |
| Screens | Stacked, or side by side, which leaves room for larger ones on a wide display |
| Gap between screens | Stacked screens are as far apart as those of a DS. It never makes them smaller: a window without room for it has less of a gap |
| Lit buttons | Buttons light up whenever they are pressed, which the original often leaves out |
| Large touch areas | The whole row of a post on the crew's chart can be touched, and not only the lower part of its name |
| More save slots | There are 30 files to save in, and not 5 |
| Skip logos | The game starts at the title screen, without the logos and the opening |
| Text | How fast text appears |

A touch skips each logo after a moment. `--title` starts at the title screen once.

F2 or "Screenshot" saves a picture of both screens, as large as the window shows them, or in the original's 256 by 384 pixels
without "Sharp". The upper screen is always on top of the lower one, without a gap. The pictures are numbered, and go to `~/Pictures/Perihelion`, or to the directory that `--screenshots` names.

Saves are kept in `~/.local/share/perihelion/perihelion.sav`, or in the file that `--save` names. It has the
format of the original's card, so a `.sav` file from an emulator works too. Files 6 to 30 do not fit on that card, and are
in `perihelion.sav.more` beside it.

In the debugger, Space plays and pauses, and these keys move through the history:

| Key | Moves to | With Shift |
|---|---|---|
| Right / Left | The next / previous step | |
| D | The next decision | The previous decision |
| O | Out of the script group | Its caller |
| S | The next scene | The start of this scene, or the previous one |
| End | The latest step | |
| 1–9 | Makes that choice | |
| V | Between the script and the state of the game | |

To print scripts on the command line:

```bash
cargo run --release -p perihelion-tool -- --rom path/to/rom.nds show 0x131
```

## Licence

GNU General Public License, version 3. See [LICENSE](LICENSE). The behaviour of the
DS's 3D hardware was learned from the source of [melonDS](https://melonds.kuribo64.net/),
which is under the same licence. Films are decoded as in [FFmpeg](https://ffmpeg.org/), whose decoder is under the
GNU Lesser General Public License, version 2.1 or later.
