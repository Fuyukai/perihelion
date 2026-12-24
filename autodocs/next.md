# Where to continue

Last updated 2026-12-24. The script debugger works and has been tried by the
owner. TITLE, TITMENU, TEXT, MAP3, NAVI,
SPACEPORT, SAVE, CONFIG, LIBRARY, and ENCOUNTER play in a window, and the page follows them. GAME can be
played, but most of it is not drawn yet.

## TEXT scene

- Layout, timed reveal, and choices run, and match the original on every pass that
  was compared. See [dialogue.md](dialogue.md).
- The 3D renderer matches melonDS on recorded commands. See [rendering.md](rendering.md).
- Cutscenes in 3D and their effects match the original. See [cutscenes.md](cutscenes.md).
- Whole frames of both screens match, from the fade in to the fade out.
- The window and the page share one session. See [debugger.md](debugger.md).
- Save states 2, 4, and 6 are paused in TEXT, at segments 5195, 7994, and 5201. New
  Game reaches 7994 first, which makes state 4 a good first comparison.
- Reference images and traces come from [tools/melon](tools/melon/README.md).

Still open in it:

- Pass 207 of segment 159 is unexplained.

## MAP3 scene

It matches the original in five recordings. See [star-map.md](star-map.md). Still open:

- The smooth mode adds no pictures between those of the original here.
- The debugger shows places by number, because their names exist only as models.

## NAVI scene

It matches the original in six recordings. See [voyage.md](voyage.md). Still open:

- The smooth mode adds no pictures between those of the original here.
- Regions other than the first, and arrival at the end of a route, have not been compared.
- The history of the debugger grows by about 25 MB per minute while travelling, because the travel
  script runs so often.

## SPACEPORT scene

It matches the original in seven recordings. See [space-port.md](space-port.md). Still open:

- The smooth mode adds no pictures between those of the original here.
- The views after some scenes that do not run yet are assumed.

## SAVE scene

It matches the original in five recordings. See [saving.md](saving.md). Still open:

- A save at place `0x1cf`, where finished games are saved, has not been compared.

## TITLE scene

It matches the original in three recordings. See [title.md](title.md). Still open:

- The films of MOVIE do not play.
- The smooth mode adds no pictures between those of the original here.

## TITMENU scene

It matches the original in seven recordings. See [title-menu.md](title-menu.md). Still open:

- The smooth mode adds no pictures between those of the original here.

## CONFIG scene

It matches the original in two recordings. See [settings.md](settings.md).

## LIBRARY scene

It matches the original in seven recordings. See [database.md](database.md). Still open:

- The smooth mode adds no pictures between those of the original here.
- The debugger shows records by number, because most of their names exist only as pictures.

## ENCOUNTER scene

It matches the original in six recordings. See [encounter.md](encounter.md). Still open:

- After NAVI the glints differ, because of a picture that NAVI leaves in memory.
- The smooth mode adds no pictures between those of the original here.

## GAME scene

Its rules, input, labels, and ways out match the original in fourteen recordings. See [battle.md](battle.md). Still open:

- Parts 2 to 4: the views, attacks, and melee.
- The history of the debugger grows by 30 steps per second.

## Sound

Music, effects, and recordings match the original, and so does when the scenes ask for them.
See [sound.md](sound.md). Still open:

- The sound of films is not read.
- The voices of the crew, which only battles have.
- Scenes that do not run yet are silent, except for their music.

## Rendering

There is one software renderer with the accuracy of the DS, compared pixel for pixel at
its own size. An option to draw larger is still to come. A pass of segment 4160 takes
about 6 ms in a release build, and 9 ms in a debug build.

## After that

The rest of the battle comes next: parts 2 to 4 of GAME in [battle.md](battle.md), then RESULT. What a battle
brings in is counted by RESULT, so until then the money and the fame at the first space port can be wrong.

Then SHIPMENU, FORMATION, and the other scenes that a space port opens, which are easier to try with
battles; MAP4; rendering controls in egui.

## Also open

- GAME and RESULT use the search for white spots that
  [title.md](title.md) describes.
- RESULT runs its script after a defeat, but has not been compared with the original.
- NAVI's scripts expect a caller. Run by hand, they can go around forever at segment 0,
  which the debugger stops after 200,000 segments.
- The run from New Game to MAP3 has not been compared step by step with the
  original.
- Native effects that are missing are listed in [scenes.md](scenes.md).

## Working notes

- GDB crashes the stub in melonDS. `tsukikage`, in `perihelion-docs`, talks to it on
  port 3333 instead.
- [tools/drive_page.py](tools/drive_page.py) tries the debugger page in Chromium.
