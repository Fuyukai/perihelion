# The database

The game calls the scene LIBRARY. `Library` in `perihelion-game` holds its state, and
`LibraryView` in `perihelion-view` draws it. In the original it is in overlay 1: it starts at
`0x020ef04c`, and its main loop is `0x020ef3b8`. The title menu opens it with one of four
categories, and so do the script routes 18 to 21.

## The list

| Category | Table | Seen if this is not 0 | Order |
|---|---|---|---|
| 0, ships | Ship | variable 585 | length (240), longest first |
| 1, fighters | Cv | 584 | length (1054), longest first |
| 2, people | Character | 589 | variable 310, lowest first |
| 3, places | Ss | 183 | row, last first |

- The first row of each table does not count, and neither do the last two ships.
- The share is `seen * 100 / rows`, but at least 1.
- Sorting is a quicksort that does not keep the order of equal records. The pivot is at
  `count * 44 / 64`, from the size of a record. `sort` in `library.rs` leaves them in the same order.
- The list has at least five rows, some of which can be empty.
- It scrolls like that of SAVE; `Scroller` serves both. Neither this nor choosing a row waits for the
  scene to appear. The buttons do.

## What can be done

- Holding L or R moves a model away or closer. A model turns faster for a while when it is chosen.
- Info remembers the row and the place in the list, and opens a text in TEXT. There is one script
  group for every 30 records; segment `n` of it is about the `n`th. All 400 texts lead back to LIBRARY.
- Back forgets the row and the place, and leads to the title menu, which opens with its database.

| Address | Contents | Ours, in `World` |
|---|---|---|
| `0x020dbad4` | Category | `category` |
| `0x020dba80`, `0x020dba90` | Row and place in each category | `bookmarks` |
| `0x020dba7c` | Segment with which TEXT starts, or -1 | `next_segment` |
| `0x020dba74` | 1 from Info until Back | `shows_record` |

While `0x020dba74` is 1, TEXT repeats the cutscene of the lower screen when it reaches its last key.
Texts about places need this after 1,500 steps.

## The screens

- Above: `ZA000BG2` with animations 0 and 8, mixed as 10/16 of itself with all of what is behind it;
  the name and the values from `ZA00nBG3`; and space, the model `A010`.
- Below: `ZA000BG1` with the buttons (14 to 17), the category (`0x15 + n`), the share, and the signs
  `0x1d` and `0x1e`; the list from `ZA00nBG3`, whose lower half it is; and the knob from `ZA000OBJ`.
- Buttons and signs on `ZA000BG1` show one pass late.
- Ships are `S%03d`, scaled to about the same size, with lights whose colours change. Fighters are `R%03d`.
  The model is missing in the first picture after a change, because the original loads it then.
- People have `FACE%03dBG`, by the number in variable 315, and places `ZA%03d`. Their tiles
  and colours replace the first ones of `ZA00nBG3`.
- This is the only scene so far with lines around polygons. See [rendering.md](rendering.md).

## How it was checked

Seven recordings cover all four categories, a list with fewer than five records, scrolling with
buttons and the knob, zooming, both buttons, and a remembered place. All 1,232 passes have the
same state and geometry commands. The pictures are the same, except for the last copy before the
scene changes, as in all scenes. After Info and after Back, the variables and tables are the same, except
for `PM_BGM_NOW`, which waits for audio.

The texts of a person, a ship, and a place were followed from LIBRARY into TEXT, with the same
result. One recording of a place runs until after its cutscene repeats.

The probe for a recording is

    exec 0x020ef04c
    exec 0x020efa60
    show 0x027e0060 0x17c
    show 0x027e3a00 0x200
    show 0x020f2200 0x48
    show 0x020dba80 0x60

[tools/library_trace.py](tools/library_trace.py) condenses it, and `perihelion-tool library` replays that.
For the texts, use the probe of [dialogue.md](dialogue.md), and `perihelion-tool dialogue --repeats`.
