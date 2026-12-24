# Working on Perihelion

Read `autodocs/README.md` first.

## Principles

- The original binary is the authority. Documents in `perihelion-docs` and
  Ghidra comments are leads to check, not facts.
- Compare with the original, not with our own expectations. A test that only
  repeats our reading of the disassembly shares its mistakes. Use save states
  and the CPU emulator scripts in `autodocs/tools`.
- Any scene can lead to any other. A scene runs its script and returns a route;
  one shared router chooses the next scene. Never code a route between a
  particular pair of scenes.
- Finish one scene, compared with melonDS, before starting another.
- Multiplayer is out of scope.
- After TITLE comes the battle: ENCOUNTER, GAME, and RESULT, in this order. Then
  SHIPMENU, FORMATION, and the rest. Until a scene runs, its stub must be visible
  as such and leave through the normal router.
- Do not look at, or copy from, the two earlier attempts (`perihelion` and
  `aphelion`).

## Interfaces

- Script debugging happens in a web page served by the program on the local
  machine. Rendering controls use egui in the game window. Both go through the
  same debugging interface.
- Show what the game is doing and why. Do not show our own bookkeeping.

## Practicalities

- Commit to `mizuki`, often. Push after a batch of commits, not after each one.
  Never commit ROMs, save states, or extracted game data.
- Run `cargo fmt`, `cargo clippy --all-targets` and `cargo test` before a commit.
