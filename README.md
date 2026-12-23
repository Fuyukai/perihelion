# Perihelion

A native reimplementation of *Infinite Space* (Nintendo DS, 2009) in Rust, made
for debugging and analysing the game. It contains no game data and needs a
legally dumped USA ROM.

At present it reads the game's script file, prints it in readable form, and runs
it:

```bash
export PERIHELION_ROM=path/to/rom.nds
cargo run --release -p perihelion-tool -- show 0x131
```
