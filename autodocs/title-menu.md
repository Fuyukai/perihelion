# The title menu

The game calls it TITMENU. `TitleMenu` in `perihelion-game` holds its state, and `TitleMenuView` in
`perihelion-view` draws it. In the original it is in overlay 5: it starts at `0x020f0e58`, and its
main loop is `0x020f1140`.

## What the lists offer

| Entry | Offered if | Leads to |
|---|---|---|
| New Game | always | `0x1d6`, and its route |
| Extra Mode | `PB_CLEAR_FG` (1744) is not 0 | `0x36`, and its route |
| Load Game | `PB_1ST_SAVE` (1745) is 1 | SAVE |
| Database | any of its four categories is offered | the second list |
| Ships | a ship has a value in the column of variable 585 | LIBRARY |
| Fighters | the same in the table of fighters, variable 584 | LIBRARY |
| People | the same in the table of characters, variable 589 | LIBRARY |
| Celestial Objects | the same in the table of places in space, variable 183 | LIBRARY |
| Back | always | the first list |

- The first row of each table does not count. All of this is read once, when the menu opens.
- Each list has five places, and fills them from the bottom.
- The variables and columns come from the progress on the card, which the original loads once at boot.
- `0x020dbad4` gets the number of the category, for LIBRARY. Ours does not keep it yet.
- `0x020dbad0` is 1 if the player comes from LIBRARY. The menu then opens with the database.
- After 1801 passes in the first list without opening the second, the menu goes back to TITLE.
  Touching anything else does not start this again.

## The screen

- The database fades in and out over the first list in 31 passes, through the blending of the
  hardware: its plane has the brightness `n` and what is behind it `31 - n`, each at most 16.
- While it fades in, it already reacts. While it fades out, nothing does.
- The first list disappears in the pass in which the database starts to appear.
- What is behind the lists is the same as in SAVE, for the region of space that is loaded: camera,
  lens, light, and backdrops. `Sky` in `perihelion-view` draws it for both.
- The upper screen also has the model `X376`, through a lens of its own.
- TITLE loads region 1, or after a finished game one of the 33 at random.

## How it was checked

Seven recordings start in the title menu of a new game, some with variables and cells poked in: both
lists, a tap while the database fades out, each way out, and the menu as LIBRARY leaves it. All
2,584 passes have the same state and geometry commands. The pictures are the same, except for

- the last copy before the scene changes, as in all scenes, and
- one in which the original changes the brightness of the screens two lines too late.

After Load Game, all variables and tables are the same. After New Game and Extra Mode they are the same
a few passes into TEXT, except for `PM_BGM_NOW`.

The probe for a recording is

    exec 0x020f0e58
    exec 0x020f1440
    show 0x020dbad0 0x8
    show 0x027e0060 0x17c
    show 0x027e3a00 0x200

[tools/menu_trace.py](tools/menu_trace.py) condenses it, and `perihelion-tool menu` replays that.
