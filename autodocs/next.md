# Where to continue

Last updated 2026-12-25. The script debugger works and has been tried by the
owner. TITLE, TITMENU, TEXT, MAP3, NAVI,
SPACEPORT, SAVE, CONFIG, LIBRARY, ENCOUNTER, GAME, and RESULT play in a window, and the page follows them.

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

It matches the original in its rules, pictures, and sounds. See [battle.md](battle.md). Still open:

- The smooth mode adds no pictures between those of the original here.
- One button that goes out early, and the few other points listed there.
- The history of the debugger grows by 30 steps per second.

## RESULT scene

It matches the original in nine recordings. See [results.md](results.md). Still open:

- Five ships of our own, and a list of several enemies, have not been compared.
- The smooth mode adds no pictures between those of the original here.

## Sound

Music, effects, and recordings match the original, and so does when the scenes ask for them.
See [sound.md](sound.md). Still open:

- The sound of films is not read.
- Scenes that do not run yet are silent, except for their music.

## Rendering

There is one software renderer with the accuracy of the DS, compared pixel for pixel at
its own size. An option to draw larger is still to come. A pass of segment 4160 takes
about 6 ms in a release build, and 9 ms in a debug build.

## After that

For SHIPMENU, FORMATION, and the module shop, start from the later states in [save-states.md](save-states.md).

The polish below comes next. Then SHIPMENU, FORMATION, and the other scenes that a space port opens, which are easier to try with
battles; MAP4; rendering controls in egui.

## Polish, and later ideas

Asked for by the owner on 2026-12-24. The estimates come from reading the code, not from trials.

Polish, next:

1. **60 pictures per second outside cutscenes** (SPACEPORT, NAVI, MAP3, GAME, and the rest).
   Feasible, a scene at a time. Cutscenes can be asked for a pose between two steps; the other
   scenes only know their last pass. They need the positions of cameras and models of two passes,
   and a picture between them. The rules keep their timing. Cuts, jumps, and models that appear
   must not be blended. NAVI and SPACEPORT are good first ones, and GAME is the hardest, because of
   its particles and cameras. The picture is late by up to one pass.
2. **The state of the game in the debugger**: party, ships, script variables, and tables. Feasible,
   and the easiest of these. `World` and `ScriptState` hold all of it, and every moment in the
   history has its own copy, so the page can also show what changed between two moments. The work is
   in names for the fields, and in search. Only what the page shows should be sent, as tables are large.
   Looking comes first; changing values is a separate decision.

Later:

3. **A wgpu renderer for higher resolutions.** Feasible, and the largest of these. The commands and
   the geometry can stay, and only `raster.rs` needs a counterpart. The rules of the DS for edges,
   fog, translucent polygons, and depth need care in shaders. The software renderer stays as the reference for
   comparisons. The flat layers stay at their own size, or are scaled. The window uses
   `glow` now, and `eframe` can use `wgpu` instead.
4. **The game in the browser, next to the debugger.** Feasible. The crates below `app` and
   `debugger` are plain Rust with little that depends on the system, and `eframe`, `wgpu`, and `cpal` all have
   web versions. To be replaced: files (the player picks a ROM, which stays in the browser, and
   saves go to its storage), the server (the page calls the session directly), and threads. Open
   questions are the speed of the software renderer in WebAssembly, and the memory that the history
   takes. A first trial is to build `game` and `view` for `wasm32-unknown-unknown` and to time a
   pass. It does not need the wgpu renderer.

## Also open

- NAVI's scripts expect a caller. Run by hand, they can go around forever at segment 0,
  which the debugger stops after 200,000 segments.
- The run from New Game to MAP3 has not been compared step by step with the
  original.
- Native effects that are missing are listed in [scenes.md](scenes.md).

## Working notes

- After a change that should not alter anything, run
  `autodocs/tools/digest/compare.sh REVISION ROM SAVE`, with `save-1` from `perihelion-docs`. It opens every
  scene that runs, and compares pictures, sounds, and state with those of the other commit. Add new scenes to
  `starts` in it. It shows that nothing changed, and not that we match the original.
- Two reviews were worked through on 2026-12-24. Left alone on purpose: the thread for each pair of screens, the
  summaries of the history, and the other findings of `deslop-please` (cycles between modules of a crate, and
  public fields). Flat layers took about a third of a pass, and scripts less than 0.5 ms.

- GDB crashes the stub in melonDS. `tsukikage`, in `perihelion-docs`, talks to it on
  port 3333 instead.
- [tools/drive_page.py](tools/drive_page.py) tries the debugger page in Chromium.
