# The screen for changing the weapons of a ship

The game calls the scene WEPEDIT, and the player reaches it from the page Remod of the shipyard. `WeaponEditor` in
`perihelion-game` holds its state, and `WeaponEditorView` in `perihelion-view` draws it. In the original it is in overlay
7: it starts at `0x020f0ebc`, and its main loop is in `0x020f11bc`. No scripts run. Both ways out lead to SHIPMENU.

This text and the program call the buttons by what they do. On the screen, Finish is called Back, Back is called Reset,
and emptying the chosen slot is Clear. The list is the same as on [the screen for modules](modules.md): `Drawer` holds it,
and `Sheets` has the pictures around it.

## Slots and weapons

- A ship has up to five slots. Their sizes are columns of the ship table, in the variables 424 down to 420. Its record has
  the weapons at `0x18`: rows of the table of weapons, and -1 or 0 for nothing.
- A slot of size 0 is not there. One of size 1 has a weapon that belongs to the ship: Clear does not work, and Equip looks off.
- The list has the weapons whose blueprints the player has (variable 206), and whose size (404) is one less than that of the
  slot. No weapon with a name has size 0, so the list for a fixed slot is always empty.
- The class comes from the bits of variable 408: `0x40` is class 4, `0x10` is class 3, and else it is the lower four bits.
  The menu narrows the list down to one class.
- For a weapon that the ship had before and has no more, the player gets 80% of its price back.
- While the player chooses for a slot with a new weapon, the price of that one counts as money that they have.

## The screens

- The scene starts with the list closed. L and R open it, and close it.
- The chart compares two weapons: the one in the slot, and the one from the list while that is open. Its corners are fire power
  times shots, accuracy, the nearest distance, and the farthest one. Lines are three flat strips, one in each direction.
- The frame and the menu are uploaded at the end of passes of the upper screen, and the list at the end of those of the lower
  one. Everything about a weapon on the upper screen is on the plane of the list, so it shows one pass late.
- The original draws space for the lower screen too, but shows a plain colour there.
- The list is filled at the start of a pass. After a change of the menu or the slot, the upper screen describes a weapon of
  the old list for one more pass.
- The model of another weapon loads after the old one was drawn once more. It starts without a turn.
- The buttons for Clear beside the slots and beside the list share one label. While one is in use, the other keeps its look.
- The name for nothing covers two cells less than other names, so the last letter of a longer one can stay.

## State

| Address | Contents |
|---|---|
| `0x027e0100` | Whether the changes are kept |
| `0x027e0110`, `0x027e0104` | What the changes cost, and what they return |
| `0x027e014c` | How bright the list is, up to 31 |
| `0x020f4960 + 0x10`, `+ 0x30` | Where the list is, and where it goes |
| `+ 0x18` | The weapon whose model loads next |
| `sp + 0x14`, `0x54`, `0x58` | How far a question has slid in, its answer, and the question |
| `sp + 0x1c` | The chosen slot |
| `sp + 0x4c` | Address of what the upper screen describes |
| `sp + 0x5c` | The chosen row |
| `sp + 0x68`, `0x6c` | The class in the menu, where 5 stands for all, and whether the menu is open |
| `sp + 0x70` | What the scene does: 0 the slots, 1 to 3 the list, 4 and 5 a question |
| `sp + 0xb0` | Sizes of the slots |
| `sp + 0x134` | The slots, 32 bytes each: weapon, whether it is known, name, price, level, size, class, and power |

In the main loop, `sp` is `0x027e3970`.

## How it was checked

| Recording | Passes |
|---|---|
| Nothing happens | 145 |
| Choosing slots, and Clear | 762 |
| Rows, the bar beside the list, and every entry of the menu | 847 |
| Equip and Clear in several slots, with keys | 817 |
| Both questions with no | 583 |
| Finish after changes | 555 |
| Back after changes | 471 |
| A ship with five fixed slots | 639 |

State, geometry, and sounds are the same in every pass. After Finish and Back, the variables and tables are the same.
The pictures are the same except for the last copy before the scene changes, as in all scenes, and for two passes in the third
recording: when a model changes, the original can already have the texture of the new one while it draws the old one. Ours
does not copy that.

The recordings start in state 7 of `save-1`, with money added. The probe is

    exec 0x020f11bc
    exec 0x020f16d8
    show 0x027e0060 0x100
    show 0x027e3970 0x1d8
    show 0x020f4960 0x40
    show 0x0235b3c0 0x2000

where the last address is the list. It is in register 5 in the main loop, and is always this one from that state.
