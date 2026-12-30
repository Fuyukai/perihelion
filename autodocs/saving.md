# Saving

The game calls the list of saves SAVE. `SaveScreen` in `perihelion-game` holds its state,
`Card` the saves, and `SavesView` in `perihelion-view` draws it.

## The card

The original has 256 KB of flash memory. Our file holds the same bytes, so a `.sav` file from
melonDS works as ours, and the other way round. Anything after the first 256 KB stays as it is.

| Offset | Contents |
|---|---|
| `0` | Progress that all saves share, `0x358` bytes, named `###SPACE SYS###` |
| `0x358 + n * 0xaa1c` | Slot `n`, named `###SPACESHIP###`. Slot 5 is written at departure |

- A slot starts with its name, two checksums (`0x10` for the summary, `0x14` for everything from
  `0x18`), and the summary: seconds played, chapter, place, and kind. `card.rs` lists the rest:
  ships, variables, and the columns of ten tables that can change.
- The checksum is a CRC of eight bits with the polynomial 7, stored in 32 bits. One damaged save
  in 256 passes for an intact one, so that nothing in a slot can be trusted.
- The progress holds settings, and what was ever seen. It is written along with every slot.
- Where the game stands is not saved. Loading runs `0x21d`, which leads to the space port.

## Errands

| `0x020dbaf4` | Errand | Afterwards |
|---|---|---|
| 0 | Save | `0x61`, System panel |
| 1 | Load | `0x21d`, System panel |

- `0x020dbaf8` is 0 when the list opens from the title. Back then leads to TITMENU.
- Entering runs `0x48` for each of the player's ships.
- If `PS_2ND_INIT` (241) is 1, the game is finished. The player cannot go back without saving,
  and leaving resets the program. Loading such a save starts a new game with `0x1d6`, which keeps
  the crew and four variables. Its route leads to TEXT, so the list closes while "Loading..." slides away,
  and the space port never opens.
- The game is restored, and its music starts, in the first pass in which "Loading..." has arrived. The
  original does all of it there (`0x02049920`), the script of a new game included.
- A save at place `0x1cf` can only be loaded from the title.

## The screen

- Back and Save or Load react to a tap. In questions, a touch that is merely held is enough.
  Only a tap on the knob starts to drag it; elsewhere on its bar, the list moves by itself.
- Buttons show that they are pressed for 10 passes. This goes on while a notice arrives.
- Each screen has its own sprites, which age only when that screen is drawn. The ring in
  "Saving..." and the sign at departure therefore turn half as fast as animations of planes.
- The light is set once, before the camera turns anything.
- Writing takes 540 passes in melonDS. Ours takes as long as the notice needs to arrive.

## At departure

If `0x1cb` sets `PS_SAVE_PERMIT` (1336), the space port saves to slot 5 before it runs `0x1a4`.
The script does so if `PB_A_SAVE_CNF` (1743), the setting for it, is 1, and `MS_PATTERN` and bits 12
and 13 of `MS_DISP_PARAM` are not 0 at the place.

## Our file

`--save FILE` or `PERIHELION_SAVE` names it. Otherwise it is `perihelion/perihelion.sav` in
`$XDG_DATA_HOME`, or in `~/.local/share` (`%LOCALAPPDATA%` on Windows, `~/Library/Application Support` on macOS,
where the options are too; `cargo check --target aarch64-apple-darwin` passes, but nobody has run it there). The window writes it whenever the card changes, to a
new file that then replaces the old one. With `--headless` nothing is written.

Each moment in the debugger's history has the card as it was then. The file has the latest
contents of each slot, so that going back in the history undoes no save.

## More slots

The card is full with six slots. Slots 6 to 30 are therefore in a second file, named like the first with `.more` at the
end, and `perihelion.sav` keeps the format of the original. The second file holds 25 slots of `0xaa1c` bytes, one
after the other, in the same format as on the card. The progress on the card serves them as well.

- The player sees slots 0 to 4 as files 1 to 5, and slots 6 to 30 as files 6 to 30 (`file_number`). The automatic save,
  slot 5, stays last in the list (`SaveScreen::order`).
- "More save slots" in the options turns them off (`World::has_more_slots`), from the next time on that the list
  opens. The list is then the original's, and the second file stays as it is. `World` starts with it off, so that
  tools and comparisons see the original.
- The game has no pictures for the numbers from 6 on. `file_label.rs` draws them in the colours of its own.

## Comparison with the original

```text
exec 0x020f1df8
exec 0x020f2110
show 0x020f4040 0x20
show 0x027e0060 0x17c
show 0x020dbaf4 0x10
show 0x027e3a00 0x200
```

This probe for [tools/melon](tools/melon/README.md) starts from a save state made before
`0x020f1df8`, where the scene begins.

```text
save_trace.py raw > trace
perihelion-tool saves begin.ml trace --recording g --delay 540 --pictures ours > replayed
diff trace replayed
pictures.py compare raw ours shots/s FIRST
```

`--delay` is the number of passes that the original needed for its card. It is 0 for loading.
With `--after STATE`, variables, tables, and the card are compared with a save state from after
the scene.

On 2026-12-24, five recordings with 2,707 passes matched in state, geometry, and pictures,
except for the copy of the last picture before another scene opens. They cover scrolling, saving
to an empty and to a used slot, refusing, loading a damaged and an intact save, and Back at the
title. Afterwards, variables and tables were equal, and the cards differed only in the seconds
played and their checksums. A departure with a save, of 633 passes, matched as well.

Saves with random damage but valid checksums were loaded about 990 times, and played on with random
input. Two problems showed up, and are solved: scripts that go around forever now stop with a
fault, and the clipping of polygons no longer overflows.

Later that day, three more recordings of loading, with 2,069 passes, matched in state, geometry, and
sounds: an ordinary save, one without music, and one of a finished game. The variables, tables,
and card were equal after the first and the last. The finished game was made by setting
`PS_2ND_INIT` before saving.

A save from another copy of the game, 25 hours into the story, loads as in the original as well: 579 passes,
and then the variables, tables, and card.

Not compared: a save at place `0x1cf`.
