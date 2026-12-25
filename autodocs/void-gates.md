# The map of the galaxy

The game calls the scene MAP4, and the player sees it as Select Gate. It says where a void gate leads. `GateMap` in
`perihelion-game` holds its state, and `GateMapView` in `perihelion-view` draws it. In the original it is in overlay 2: it
starts at `0x020f222c`, and its main loop is in `0x020f2534`. It opens with Back on the star map, if the fleet is at a gate.

## Star systems

- Each row of table `MAP_L` is a gate in a star system: its place, up to five rows that it leads to, the kind of sign, and
  the position. A star system with several gates has several rows at the same position.
- Variable 1181, `PS_LMAP_N`, names the row that the player is at, and 1182, `PS_LMAP_L`, the one they came from.
- Warp names the chosen row in these variables, puts the fleet at its gate (1165 and 1168), sets how the star map opens (1169)
  to 0, and runs `0x1b4`. Its route leads to MAP3, on the other side.
- Back puts the fleet at the gate that it came from, and leads to MAP3 without a script. Variable 1272 turns it off.
- Rows 41, 42, 68, and 69 have the ancient gate, model `U051`. All others have `U050`.

## The screens

- The upper screen has the map. It glides to the star system that was chosen, a tenth of the way on each upper pass.
- The direction keys move the map as well, 150 at a time. It stops at 7994.88 and 5996.16 from the middle.
- Star systems at the same position are drawn once. The rings around the player's star system and the chosen one come last.
- The motion of a sign advances for each star system that has it, and not once for each picture.
- The lower screen has the gate and the list. Its names are pictures, in `D000BG1`.
- Buttons are found in `D000.hit`: 1 is Warp, 2 Back, and 10 to 14 the list.
- The map always glides from the middle when the scene opens.

## State

| Address | Contents |
|---|---|
| `0x020f3e20 + 0x14`, `+ 0x00` | How far the map has moved |
| `0x020f3e20 + 0x2c`, `+ 0x1c` | Where it moves to |
| `0x020f3e20 + 0x04` | The row of the player |
| `0x020f3e20 + 0x38` | The chosen row, or -1 |

## How it was checked

| Recording | Passes |
|---|---|
| Choosing from the list | 203 |
| Moving the map with keys | 333 |
| Back is turned off | 122 |
| The ancient gate | 77 |
| Choosing and Warp | 79 |
| Choosing and Back | 79 |
| Choosing at the edge of the map | 137 |
| Coming from the star map | 90 |

State and geometry are the same in every pass. So are the pictures, except for:

- The last copy before the scene changes, as in all scenes.
- The second pass after coming from the star map. The screen is nearly white then, and most of the stars
  behind the gate are missing in the original. The commands are the same, so the texture was probably still on its way into memory.
  This was not looked into further.

After Warp and Back, the next scene and the variables are the same. The sounds are the same in the five recordings that were
compared.

The recordings start at a space port in state 7 of `save-1`, with variables changed so that the scene opens at a given row.
The probe is

    exec 0x020f222c
    exec 0x020f2688
    show 0x027e0060 0x100
    show 0x020f3e20 0x3c

[tools/gates_trace.py](tools/gates_trace.py) condenses the trace, and `perihelion-tool gates` replays that, from a state inside
the scene.

In our window, a fleet at a gate went back from the star map, chose another star system, and came out of its gate.
