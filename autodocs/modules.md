# The screen for building modules into a ship

The game calls the scene SHIPEDIT, and the player reaches it from the page Remod of the shipyard. `ModuleEditor` in
`perihelion-game` holds its state, and `ModuleEditorView` in `perihelion-view` draws it. In the original it is in overlay
7: it starts at `0x020ecb40`, and its main loop is in `0x020ecfec`. No scripts run. Both ways out lead to SHIPMENU.

This text and the program call the buttons by what they do. On the screen, Finish is called Back, Back is called Reset,
taking out the chosen module is Clear, and taking out all of them is ClrAll.

Ghidra cannot see through its jump tables. [tools/fold.py](tools/fold.py) can.

## Modules

- A ship has up to 40. Its record has their numbers at `0x34`, and their places at `0xd4`, as `x + 512 * y` in pixels.
- The list has every module with a 2 in the column of variable 222, `IMD_HOLD`: the player has its blueprint.
- The price is `IMD_COST` times the size of the ship. For what the ship had before and has no more, the player gets 80% back.
- A ship has one of each kind at most. Only hangars, quarters, and kind 11 can be there several times. A hangar also needs a
  ship with a catapult.
- A module is good for two things. The amount of the first is ten times the number in the table for effect 10. The upper
  screen multiplies it by the size of the ship for effects 36 to 38.
- Quarters make room for more crew. Kind 36 lowers the crew that the ship needs, to 100 at least.

## The plan

- The plan of the hull is part 1 of the hit map of the ship, in cells of 8 pixels. A cell is 0 outside of the hull, 1 inside,
  2 for the bridge, 3 for the engine, and 4 next to the catapult. `0x80` is added where something stands.
- A bridge needs all of its cells to be 2, and an engine 3. A hangar needs one of its cells to be 4. The others go anywhere inside.
- A module covers some of 3 x 3 cells, in one of eleven shapes.
- What is let go of snaps to the nearest cell if it fits, and stays there loose if not.
- New modules appear loose, each a little further to the right and below.
- Finish needs everything to be in place, a bridge, and an engine. Otherwise the scene only says what is missing.
- Finish writes the modules into the record. Back takes them from the copy that the shipyard made, and also the costs.

## The screens

- The scene starts with the list opening. L and R open it, and close it.
- The list can be narrowed down to one shape or one category. The menu with the shapes and the one with the categories
  replace each other. Closing a menu keeps what was chosen in it, and selects the first row.
- The frame and the menus are uploaded at the end of passes of the upper screen, and the list at the end of those of the lower
  one. So the lower screen shows its buttons one pass late and the list at once, and the upper one the name of the module one
  pass late and the rest at once. `ModuleEditor::labels` is what shows late, and `fresh` what shows at once.
- The list is filled at the start of a pass, but the player chooses later in it. So after a change of the menu, the upper
  screen describes the first module of the old list for one more pass.
- The drawing of a module is one of 55 models: five colours of categories times eleven shapes. The plan has three series
  of them, for loose modules, those in place, and the one that is held.
- The station of the port turns behind the plan all the time, whose background is dark but not opaque. On the lower screen it changes about 40%
  of the pixels, by 4 of 63 steps at most. It takes about 640 of the 700 triangles there. The original
  shows it too: on 2026-12-30 it was seen in melonDS at Hydrus, in brightened screenshots.

## State

| Address | Contents |
|---|---|
| `0x027e0100` | Whether the changes are kept |
| `0x027e0118`, `0x027e010c` | What the changes cost, and what they return |
| `0x027e014c` | How bright the list is, up to 31 |
| `0x020f4960` | Whether a module is held |
| `+ 0x10`, `+ 0x30` | Where the list is, and where it goes |
| `+ 0x20` | The speed of the plan |
| `+ 0x28`, `+ 0x2c` | How many modules there are, and the chosen one |
| `+ 0x34` | The width of the plan |
| `+ 0x48` | The modules, 64 bytes each: a row of the list, then the place, and 0, 1, or 2 for loose, in place, or held |
| `sp + 0x14` | Where the plan is |
| `sp + 0x34`, `0x30`, `0x18` | The question, its answer, and how far it has slid in |
| `sp + 0x38` | The chosen row |
| `sp + 0x40`, `0x3c` | What the list is narrowed down by, and to what. 14 and 11 stand for all |
| `sp + 0x44` | Address of the list, 52 bytes for each module |
| `sp + 0x48` | Address of what the upper screen describes |
| `sp + 0x50` | The menu that is open |
| `sp + 0x54` | What the scene does: 0 the plan, 1 to 3 the list, 4 and 5 a question |

In the main loop, `sp` is `0x027e3a48`.

## How it was checked

| Recording | Passes |
|---|---|
| The list opens | 102 |
| Rows, and the bar beside the list | 338 |
| Both menus, and most of their entries | 564 |
| Adding modules, placing one, and removing one | 658 |
| Picking up, moving, dropping, and dropping where it does not fit | 506 |
| Moving the plan, with buttons and keys | 552 |
| Every question, and Finish | 676 |
| Finish after a removal | 261 |
| Back after changes | 311 |

State, geometry, and pictures are the same in every pass, except for the last copy before the scene changes, as in all scenes.
The sounds are the same too. After Finish and Back, the variables and tables are the same.

The recordings start in state 7 of `save-1`, with money added, and are about one ship. The probe is

    exec 0x020ecfec
    exec 0x020ed850
    show 0x027e0060 0x100
    show 0x027e3a48 0x60
    show 0x020f4960 0xa48
    show LIST 0x2e00

where LIST is the number at `0x027e3a8c` while the scene runs.
