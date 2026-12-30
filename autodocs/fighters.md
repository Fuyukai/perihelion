# The screen for changing the fighters of a ship

The game calls the scene CVEDIT, and the player reaches it from the page Remod of the shipyard, through the button Onboards.
`FighterEditor` in `perihelion-game` holds its state, and `FighterEditorView` in `perihelion-view` draws it. In the
original it is in overlay 9: it starts at `0x020ecb60`, and its main loop is in `0x020ece10`. No scripts run. Both ways
out lead to SHIPMENU.

This text and the program call the buttons by what they do. On the screen, Finish is called Back, Back is called Reset, and
Clear is ClrAll.

It works like [the screen for weapons](weapons.md). `Drawer` holds the list, `Sheets` has the pictures around it,
`Chart` draws what is in space, and `Turntable` is the model that turns.

## Fighters

- A ship has one type of fighters. Its record has the type at `0x2c`, as a row of the table Cv, and how many there are at
  `0x30`. Nothing is type 0.
- The room for them comes from the modules: the column of the variable 1089 of the ship times 225 of each module of the kind 9.
  It is at most 60.
- The list has the types whose blueprints the player has (variable 198 is 2). It can be narrowed down by size (413) or by class
  (203), but not by both. Then it only has those that cost no more than the money that the player had at first.
- Equip replaces all fighters by a single one of the new type, and closes the list. Plus and minus change how many there are.
- Plus looks off if the next fighter has no room or costs too much. In the original it still works without room, up to 60
  places, and Equip does not look at the room at all. The battle only counts those that the ship has room for. Ours sells
  nothing that has no room, and such types look off in the list.
- The player pays for what is added, and gets 80% of the price back for what is taken away. For another type, all old ones
  count as taken away, and all new ones as added.
- If the player does not have the blueprint of the fighters on the ship, the original shows none. Finish then removes them, but
  leaves their number in the record. Ours shows and keeps them. Plus only brings back those that the ship had at first.

## The screens

- The chart has six corners: speed, durability, attack against ships, attack against fighters, how long a fighter can stay out,
  and size. It always compares two, even if they are the same. After the list has closed without a choice, one of them is a point.
- When the player takes fighters from the list, their lines are missing for one pass.
- The list starts one column further left than on the screens for modules and weapons.
- Of the two menus, one can be open. Opening one takes back what was chosen in the other.
- The planes are uploaded like those of the screen for weapons, and the next model also loads after the old one was drawn once
  more.

## State

| Address | Contents |
|---|---|
| `0x027e0100` | Whether the changes are kept |
| `0x027e0114`, `0x027e0108` | What the changes cost, and what they return |
| `0x027e014c` | How bright the list is, up to 31 |
| `0x020f3860 + 0x28`, `+ 0x44` | Where the list is, and where it goes |
| `+ 0x38` | The type whose model loads next |
| `sp + 0x14`, `0x3c`, `0x40` | How far a question has slid in, its answer, and the question |
| `sp + 0x20` | Room for fighters |
| `sp + 0x24` | Address of the chosen row, or 0 |
| `sp + 0x34` | Address of the list, with 28 bytes for each row |
| `sp + 0x38` | How many fighters there are |
| `sp + 0x44` | The chosen row |
| `sp + 0x4c`, `0x48` | Whether the list is narrowed down by size (0) or class (1), and to which |
| `sp + 0x58` | The open menu: 1 for sizes, 2 for classes |
| `sp + 0x5c` | What the scene does: 0 the fighters, 1 to 3 the list, 4 and 5 a question |
| `sp + 0x90` | The type on the ship, or -1, followed by what is known of it |

In the main loop, `sp` is `0x027e39f0`.

## How it was checked

| Recording | Passes |
|---|---|
| Nothing happens | 160 |
| Rows, the bar beside the list, keys, and every entry of both menus | 897 |
| Plus, minus, and Equip with several types and sizes | 1192 |
| All three questions with no, and Clear | 914 |
| Finish after changes | 416 |
| Back after changes | 396 |
| Finish after Clear | 372 |
| A ship without fighters, and little money | 1100 |
| A ship whose fighters were changed before | 290 |
| A ship with fighters that the player has no blueprint of, before ours kept them | 273 |

State and geometry are the same in every pass. After Finish and Back, the variables and tables are the same. Sounds were compared
in five of the recordings, and are the same. The pictures are the same except for the last copy before the scene changes, as in
all scenes, and for some single ones when the model changes: the original can already have the texture of the new one while it
draws the old one. Ours does not copy that.

The recordings start in state 7 of `save-1`, with money added. The probe is

    exec 0x020ece10
    exec 0x020ed450
    show 0x027e0060 0x100
    show 0x027e39f0 0x164
    show 0x020f3860 0x48
