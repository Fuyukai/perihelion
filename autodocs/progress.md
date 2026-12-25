# The overview of the player's progress

The game calls the scene STATUS. `StatusScreen` in `perihelion-game` holds its state, and `StatusView` in
`perihelion-view` draws it. In the original it is in overlay 1: it starts at `0x020ee4c8`, and its main loop is
`0x020ee6bc`. The CTA panel of a space port opens it, after script `0x20d`.

## What it shows

| Line | Where it comes from |
|---|---|
| Name | the ship that is the flagship |
| Level | the average of variable 339's column plus 1, for everybody in the crew; rounded down |
| Money | variables 824 (times 10,000) and 825 |
| Fame | `PC_FAP_DISP` (1772), the copy of the fame that scripts show |
| Battles won, and fled from | variables 578 and 579 |
| Battles against others: won, lost, neither | variables 669, 1078, and 1119 |
| Planets | variable 582 |
| Other things found | variable 254 |
| Distance | variables 583 (times 100,000,000), 580 (times 10,000), and 581 |
| Crew | rows of the table of people with 1 in the column of variable 307 |
| Ships | ship records with a type |
| Blueprints of ships | rows with 2 in the column of variable 418 |
| Blueprints of fighters | rows with 2 in the column of variable 198 |

Nothing changes while it is open. The original counts all of this again in each pass.

## The screen

- The background is that of CONFIG and SAVE. See [settings.md](settings.md).
- One plane, `ST000BG1`, has everything. The lower screen starts at its row 32.
- Animations 0 to 9 are the digits, 121 is the blank, and 127 and 128 are the button.
- `ST000.hit` has 1 for Back. It leads to SPACEPORT, with the CTA panel open.

## How it was checked

One recording is early in the game. The other is at the end, with a different value poked into each variable. All 410 passes
have the same state and geometry commands. The pictures are the same, except for the last copy before the scene changes, as in
all scenes. Back makes the same sound in the same pass.

The probe for a recording is

    exec 0x020ee4c8
    exec 0x020ee6c8
    show 0x027e0060 0x100

[tools/status_trace.py](tools/status_trace.py) condenses it, and `perihelion-tool status` replays that.
