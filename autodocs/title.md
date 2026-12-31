# The title screen

The game calls it TITLE. `Title` in `perihelion-game` holds its state, and `TitleView` in
`perihelion-view` draws it. In the original it is in overlay 5: it starts at `0x020eef20`, and its
main loop is `0x020ef508`.

## What happens

- A tap, A, or Start leads to TITMENU, with effect `0x14`.
- After 1801 passes a film starts (MOVIE). It is 15,001 if `PB_CLEAR_FG` (1744) is 2, because
  recording 119 plays then in place of music 15.
- Nothing works, and no time passes, until the white curtain is open.

The film is the opening, which goes back to TITLE. See [films.md](films.md).

## What is random

The original starts its random numbers from the number of pictures since boot. Ours go on from where
they were, and start from the clock of the computer. They are used in this order:

1. Four for each of 100 specks of dust: three coordinates, and one that nothing uses.
2. The region of space, but only if `PB_CLEAR_FG` is not 0. Otherwise it is region 1.
3. The ship, out of those that the database shows (column of variable 585).
4. Two for each angle of the camera: 12 bits, and one of three quarters of a turn.
5. In each pass, 18 or 19 for the glints.

## The flight

- Length, width, and height come from the table of models, in the columns of variables 619 to 621,
  times 16. The camera looks at the middle of where the ship is after a tenth of its length, from as
  far away as width and height together.
- In each pass the ship flies a thousandth of 1.1 times its length. After 375 steps and after 750 the
  camera jumps to another side, and after 1250 everything starts again with new angles.
- The camera turns by 3 in each pass of the first shot, and by 15 or 50 in the others. The direction
  depends on the quarter that it is in.
- What is far away is drawn before the camera moves, so it is one pass behind.
- In the third shot, the pitch can be so close to `0xc000` that the original shows nothing. Ours does. See
  [original-bugs.md](original-bugs.md#the-title-ship-can-vanish-with-all-of-space).
- The dust is the first shape of `E000`, 100 times, facing the camera. It repeats every `0xffff`, so
  there is always some around the ship.
- The prompt is animation 0 of `title.bgd`. It moves along with the passes of both screens.

## Glints

`0x01ff83fc` looks for white spots in a copy of the screen, and puts one of seven sprites from
`debugfont.obd` on each (pictures 64 to 70), blended with 5 and 16 sixteenths. It looks at every
eighth row and column, starting at random. The battle scenes use it too, so it is `Glints` in ours. The
flight is `Flight`, and [encounter.md](encounter.md) uses it as well.

- The copy is of the second last picture of the same screen, without the curtain.
- At first the copies are white. The search ends when there are 128 sprites, which is in the fifth row
  then. This cannot be seen through the curtain, but it uses fewer random numbers.

## How it was checked

| Recording | Passes | What it shows |
|---|---|---|
| After boot, with a tap | 410 | the first shot, and the way out |
| After boot, without input | 1834 | all shots, and the film |
| From TITMENU, after a finished game | 1327 | all shots, a ship that moves, another region, the song, Start |

State and random numbers are the same in every pass. In the first and the last, so are the geometry
commands and the pictures, except for

- the commands of the first pass, which use the camera of the scene before. The curtain is closed then.
- the last copy before the scene changes, as in all scenes.
- the highlights of the first, which are black in the original. Ours are always those of the region. See
  [original-bugs.md](original-bugs.md#the-title-ship-only-shines-after-a-trip-to-the-menu).

What is to be heard was compared in the last one. Ours also asks for silence at the start there,
because the tool enters the title twice.

The probe for a recording is

    exec 0x020eef20
    exec 0x020ef508
    show 0x020d6034 0x30
    show 0x02074134 0x18
    show 0x027e0060 0x17c
    show 0x020f28e0 0x30
    show 0x027e3a00 0x200

[tools/title_trace.py](tools/title_trace.py) condenses it, and `perihelion-tool title` replays that.
Replaying a start from boot needs a state from after the card was read.
