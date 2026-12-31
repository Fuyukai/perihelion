# Where to continue

Last updated 2026-12-31. The script debugger works and has been tried by the
owner. LOGO, LOGO2, MOVIE, TITLE, TITMENU, TEXT, MAP3, NAVI,
MAP4, SPACEPORT, SAVE, CONFIG, LIBRARY, ENCOUNTER, GAME, RESULT, SHIPMENU, FORMATION, CHREDIT, SHIPEDIT, WEPEDIT, CVEDIT, STATUS, RANKING, HELPG, and PLAN play in a window, and the page follows them.

## The next phase

A debugger that explains the story: what choices change, and how to get side content. All six steps of
[story-debugger.md](story-debugger.md) are done. What could come later is listed there.

After that came speed, and a turbo mode. Both are done: [performance-plan.md](performance-plan.md).

Now come fixes for the scripts: [script-fixes.md](script-fixes.md). The unclear bugs are [left as they are](script-fixes.md#left-as-they-are). A later search found
[eleven more](script-fixes.md#found-not-fixed-yet), which wait for a decision.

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

It matches the original in five recordings. See [star-map.md](star-map.md).

## MAP4 scene

It matches the original in eight recordings. See [void-gates.md](void-gates.md). Still open:

- One nearly white picture after coming from the star map is not explained for certain.
- The choices in the debugger show star systems by number. Their names exist only as pictures.

## NAVI scene

It matches the original in six recordings. See [voyage.md](voyage.md). Still open:

- Regions other than the first, and arrival at the end of a route, have not been compared.
- The history of the debugger grows by about 25 MB per minute while travelling, because the travel
  script runs so often.

## SPACEPORT scene

It matches the original in seven recordings. See [space-port.md](space-port.md). Still open:

- The views after some scenes that do not run yet are assumed.

## SAVE scene

It matches the original in five recordings. See [saving.md](saving.md). Still open:

- A save at place `0x1cf`, where finished games are saved, has not been compared.

## TITLE scene

It matches the original in three recordings. See [title.md](title.md).

## LOGO, LOGO2, and MOVIE scenes

They match the original from the moment the console is turned on. See [films.md](films.md).

## TITMENU scene

It matches the original in seven recordings. See [title-menu.md](title-menu.md).

## CONFIG scene

It matches the original in two recordings. See [settings.md](settings.md).

## LIBRARY scene

It matches the original in seven recordings. See [database.md](database.md). Still open:

- The choices in the debugger show records by number. Their names are known now, except for some places.

## ENCOUNTER scene

It matches the original in six recordings. See [encounter.md](encounter.md). Still open:

- After NAVI the glints differ, because of a picture that NAVI leaves in memory.

## GAME scene

It matches the original in its rules, pictures, and sounds. See [battle.md](battle.md). Still open:

- One button that goes out early, and the few other points listed there.
- The history of the debugger grows by 30 steps per second.

## RESULT scene

It matches the original in nine recordings. See [results.md](results.md). Still open:

- Five ships of our own, and a list of several enemies, have not been compared.

## SHIPMENU scene

It matches the original in nine recordings. See [shipyard.md](shipyard.md).

## FORMATION scene

It matches the original in seven recordings. See [formation.md](formation.md).

## CHREDIT scene

It matches the original in eight recordings. See [crew.md](crew.md).

## SHIPEDIT scene

It matches the original in nine recordings, all with one ship. See [modules.md](modules.md).

## WEPEDIT scene

It matches the original in eight recordings. See [weapons.md](weapons.md). Two single pictures differ on purpose, where the
original draws an old model with a new texture.

## CVEDIT scene

It matches the original in ten recordings. See [fighters.md](fighters.md). Single pictures differ for the same reason as on
the screen for weapons.

## STATUS scene

It matches the original in two recordings. See [progress.md](progress.md).

## RANKING scene

It matches the original in four recordings. See [ranking.md](ranking.md).

## HELPG scene

It matches the original in three recordings. See [help.md](help.md).

## PLAN scene

It matches the original in eight recordings. See [blueprints.md](blueprints.md).

## Sound

Music, effects, and recordings match the original, and so does when the scenes ask for them.
See [sound.md](sound.md). Still open:

- The scene for several players is silent, except for its music.

## Rendering

There is a software renderer with the accuracy of the DS, compared pixel for pixel at
its own size. The option "Sharp" draws larger with the graphics card. See [sharpness.md](sharpness.md). Every scene moves as
smoothly as the display can show it. See [smoothness.md](smoothness.md).

## The source of the scripts

The owner wants the scripts as files to annotate and compile again, and to fix script bugs at most. The
game's text stays as it is, apart from typos. Agreed on 2026-12-26, in this order:

1. **Exact round trip.** Done. See [script-source.md](script-source.md).
2. **Annotations.** Done: own names and descriptions for variables, names for their values, labels for segments, and comments. The debugger
   shows them all. Drafts of names for 362 variables and 623 values are on the branch `draft-names` of the files'
   repository, for the owner to confirm. `perihelion-tool edit` is a page for all of this.
3. **Changes.** Not soon: the owner wants to understand every script first. Then, run changed scripts in our engine and in the original. New segments come last, as saves
   and the program might refer to segments by number. Fixes for bugs came earlier, and go another way: [script-fixes.md](script-fixes.md).

## The larger goal

The owner plans a website with everything there is to know about the game, on which it can also be played. It comes after a
first full playthrough.

## After that

Every scene of the game for one player runs. The options that change pictures are in the window.
The game runs on the desktop or in a browser. See [browser.md](browser.md).

## Polish, and later ideas

Asked for by the owner on 2026-12-24. The estimates come from reading the code, not from trials.

1. **A page without the program.** Done. See [browser.md](browser.md).
2. **Sharp pictures on monitors.** The monitor in NAVI and GAME, and the glints, are copies of a screen in the
   original's size. The graphics card makes them now, so the monitor could have more pixels than that.

## Also open

- NAVI's scripts expect a caller. Run by hand, they can go around forever at segment 0. The debugger
  stops as soon as the whole state repeats, or after 50,000 segments. In TEXT, the live game still takes
  about 3 seconds to notice.
- The run from New Game to MAP3 has not been compared step by step with the
  original.
- Native effects that are missing are listed in [scenes.md](scenes.md).

## Working notes

- After a change that should not alter anything, run
  `autodocs/tools/digest/compare.sh REVISION ROM SAVE`, with `save-1` from `perihelion-docs`. It opens every
  scene that runs, and compares pictures, sounds, and state with those of the other commit. Add new scenes to
  `starts` in `src/starts.rs`. It shows that nothing changed, and not that we match the original. The other
  commit has to have `GameView::step`, which came on 2026-12-25.
- Two reviews were worked through on 2026-12-24. Left alone on purpose: the thread for each pair of screens, the
  summaries of the history, and the other findings of `deslop-please` (cycles between modules of a crate, and
  public fields). Flat layers took about a third of a pass, and scripts less than 0.5 ms.

- GDB crashes the stub in melonDS. `tsukikage`, in `perihelion-docs`, talks to it on
  port 3333 instead.
- [tools/drive_page.py](tools/drive_page.py) tries the debugger page in Chromium.
