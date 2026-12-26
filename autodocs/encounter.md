# The screen before a battle

The game calls it ENCOUNTER. `Encounter` in `perihelion-game` holds its state, and `EncounterView` in
`perihelion-view` draws it. In the original it is in overlay 4: it starts at `0x020ed12c`, its main
loop is `0x020ed7c4` in `0x020ed5a0`, and it ends at `0x020ee7a0`.

## What happens

- It runs script `0x155`. If `PS_SKIP_ENCOUNT` (1335) is 1 then, GAME follows at once. The first battle
  of a new game does this, so the screen does not appear there.
- Only touch works. `F000.hit` has 1 for Escape and 2 for Battle.
- Escape works if `IPT_CANT_LEAVE` (1491) of party row 5 is 0. It runs `0x189`, which chooses the music
  and mostly leads to NAVI, or to MAP3 in one part of the story.
- Battle leads to GAME.
- The direction keys change values that nothing uses.

## What is shown

`F000BG1` has the labels:

| Animation | Meaning |
|---|---|
| 0, 1, 2 | Escape: ready, pressed, not possible |
| 3, 4 | Battle: ready, pressed |
| 6 | "No Escape" |
| 7 | "No Melee", if `IPT_CANT_HB` (1490) is 1 and variable 829 is not 0 |
| 8, 9 | decoration |

`F000BG2` is the frame. The commander is text `IPT_NAME_ENEMY` (1549) + 18 (`crates/script/names/commanders.json`), and the ships are the texts from
268 on. The upper screen has only the 3D picture and the glints.

## The two displays

`EncounterScenes` (2060) chooses what the fleet does. Lenses, light, and glints are those of
[title.md](title.md).

- **0: a camera path.** The path is `CAM%05d`, 40500 plus the ID of the flagship. The fleet waits at x 0, 28000,
  -28000, 56000, and -56000. The camera moves only in passes of the upper screen. Time runs from 1 to 899, is 0
  for one step, in which the view stays, and starts again.
- **Otherwise: the flight of the title screen**, with the fleet at x 0, -20000, 20000, -40000, and 40000. It
  moves in the passes of both screens. Ships 1 to 4 drift by a random step, -20 to 79, -75 to 74, or
  -100 to 49 depending on the shot. The drift starts again with the first shot.

Ships of the same type each have their own texture.

## What is random

1. 400 for 100 specks of dust, which this screen never draws.
2. Four for the angles, and four for the drift, whichever display is chosen.
3. In each pass, 18 or 19 for the glints, and 6 while the copies of the screen are white.

## Sound

Effect 7 plays from the start. On leaving, effect `0x14` plays and the recording stops. Once the
curtain is closed, effect 7 fades over 20 and effect 29 stops.

## How it was checked

| Recording | Passes | What it shows |
|---|---|---|
| Enemy 30 | 1895 | the camera path, more than twice around, and Battle |
| Enemy 26, five ships | 234 | "No Escape", "No Melee", a tap on the disabled button, keys |
| Enemy 192 | 2637 | the flight with all shots, and Escape |
| Enemy 171, flagship 136 | 202 | a camera path with a model that is not in the middle |
| The same | 250 | the same in flight, and Escape |
| Enemy 12, from NAVI | 386 | a battle met on a voyage, and Escape |

The first five started from TEXT, with the enemy and the display set in memory. State, random numbers,
geometry commands, pictures, and what is to be heard are the same in every pass, except for

- the commands of the first pass of a flight, which use the camera of the scene before. The curtain is
  closed then.
- the second picture. The search for white spots reads a copy that is still left over in memory, so the
  original can show a few glints. The curtain hides nearly all of it.
- the random numbers after NAVI, from the third pass on. NAVI leaves a picture where the
  other scenes leave white, so the original uses 18 numbers there instead of 6. Glints are then in other
  places. State and geometry stay the same.
- the last copy before the scene changes, as in all scenes.

The probe for a recording is

    exec 0x020ed12c
    exec 0x020ed7c4
    show 0x020d6034 0x30
    show 0x02074134 0x18
    show 0x027e0060 0x17c
    show 0x027e3a00 0x200
    show 0x020dbaa0 4

[tools/encounter_trace.py](tools/encounter_trace.py) condenses it, and `perihelion-tool encounter` replays that.

To see the screen without playing up to it, run group `0x360` from a dialogue scene in the debugger.
