# The shipyard

The game calls the scene SHIPMENU. `ShipMenu` in `perihelion-game` holds its state, with `Naming` for the
keyboard, and `ShipMenuView` in `perihelion-view` draws it. `Showroom` has the list of ships and the upper screen,
and `Inquiry` the questions. [FORMATION](formation.md) uses both as well. What it does to ships is in `dock.rs`. In the
original it is in overlay 8: it starts at `0x020ecea0`, and its main loop is `0x020ed25c`. Ghidra does not see
through a jump table there, so its pseudocode is broken. Use the disassembly.

## Pages

| Page | Number | How to get there | Buttons |
|---|---|---|---|
| Yard: ships for sale | 0 | Shipyard in a space port, after script `0x1ce` | Buy, Back |
| Name of a new ship | 1 | Buy, after a question | OK, Back, Clear, and the keyboard |
| The player's ships | 2 | Remodeling in a space port, or a ship was bought | Remod, Sell, Back |
| Parts of a ship | 3 | Remod, or Back in one of the editors | Finish, Cancel, Clear, and three editors |

- `0x020dbac4` has the page with which the scene starts, and `0x020dbac0` the record of the ship.
- Ships for sale are those whose plan the player owns. Buying needs a free record.
- The flagship cannot be sold, and neither can type `0x8d` unless `PS_PART` is 2.
- Every step asks a question first, except for Remod, and Back on the page of the player's ships.
- Finish pays, and starts the scene again with page 2. Cancel puts the copy at `0x020dbd68` back.
- Back runs script `0x1cc`, which says where to go.
- The editors are SHIPEDIT, WEPEDIT, and CVEDIT, and lead back to page 3. See [modules.md](modules.md),
  [weapons.md](weapons.md), and [fighters.md](fighters.md).

Only 125 types of ships have a file in `/data/DefShip`. A new ship of another type gets its type, and otherwise
keeps what the record had.

## Typing a name

On the page for the name, the player can also type on a real keyboard. The original has nothing like that. Letters
become capitals, and `-`, `.`, `=`, and Space work too. Backspace erases, and Enter is Done. Other characters do
nothing. Each key does the same as a touch of that key on the screen. The window sends one key per pass, and keeps
the others for the next passes. While `Game::is_typing`, letters are not buttons.

## Money

The money is `variable 824 * 10000 + variable 825`, and at `0x027e00a8` while the scene runs.

| Address | Contents |
|---|---|
| `0x027e011c` | Price of the ship |
| `0x027e0110`, `0114`, `0118` | Spent on weapons, fighters, and modules |
| `0x027e0104`, `0108`, `010c` | Returned for weapons, fighters, and modules |

## Timing

The lower screen has the map with buttons, menus, and sums, and the map with the list. The first is uploaded at
the end of passes of the upper screen, and the second at the end of those of the lower one. So buttons, menus, and
sums show what was true at the end of the pass before, while the list and the name being typed are up to date. The
name of the ship on the upper screen is also one pass late. `ShipMenu::labels` keeps what shows late.

- Whether a button can be pressed is decided anew in every pass, but it keeps its look for two passes at least. A
  pressed one stays for twelve.
- Remod is grey for two passes when page 2 opens, unless the scene starts there.
- When the player leaves page 2, Back stays lit.
- Closing or opening a menu selects the first ship again.

## The upper screen

Space, a grid, and the ship from `S%03d`, which L and R move. The scene sets light 0 to that of the space port
(`0x020d3e8c` and `0x020d3e98`), so `World::site` keeps it. It does not set light 1, although the ships use it.
A light that another scene leaves behind would show. All 35 areas have a black one, so a space port cannot cause this.

## How it was checked

| Recording | Passes |
|---|---|
| List, scrolling, knob, sorting, classes, zoom | 562 |
| Buying, both answers, every kind of key, the new ship | 993 |
| Menus of page 2, selling, all buttons of page 3 except Finish | 1,601 |
| Finish | 375 |
| Back from page 2 | 91 |
| Back from page 0 | 126 |
| Each of the three editors | 177 each |

State, geometry, and sounds are the same in every pass, and so is every picture of the first six, except for the last
copy before the scene changes, as in all scenes. After leaving, the variables and tables are the same. The tool starts
at the title and skips script `0x1ce`, so it lists variables 569 and 1918 all the same.

The recordings start from state 7 in `save-1`, with more money. Touches at 200, 50 and 200, 74 open the scene. The
probe is

    exec 0x020ecea0
    exec 0x020ed488
    show 0x027e0060 0x17c
    show 0x027e3300 0xd0
    show 0x020f40a0 0x54
    show 0x020dbac0 0x28

[tools/shipmenu_trace.py](tools/shipmenu_trace.py) condenses it, and `perihelion-tool yard` replays that.

Not compared: a yard without a free record, and page 3 after one of the editors.
