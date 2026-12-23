# Perihelion

A native reimplementation of *Infinite Space* (Nintendo DS, 2009) in Rust, made
for debugging and analysing the game. It contains no game data and needs a
legally dumped USA ROM.

At present it runs the game's scripts from New Game onward, and shows what they
do on a web page. Nothing is drawn or heard yet, and battles are a stub whose
result you choose.

```bash
export PERIHELION_ROM=path/to/rom.nds
cargo run --release -p perihelion
```

Then open <http://127.0.0.1:7270/>. `PERIHELION_NAMES` can name a directory with
translated names for scripts and cutscenes.

| Key | Moves to | With Shift |
|---|---|---|
| Right / Left | The next / previous step | |
| D | The next decision | The previous decision |
| O | Out of the script group | Its caller |
| S | The next scene | The start of this scene, or the previous one |
| End | The latest step | |
| 1–9 | Makes that choice | |

To print scripts on the command line:

```bash
cargo run --release -p perihelion-tool -- show 0x131
```
