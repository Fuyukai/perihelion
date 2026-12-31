# Debugger

`perihelion [--rom ROM] [--debugger] [--address HOST:PORT] [--save FILE] [--screenshots DIR] [--title] [--debug-print] [--headless | --browser]`
opens the window. With `--debugger` it also serves the debugger, which is one page. Without it, nothing is served, and the game does not
remember what happened (`Start::is_alone`). `--scripts DIR` names the source of the scripts, for the owner's names (see [The names](#the-names)). With `--headless` there is only the page, and nothing plays or is saved.
With `--browser` the game is on a page, next to the debugger if there is one. See [browser.md](browser.md).
Without `--rom`, the first `.nds` file in the current directory is used whose header has the title `INFIN. SPACE` and
whose region is not Japan (`find_rom`). Only the USA version has been tried.
With `--title`, or the option "Skip logos", the game starts at TITLE and not with the logos, as it also does
after Restart. The options of the window are in `Settings` (`crates/window/src/settings.rs`), and are kept in a file
of their own. The game only sees those that concern it, through `Input`. `Session::new` has them all off, so the
tools compare the original's behaviour.

With `--debug-print`, or `PERIHELION_DEBUG_PRINT=1`, the terminal shows what the `no-op` commands of the scripts were probably meant to
print: the script, and its four values with their names. The original skips these commands without reading the values. Each
line appears once, when the step happens. Going back and forth in the history does not repeat it, but another choice prints anew.
The option does nothing with `--browser`.

- `History` keeps a record per step, and a copy of the game every 64 steps. An
  earlier moment is recreated from the nearest copy, by repeating the recorded
  choices. This relies on the game being deterministic.
- The last record has not happened yet. It shows what the next step will do.
- Making a different choice at an earlier moment discards everything after it.
- All of what the page shows is worked out in `view.rs`. The page only draws it.
- Scripts have the same colours and notes on commands as in the [editor](script-source.md#the-editor), from `crates/script/src/highlighting.html`.

`Session::answer` answers these, over HTTP or inside the page:

| Request | Answer |
|---|---|
| `POST /do` with `{"do": "step"}` and the like (`Request`) | The view of the moment |
| `POST /state` with `{"part": "player"}` and the like (`Question`) | A part of the state of the game |
| `GET /progress` | A number that changes when the page has to look again, and whether the game waits for the player |
| `GET /groups` | Numbers and names of all script groups |
| `GET /group/N` | Listing of a group, by decimal number, and what calls it |
| `GET /variable/N` | Where scripts set, check, and use a variable |
| `GET /notes` | The owner's names of variables, with the developers' names, descriptions, and names of values |

## The state of the game

Next to Script, the page has the tabs Changes, Player, Battle, Variables, Tables, Blueprints, Quests, All scripts, and Gallery. V switches between
Script and the last of them. All scripts lists every script group by the first part of its name, and a click opens it. `state.rs` works out what the others show, except for the [Gallery](#gallery). Their numbers can be changed, see below.

- Like the script lines, they show the game after the step.
- "Compared with" picks the earlier moment: before this step, the start of the scene, the start of
  the game, or a moment that was marked. What differs is highlighted, with the old value.
- Only what is on the page is sent, and at most 150 entries of a list. The search narrows it down.
- "Working variables of scripts" are those that start with `VT_`. Changes lists them last.
- The time played is not counted as a change.
- What a scene does as it leaves belongs to the last step. The dialogue scene, for example, clears
  `DUMMY_11` (927) and enters the ships into the party, so the step that sets it shows the ships.
- In Tables, a click on a column shows its value for every row. A click on a variable, anywhere,
  shows where scripts set and check it.

Where the names come from:

- Variables: the header `SpaceShip.h`.
- Columns: scripts keep column numbers in constant variables, so `ColumnNames` looks at which
  constants are used with which table.
- People: the nameplates in the program.
- Script groups, cutscenes, sound effects, and music: translations of the developers' Japanese labels, in
  `crates/script/names`. See below.
- Ships, weapons, modules, fighters, places, and the commanders of enemy fleets: also in `crates/script/names`. The game has
  them only as pictures, from which they were read by eye. The levels of all weapons and modules in it agree
  with the tables. Areas of the star map are not in it.
- Posts: the Edit Crew screen.
- Ships of the player: their records. See [scenes.md](scenes.md).

On 2026-12-25, the changes of each of 1,500 steps from New Game were compared with what the script lines
say. They agreed for all 1,749 commands but one, which is the `DUMMY_11` above.

## Battles

The tab Battle shows both fleets from the end of the preparations before a battle until it is over (`crates/debugger/src/state/battle.rs`). All numbers with an orange
colour can be changed, except the distance.

- The strip is the battlefield, 6000 long. A band is as far as a fleet's radar reaches, and a diamond stands for fighters that are out.
- Tactics tells how the enemy decides, which [battle-ai.md](battle-ai.md) describes. "The plan waits for" lists what the current plan needs. The scripts check the
  range only when the enemy decides, so that line can be up to twelve steps old.
- "If it made a plan now" repeats the arithmetic of group `0x2c5` for all random numbers from 0 to 99. On 2026-12-26 the script ran 1,000 times in a battle with changed weights:
  370 barrages, 115 times normal fire, 262 times fighters, and 253 melees, where the tab expected 390, 130, 240, and 240.
- Flight, Panfilov, and the opponent that only sends fighters have routines of their own, so there is no plan to show.
- Crews, gauges, and orders of a melee appear while there is one.
- What specials do is read from the scripts, since their names are not known. The scripts treat all but the special shot and Last Roar by the number of the skill, in steps of five.
- The first moment of a battle shows some zeros, because the scripts work out speed, radar, and range in its first step.

## Changing the state by hand

A click on a number in Changes, Player, Variables, or Tables, or among the values behind a condition, asks for a new one. `edit.rs` knows
what can be changed (`Target`): variables, cells of tables, posts, and the money, which takes two variables. A name can be typed where numbers stand for something.

- A change happens right before the step that is shown, and belongs to its record in the history (`Record::edits`). So going back and
  forth repeats it. Like a different choice, it replaces what came after.
- The page shows the state after the step. If the step sets the same number, it wins, and the dialog says so.
- The script page lists the changes of a step, with a way to undo each. The outline shows such steps, and "Decision" stops at them.
- A person can have only one post, so giving them another one clears the old one.
- The game goes on from the start of the step, so a text that is on screen starts again.
- A scene may have read a number when it was entered, and shows the new one only the next time.
- What is changed ends up in saves, as if the game had done it. The tables of the ROM do not change.
- Random variables and constants cannot be changed, and neither can ships, apart from the party table that scripts see.

On 2026-12-26, changes at five places in the history, two of them checkpoints, were followed by 70 steps each. Going back through these
showed the same state every time, and undoing the changes brought back the state from before.

## Gallery

The tab Gallery shows what is in the ROM, whatever the game is doing: 3939 models, 1310 textures, 22 sheets of sprites, and 463
backgrounds. `gallery.rs` reads the files, and `gallery.html`, which is added to the end of the page, draws them.
`sculpture.rs` and `cutout.rs` in `crates/graphics` turn the formats of the game into triangles and pictures.

| Request | Answer |
|---|---|
| `GET /gallery` | All files, with names where the scripts or tables have one |
| `GET /model/FILE` | Its surfaces as triangles, its motions, its textures, and the cutscenes that show it |
| `GET /motion/FILE/N` | The matrices of every step of a motion |
| `GET /texture/FILE` | Its picture, its colours, and the models that use it |
| `GET /sprites/FILE`, `GET /background/FILE` | Its pictures, animations, tiles, and colours |

- Models: drag to turn, drag with the right button to move, the wheel to come closer, a double click to reset. Skies are seen
  from inside. A motion can be paused and moved through, and one of two steps starts paused. "Save picture" saves the model with a transparent background. All
  other pictures can be saved with the browser's own menu.
- Models are drawn by WebGL, not by the renderer of the game. The light comes from a fixed direction, and there are no highlights, fog, or
  outlines. So it shows what is in a file, and not exactly what the DS shows.
- The number in front of a motion is its place in the file. All play at 30 steps per second, but a scene can choose otherwise.
- Models `A` and `D` get their textures from the scene, so there is a choice of them. Ten models have no texture file.
- Faces and plans of ships are backgrounds of a single tile. The scene lays out their tiles itself, so they are under "Tiles", with
  a choice of the tiles in a row.
- Transparent pixels show the checks behind them. Pictures of a background that have them clear what was there.
- The up and down arrows go through the list. Other keys that move through the game do nothing here, except the space bar and V.

On 2026-12-26 every file was opened. None failed, and no triangle used a matrix that does not exist. The pictures were looked at for
about 15 files, and not compared with the original.

## Where blueprints come from

The tab Blueprints lists all named ships, fighters, modules, and weapons, with every place in the scripts that hands one over or lets a
shop sell it, and what has to hold on the way. `source.rs` works this out from the script. Nothing in it is written by hand but the names.

- `Script::requirements` finds the branches that every way from the start of a group to the place takes. As long as a group
  has a single caller, those of the caller are added. If several lead there, the page says how many.
- What holds is judged by the state of the game at the moment. For working variables (`VT_`), choices, and cells of tables it is left open.
- Conditions are those checked on the way. What the script changes in between is not followed, and neither is how the player gets to its start.
- Rows that no script gives or sells are marked so. The program could still give them, which has not been looked at.
- On 2026-12-26 it found a source for 117 of 196 ships, all 28 fighters, 234 of 236 modules, and 78 of 128 weapons. The conditions for the ship
  Freedom were compared with the listing by hand. The rest has not been compared with the original.

## Quests

The tab Quests lists side content: jobs, crew, favours, side stories, dungeons, rankings, and the gates of Extra mode. Unlike the blueprints, the list is
written by hand, in `crates/debugger/quests.json`. `quest.rs` compares it with the game.

- A quest has a title, a summary, and stages. A stage has a text and the places in the scripts where it happens, as a group and a position in it.
  `"or": true` marks a stage that happens instead of the one before.
- `sets` is the command there that records the stage, exactly as listings show it. A stage counts as done if the value is there now, or a higher
  one that a later stage sets. Where that leaves open which of several ways was taken, nothing is marked. So an unmarked stage may still have happened.
- What a stage needs is worked out from the script, as for blueprints. The page folds it and says how many conditions do not hold now.
- A card is green once all conditions of the next stage are met at one of its places (`standing`). Choices do not count as conditions, but an unknown one keeps
  the card from being green. The next stage is the first one after the last that is done. If that leaves no record, the ones after it count too, up to the first that does.
  Whether the player can get to the place is not checked, so a few cards are green at the very start of the game.
- A card has a check mark once the last stage is done.
- The texts were written from the listings, and each was read next to its script on 2026-12-26. None of it was tried in the original.
- [tools/quest_check.py](tools/quest_check.py) checks every place and command against the ROM. It also lists blueprints that events hand over and
  crew that no quest mentions. On 2026-12-26 the only ones left were 8 people who join as part of the main story. It does not look for side content that gives neither.
- The list was made with the American ROM. In another version, places that do not exist are left out, and commands that differ mark nothing.

## Reading a script

A script opens in two halves. On the left is the group as a program (`Source` in `crates/script/src/source.rs`), and on the right are its segments as they
are (`Listing`). A click on a number shows that segment on both sides. "Hide segments" leaves only the program. `perihelion-tool show --source` prints it too.

- `structure.rs` finds the decisions and loops from the segments that every way to a segment passes. A segment stands where the only way to it starts, or after
  the block in which all ways to it meet.
- What no block can express is `go to +N`. That is 508 times in 151 of the 945 groups.
- Segments that only end the script, such as a lone `return`, are repeated wherever something leads to them. All others are there once.
- `stop` ends the script until the scene runs it again, and `return` goes back to the caller.
- Segments that nothing in the group leads to come at the end. The program may enter them.
- Conditions can be turned around, so that whatever ends early comes first. "makes no difference" marks checks whose outcome changes nothing.
- An "and" in a condition applies to all that follows it. Five conditions have an "or" after it, and now have brackets that say so.
- [tools/source_check.py](tools/source_check.py) reads every program back and compares it with the listing: what each segment does, and where it goes for 60 random sets of
  values. On 2026-12-26 all 945 groups agreed. The listing itself is only as right as our reading of the script file.

## What choices change

Below each option of a choice stands what it changes and other options do not, until the next choice or the end of the
scene. `Script::outlook` in `crates/script/src/outlook.rs` works this out from the script alone.

- Only conditions on the choice itself are decided. For all others both ways are followed, and what then depends on them
  is marked "if other checks allow it".
- Left out are variables that start with `VT_`, those that only one group uses, the party table, and what only steers the display.
- The position in the story is listed apart.
- What comes after the next choice belongs to that choice. An option that matters only then is not found.
- One choice of 954, segment 5163, has too many ways onward to follow, at least without a caller. The page says so for such choices.

Below a comparison that failed stand the places that set its variable so that it could hold. Whether the player can get
there is not checked.

On 2026-12-26, [tools/outlook_check.py](tools/outlook_check.py) made about 430 random choices at about 260 places in each of
two runs. Everything called certain ran, and nothing ran that was only listed for other options. The scripts were run by
hand from a new game, so branches that need a later state were rarely reached.

## Playing

`Session` owns the running game, and both the window and the page use it.

- The window calls `frame` 59.8261 times a second, with the player's input. In dialogue,
  on the star map, on voyages, at space ports, and in the list of saves, that is one pass of the scene, which draws one of the two screens. For each segment
  that ends, the history moves on by one step.
- Scripts of other scenes run through at once, until they need the player or leave.
- When a scene is entered, the shown game is recreated from the history, so the history
  decides if the two ever differ. So every touch that lasts has to give a choice, such as `Choice::Move` for a
  number in the formation. The commands of `perihelion-tool` that replay a trace complain if the choices do not lead to the same
  ships and crew.
- Moving through the history pauses the game. The window then shows that moment as it
  looks once it waits for the player. Playing from there starts the segment anew.
- The page asks for the revision four times a second, and marks the lines on screen.
- Scenes that are not drawn show their name and choices as buttons.
- Keys: Z for A, B for B, Enter for Start, Q for L, W or X for R, A for Y, and the arrows for the
  direction keys. Space is [turbo](performance-plan.md#afterwards-turbo) while it is held, and ` turns it on or off, except while a name is typed.
- The wheel is `Input::wheel`, in rows of a list. `Scroller` handles it for most lists; the chart of the crew, the help,
  the ranking, the star map, the plan of a ship, and the camera in battle have their own code for it. A row of the wheel
  is one notch. `xdotool click 5` counts as two, since winit reports a synthetic button when it goes down and up.
  A click on the lower screen is a touch. While the player [names a ship](shipyard.md#typing-a-name), keys type instead.
- `layout.rs` in `crates/window` places the screens. When the layout changes, the window takes the size that the screens need,
  unless it is maximised. The gap is 92 pixels, about 21 mm on a DS, and gives way before the screens do.
  The original's cameras do not agree on one. From their lenses, the lower picture starts this many pixels below the end of the upper one: 18 for
  the sky behind most menus, 78 for ships on the title screen and in the help, and 92 or 139 in the port.
- F2 or "Screenshot" saves what the screens show, without the bar or menus (`Camera` in `crates/window`). `Painter::expose`
  copies the sharp pictures back from the graphics card, which takes a frame or more, so `Exposure::develop` is asked in every frame.
  The `Keeper` puts the file in its place (`Album` in `crates/app`). On 2026-12-26 a picture taken while the game was paused was the
  same as the window, pixel by pixel. Scenes that are not drawn have no pictures.
- "Free camera" in the options lets the player fly through every 3D scene, also while paused (`Flight` in `crates/window`).
  While the right mouse button is held over a screen, the mouse turns that screen's camera, W, A, S, and D fly, E and Q go up
  and down, the wheel changes the speed, and Shift is faster. The game gets no keys then. A new scene puts both cameras back.
  - `Viewpoint` in `crates/graphics` puts one more matrix between the camera and the lens when a picture is drawn. The game,
    the sounds, and copies of the other screen do not know about it.
  - It is relative to the scene's own camera, and moves along with it. Pause to stand still.
  - What a scene leaves out stays out, and particles still face the scene's camera. Flat pictures stay where they are.
  - The far end of lenses is ignored, or the other side of the sky would be missing. So the preview in SHIPEDIT shows a room that the
    lens hides. Beyond about 409 units the numbers of the hardware end, and polygons are left out.
  - Lenses of the scenes look odd from anywhere else. Where both screens share one camera, the lens of the lower one is shifted, and
    shows what is 44 to 67 degrees below the middle of the view in most menus. What is there is stretched. Battles see ships from
    20 to 40 units away through about 10 degrees, and the sky through 70. "Natural lens" sees everything through 45 degrees, straight
    ahead, in the proportions of the viewport. Both screens then look the same way, and no longer fit together.
  - The cockpit is less than a unit across, so it needs a low speed.

On 2026-12-24, four runs with random input from New Game were compared with the replay
in the history. Every segment ended in the same way, and no variable differed when a
dialogue scene was left.

## The names

Variables and their values can have names of the owner's, from `variables.txt` in the source of the scripts
([script-source.md](script-source.md)), whose comments are shown in the program of a script. The names replace the developers' names on the page. Resting the pointer on one shows the
developers' name, the description, and the values, and the search for variables finds all of these. The quest file keeps the
developers' names (`Session::original`), so it does not depend on that source.

`crates/script/names` has one JSON file for each kind of thing, from its number to its name. They are part of the
program, and `Translations` reads them, so the page, the browser version, and `perihelion-tool` show the same names.
To change a name, edit the file and build again. ` / ` separates the parts of a script group's name, and the first part is its kind.

People, places, and nations have the names of the USA version, and not those of the Japanese labels. They were found like this:

- People: the label and the nameplate of the same character.
- Taverns and other places: the places that the callers of the script check for. If one script serves several places, all are named.
- Nations and organisations: what the dialogue of the same script calls them.

Names for which there was no evidence are still transliterations of the Japanese, such as Ulyal, Bausnaia, Urumbaut,
Muskar, Nesca Jarlane, Navaroff, and Faz Mati, and so are the names of most single stars and ships in cutscenes. Less certain than the rest are Boulog
(Burou), Labico (Lavetta), Hinwald (Highwald), and Irvest (Arvest).

On 2026-12-23, the views of all 2,397 steps from New Game to MAP3 were recorded
while stepping forward, and again while going back. Apart from the moments with a
choice, which look different once it is made, there were no differences.
