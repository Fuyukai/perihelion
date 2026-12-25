# The screen for arranging the fleet

The game calls the scene FORMATION, and the player sees it as Edit Fleet. `Formation` in `perihelion-game` holds
its state, and `FormationView` in `perihelion-view` draws it. The list of ships and the upper screen are
`Showroom`, and the questions `Inquiry`. The shipyard uses both as well. See [shipyard.md](shipyard.md). In the
original it is in overlay 10: it starts at `0x020ece40`, its main loop is in `0x020ed188`, and `0x020f07f8`
ends it. The pictures are in `O000`, `N000` and `N001`.

## The formation

There are nine places in three lines, each from the back to the front. Each place has a number from 1 to 5, or none.
Ships do not belong to places but to numbers, so a number that moves takes its ship along.

- At first the numbers are where they usually are: `4 2 0`, `0 0 1`, `5 3 0`. Then every ship with a number
  moves that number to its own place.
- Numbers above `PS_LV_COMMAND` (1279) are left out. This is how the fleet grows during the game.
- Equip gives the number at the chosen place to the chosen ship, and takes it from the ship that had it.
- The player drags a number to another place, and the two places change their contents.
- Clear takes the number from every ship.

## Leaving

Done looks at the ships in this order:

1. A fixed ship without a number: a notice, and nothing else happens.
2. No flagship: a notice.
3. A fixed ship as the flagship: a notice.
4. Otherwise, the question whether to accept the formation.

Types 30, 184 and 196 are fixed (column 43, bit 0). Back asks whether to give up the changes, and puts the
copy at `0x020dbd68` back. It does not work while `PS_FOM_RET_NG` (2072) is set. Either way, the scene runs script
`0x2e6`, which says where to go.

## State

| Address | Contents |
|---|---|
| `0x027e0100` | Whether the formation is kept |
| `0x020f08c0` | Number that the player drags, or -1 |
| `sp + 0x98` | The numbers of the nine places |
| `sp + 0x74` | Whether a ship has the number at each place |
| `sp + 0x20` | The chosen place |
| `sp + 0x24` | The chosen row of the list |
| `sp + 0x54` | What the screens do |
| `sp + 0x48`, `0x44`, `0x1c` | The question, its answer, and how far it has slid in |
| `sp + 0x50`, `0x4c` | The class and the order of the list |
| `sp + 0x3c`, `0x38` | The menus for these two |

In the main loop, `sp` is `0x027e3a88`.

## The picture

- The number at the chosen place flashes, because palette colours `0x5a` to `0x5f` go round.
- The ship starts at angle 0 when its model has loaded, and turns by `0x32` with each picture. The shipyard uses the
  clock for that.
- The texture of the ship takes the place that the texture of `S001` has in memory.
- The original has colours for a third and a fourth kind of row in the list, but never uses them.

## How it was checked

| Recording | Passes |
|---|---|
| Opening the scene, and waiting | 394 |
| List, menus, and both pages | 900 |
| Dragging, Equip, Clear, and Done | 1,140 |
| Dragging, Equip, Clear, and Back | 369 |
| A fixed ship, Back forbidden, and all three notices | 777 |
| Numbers up to 2 only, and classes without ships | 832 |
| Five ships, from state 7 | 790 |

State, geometry, and pictures are the same in every pass, except for the last copy before the scene changes, as in all
scenes. The sounds of the last six are the same as well. For the fifth and sixth, variables and a ship were changed in
the memory of the original.

The probe is

    exec 0x020ece40
    exec 0x020ed330
    show 0x027e0060 0x17c
    show 0x027e3a88 0xbc
    show 0x020f0a40 0x20
    show 0x020f08c0 4
    show 0x020dcbf0 0xe88

[tools/formation_trace.py](tools/formation_trace.py) condenses it, and `perihelion-tool formation` replays that. The
tool starts inside the scene and so skips script `0x16a`, which runs on leaving the space port. This is why it lists
some cells of the flagship's party row after leaving.
