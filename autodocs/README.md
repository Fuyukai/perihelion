# Automatic documentation

| Document | Contents |
|---|---|
| [next.md](next.md) | Where to continue, and what is open |
| [ci.md](ci.md) | What CI checks and builds, and how to make a release |
| [performance-plan.md](performance-plan.md) | What was done to make pictures faster, what it gained, and how turbo works |
| [story-debugger.md](story-debugger.md) | The debugger that explains choices and side content: the plan, what is known, and what could come later |
| [script-engine.md](script-engine.md) | How scripts work, and how our interpreter was checked |
| [script-source.md](script-source.md) | The scripts as files that can be annotated, changed, and compiled: the notation, and how it was checked |
| [script-fixes.md](script-fixes.md) | Fixes for bugs in the scripts themselves, for the port and for a patched ROM: how they work, and how they were checked |
| [entry-points.md](entry-points.md) | Which scripts the program itself starts, from where, and when |
| [dialogue.md](dialogue.md) | How the dialogue scene works, and how ours was checked |
| [star-map.md](star-map.md) | How the star map works, and how ours was checked |
| [void-gates.md](void-gates.md) | How the map of the galaxy works, which void gates open, and how ours was checked |
| [voyage.md](voyage.md) | How voyages and films work, and how ours were checked |
| [space-port.md](space-port.md) | How the space port works, and how ours was checked |
| [films.md](films.md) | How the logos and films work, the sound in films, and how ours were checked |
| [title.md](title.md) | How the title screen works, and how ours was checked |
| [encounter.md](encounter.md) | How the screen before a battle works, and how ours was checked |
| [battle.md](battle.md) | How the battle works, and how ours was checked |
| [battle-ai.md](battle-ai.md) | How the enemy decides, in battles and melees |
| [results.md](results.md) | How the screen after a battle works, and how ours was checked |
| [title-menu.md](title-menu.md) | How the title menu works, and how ours was checked |
| [settings.md](settings.md) | How the settings work, and how ours were checked |
| [help.md](help.md) | How the help works, and how ours was checked |
| [ranking.md](ranking.md) | How the ranking of fleets works, and how ours was checked |
| [progress.md](progress.md) | How the overview of the player's progress works, and how ours was checked |
| [database.md](database.md) | How the database works, and how ours was checked |
| [shipyard.md](shipyard.md) | How the shipyard works, and how ours was checked |
| [formation.md](formation.md) | How the screen for arranging the fleet works, and how ours was checked |
| [crew.md](crew.md) | How the screen for giving people posts works, and how ours was checked |
| [modules.md](modules.md) | How the screen for building modules into a ship works, and how ours was checked |
| [weapons.md](weapons.md) | How the screen for changing the weapons of a ship works, and how ours was checked |
| [fighters.md](fighters.md) | How the screen for changing the fighters of a ship works, and how ours was checked |
| [blueprints.md](blueprints.md) | How the shop for blueprints works, and how ours was checked |
| [saving.md](saving.md) | How saving works, what a save contains, and how ours was checked |
| [cutscenes.md](cutscenes.md) | How cutscenes and their effects work, and how ours were checked |
| [original-bugs.md](original-bugs.md) | Bugs and oddities of the original, for readers |
| [sound.md](sound.md) | How music, effects, and recordings play, what asks for them, and how ours were checked |
| [rendering.md](rendering.md) | How pictures are drawn, and how the renderer was checked |
| [sharpness.md](sharpness.md) | How scenes are drawn by the graphics card in the size of the window |
| [smoothness.md](smoothness.md) | How pictures are drawn between the steps of the original, at any refresh rate |
| [scenes.md](scenes.md) | Which scenes run, how they start their scripts, and what is missing |
| [debugger.md](debugger.md) | How the game is played in the window, how the debugger keeps history, and what it shows of the state and of the models and pictures in the ROM |
| [snapshots.md](snapshots.md) | Our save states: what is in them, where they are kept, and how they were checked |
| [cheats.md](cheats.md) | The hidden cheats, what they change, and how they were checked |
| [browser.md](browser.md) | How the game runs in a browser, next to the debugger |
| [windows.md](windows.md) | How the game is built for Windows, its icon, and what was checked |
| [save-states.md](save-states.md) | Reading melonDS save states as reference data |
| [memory.md](memory.md) | How the original fills its memory, how much is free in each scene, and what the largest blocks hold |
| [tools/digest](tools/digest/compare.sh) | Tells whether a change alters any scene, by comparing with an earlier commit. Also measures smoothness and speed |
| [tools/digest/src/bin/pages.rs](tools/digest/src/bin/pages.rs) | Plays every segment, lists the pages with text that the original shows off the screen, and checks that ours does not |
| [tools/digest/wasm.sh](tools/digest/wasm.sh) | Tells whether the game behaves the same in WebAssembly |
| [tools/digest/src/bin/states.rs](tools/digest/src/bin/states.rs) | Checks that the game goes on from a save state as if nothing had happened |
| [tools/sharp](tools/sharp/src/main.rs) | Draws every scene with both renderers, and compares the pictures |
| [tools/circles.py](tools/circles.py) | Goes round in scripts that call each other, in the original, and counts the entries on the stack of callers |
| [tools/fix_check.py](tools/fix_check.py) | Runs the segments that the script fixes change in the original interpreter, and prints what they do |
| [tools/balance_check.py](tools/balance_check.py) | Runs the rules that the balance fixes change in the original interpreter, for both sides of a battle and for a voyage |
| [tools/disassemble.py](tools/disassemble.py) | Disassembles functions from the memory of a save state |
| [tools/heap.py](tools/heap.py) | Shows how full the original's heap is in save states |
| [tools/page_sizes.py](tools/page_sizes.py) | Counts how much buffer each page of dialogue needs |
| [tools/fold.py](tools/fold.py) | Turns disassembly into short statements, also where Ghidra fails |
| [tools/upgrade_state.py](tools/upgrade_state.py) | Converts old save states for melonDS 1.1 |
| [tools/drive_page.py](tools/drive_page.py) | Tries the debugger page in a browser |
| [tools/melon](tools/melon/README.md) | Runs the original in melonDS from a script: screenshots, memory, traces |
| [tools/bug_check.py](tools/bug_check.py) | Shows bugs of the battle and of two talks in the original interpreter |
| [tools/script_reach.py](tools/script_reach.py) | Finds parts of the scripts that nothing in the story leads to, and places where a script may stop without a way on |
| [tools/script_sides.py](tools/script_sides.py) | Compares the scripts of a battle that exist for the player and for the enemy |
| [tools/script_reuse.py](tools/script_reuse.py) | Finds variables that a called script overwrites while its caller still needs them, and sums that nothing sets back |
| [tools/script_model.py](tools/script_model.py) | Reads all scripts for the three searches above |
| [tools/index_check.py](tools/index_check.py) | Compares the index of the scripts with a text search of their listings |
| [tools/source_check.py](tools/source_check.py) | Compares the scripts in the form of programs with their listings |
| [tools/source_variants.py](tools/source_variants.py) | Checks that scripts with random branches survive being decompiled and compiled |
| [tools/windows.sh](tools/windows.sh) | Builds the game for 64-bit Windows |
| [tools/quest_check.py](tools/quest_check.py) | Checks the list of quests against the scripts, and finds blueprints and crew that it leaves out |
| [tools/outlook_check.py](tools/outlook_check.py) | Compares what options are said to change with what then runs |
| [tools/script_oracle.py](tools/script_oracle.py) | Runs the original interpreter for comparison |
| [tools/battle_trace.py](tools/battle_trace.py) | Condenses a trace of the original's battle |
| [tools/config_trace.py](tools/config_trace.py) | Condenses a trace of the original's settings |
| [tools/help_trace.py](tools/help_trace.py) | Condenses a trace of the original's help |
| [tools/ranking_trace.py](tools/ranking_trace.py) | Condenses a trace of the original's ranking of fleets |
| [tools/status_trace.py](tools/status_trace.py) | Condenses a trace of the original's overview of the player's progress |
| [tools/crew_trace.py](tools/crew_trace.py) | Condenses a trace of the original's screen for giving people posts |
| [tools/encounter_trace.py](tools/encounter_trace.py) | Condenses a trace of the original's screen before a battle |
| [tools/formation_trace.py](tools/formation_trace.py) | Condenses a trace of the original's screen for arranging the fleet |
| [tools/gates_trace.py](tools/gates_trace.py) | Condenses a trace of the original's map of the galaxy |
| [tools/library_trace.py](tools/library_trace.py) | Condenses a trace of the original's database |
| [tools/menu_trace.py](tools/menu_trace.py) | Condenses a trace of the original's title menu |
| [tools/map_trace.py](tools/map_trace.py) | Condenses a trace of the original's star map |
| [tools/modules_trace.py](tools/modules_trace.py) | Condenses a trace of the original's screen for building modules into a ship |
| [tools/weapons_trace.py](tools/weapons_trace.py) | Condenses a trace of the original's screen for changing the weapons of a ship |
| [tools/fighters_trace.py](tools/fighters_trace.py) | Condenses a trace of the original's screen for changing the fighters of a ship |
| [tools/navi_trace.py](tools/navi_trace.py) | Condenses a trace of the original's voyage scene |
| [tools/pictures.py](tools/pictures.py) | Compares pictures of a scene with screenshots |
| [tools/plan_trace.py](tools/plan_trace.py) | Condenses a trace of the original's shop for blueprints |
| [tools/port_trace.py](tools/port_trace.py) | Condenses a trace of the original's space port |
| [tools/results_trace.py](tools/results_trace.py) | Condenses a trace of the original's screen after a battle |
| [tools/save_trace.py](tools/save_trace.py) | Condenses a trace of the original's list of saves |
| [tools/shipmenu_trace.py](tools/shipmenu_trace.py) | Condenses a trace of the original's shipyard |
| [tools/sound_compare.py](tools/sound_compare.py) | Compares what the sound channels do |
| [tools/sound_trace.py](tools/sound_trace.py) | Condenses a trace of the sounds that the original asks for |
| [tools/text_trace.py](tools/text_trace.py) | Condenses a trace of the original's dialogue scene |
| [tools/title_trace.py](tools/title_trace.py) | Condenses a trace of the original's title screen |

## Crates

| Crate | Purpose |
|---|---|
| `app` | The program, `perihelion`: files, the server, and the window on the desktop |
| `debugger` | History of the running game, and the web page |
| `film` | Decodes films |
| `fixed` | Arithmetic with whole numbers, as the game does it |
| `game` | Tables, ships, scenes, and the shared router |
| `gpu` | Draws scenes with the graphics card, at any size |
| `graphics` | Tiles, sprites, and geometry as the DS draws them |
| `patches` | Fixes for bugs in the scripts |
| `rom` | Finds files in the ROM, and replaces them |
| `script` | Script file, commands, interpreter, and listings |
| `sound` | Plays music, effects, and recordings as the DS does |
| `savestate` | Emulated memory from melonDS save states |
| `tool` | Command-line access to scripts, and comparison with the original |
| `view` | Turns the state of a scene into pictures |
| `web` | The game in a web page |
| `window` | What is in the window, on the desktop and in a browser: screens, input, sound, and options |
