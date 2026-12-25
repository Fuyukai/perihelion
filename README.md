# Perihelion

A native reimplementation of *Infinite Space* (Nintendo DS, 2009) in Rust, made
for debugging and analysing the game. It contains no game data and needs a
legally dumped USA ROM.

At present it runs the game's scripts from New Game onward, and shows what they
do on a web page. The title menu, dialogue, the star map,
voyages, space ports, saving, the settings, and the database play in a window. Battles can be fought, but
ships and attacks are not drawn yet. Other scenes show their choices as buttons, and films are silent.

```bash
export PERIHELION_ROM=path/to/rom.nds
cargo run --release -p perihelion
```

On Linux, this needs the development files of ALSA (`alsa-lib` or `libasound2-dev`).

This opens the window: Z is A, B is B, Enter is Start, Q is L, W or X is R, A is Y, the arrows are Up
and Down, and the mouse touches the lower screen. The name of a new ship can be typed. Holding X skips dialogue. "Smooth" lets everything move as smoothly as the display can show it, instead of in the original's 30 steps a second. "Lit buttons" lets
buttons light up whenever they are pressed, which the original often leaves out. The slider sets how loud
the sound is. The debugger is at <http://127.0.0.1:7270/>. `PERIHELION_NAMES` can name a directory with
translated names for scripts and cutscenes, and names for ships, weapons, and places.

The game starts with its logos, which a touch skips after a moment. `--title` leaves them out.

Saves are kept in `~/.local/share/perihelion/perihelion.sav`, or in the file that `--save` names. It has the
format of the original's card, so a `.sav` file from an emulator works too.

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
cargo run --release -p perihelion-tool -- show 0x131
```

## Licence

GNU General Public License, version 3. See [LICENSE](LICENSE). The behaviour of the
DS's 3D hardware was learned from the source of [melonDS](https://melonds.kuribo64.net/),
which is under the same licence. Films are decoded as in [FFmpeg](https://ffmpeg.org/), whose decoder is under the
GNU Lesser General Public License, version 2.1 or later.
