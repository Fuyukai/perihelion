# The screen after a battle

The game calls this scene RESULT. `Results` in `perihelion-game` holds its state, and `ResultsView` in
`perihelion-view` draws it. The code is in overlay 4: start `020ee7f0`, loop `020eee68`, copies to the
hardware `020f01d4`, end `020f03a8`.

## Course

1. Script `0xf8` runs first and gives the rewards. Its exit is ignored.
2. "Victory", "Lose", or "Draw" moves in for 154 steps. A touch anywhere ends this early, also while the
   curtain is still closed. Effect `0x4c` plays at the start of a victory.
3. After a victory or a draw, the rewards show. After a defeat, "Game Over" does.
4. Exit is the only way out. Keys do nothing.
   - After the rewards, script `0x1b0` runs with the port view at 0, and its route decides the next scene.
     Effect 29 stops.
   - After a defeat, the music fades over 20, and the program resets to TITLE.

Some battles of the story never come here. The first battle of a new game goes on to TEXT if it is won.

## Rewards

- Fame, experience, and money are variables 1538, 1539, and 1537, the last times 10. They count up together by
  1/64 of the total in each pass, but at least by 1. The digits change colour when all are done.
- The names of the enemy's ships come from party rows 5 to 9.
- The list has every character for whom column 431 is set, with the level (339) plus 1, six to a page. A row without
  anybody is covered with an empty name, and the first with "NO DATA". The panel has "Lv" in every row.

## Pictures

- The flight is that of the title screen, `Flight`, with the size of the flagship. Every other ship stands
  next to it, at x -20000, 20000, -40000, and 40000. After a defeat the models are `S%03dBR`, with the
  wreckage `A020` among them.
- `Q000BG1` has the panels, for the upper screen in the first 32 rows and for the lower one below. `Q000BG2`
  has the list, and `Q000BG3` what the upper screen says.
- Planes 2 and 3 are copied to the hardware in passes of the upper screen, and plane 1 in those of the lower.
  So the list with its buttons, and the panels of the upper screen, show a pass late.
- Glints are hidden behind the rewards: on the upper screen in x 0 to 254 and y 40 to 167, on the lower one in x 32 to
  247 and y 32 to 167.

## Random numbers

1. Four for each of the 100 specks of dust, of which the last is not used.
2. Two for each angle of the camera, as in TITLE.
3. In each pass, 18 or 19 for the glints, and 6 while the copies of the screen are white.

## How it was checked

| Recording | Passes | What it shows |
|---|---|---|
| Victory | 2773 | all shots, more than twice around, keys |
| Victory, 29 promotions | 219 | both page buttons, also where there is no page |
| The same, touched early | 86 | the outcome cut short |
| The same, a frame later | 87 | rewards that start on the upper screen |
| The same | 406 | all pages, to the last one with five names |
| The same, a frame later | 412 | the same with the other screens |
| Draw | 393 | "Draw" |
| Defeat | 590 | four broken ships |
| Defeat in the first battle | 388 | another region and ship |

The victories, the draw, and the first defeat are those of the late fleet that [battle.md](battle.md) describes.
Health was set in memory to end the battles, and experience, money, and fame for the promotions. State, random numbers,
geometry commands, pictures, and what is to be heard are the same in every pass, except for

- the commands of the first pass, which use the camera of the scene before. The curtain is closed then.
- the second picture, where the original shows glints on what the battle left in memory. The curtain hides
  nearly all of it.
- the last copy before the scene changes, as in all scenes.

Ours also asks for silence at the start, because the tool enters from another scene. The end of effect 29 is
not in the comparison, because the tool stops before the next scene. Five ships of our own, and a
list of several enemies, have not been compared.

In the window, leaving led back to a voyage and to a space port, and to TITLE after a defeat. The original did the same for
the voyage and TITLE.

The probe for a recording is

    exec 0x020ee7f0
    exec 0x020eee68
    show 0x020d6034 0x30
    show 0x02074134 0x18
    show 0x027e0060 0x17c
    show 0x027e3a00 0x200
    show 0x0228afe4 24

from a save state a few frames before the scene, when the battle has stored its result. [tools/results_trace.py](tools/results_trace.py) condenses it, and
`perihelion-tool results` replays that. For [tools/pictures.py](tools/pictures.py), leave only the lines
of `020eee68` in the trace.

To see the screen without a fight, choose one of the outcomes "at once" in a battle in the debugger.
