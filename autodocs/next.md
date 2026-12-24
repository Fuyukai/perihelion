# Where to continue

Last updated 2026-12-24. The script debugger works and has been tried by the
owner. Next is the TEXT scene, drawn in a window and compared with melonDS.
Finish it before starting another scene.

## TEXT scene

- Layout, timed reveal, and choices run, and match the original on every pass that
  was compared. See [dialogue.md](dialogue.md).
- The planes and sprites of the lower screen match screenshots.
- The 3D renderer matches melonDS on recorded commands. See [rendering.md](rendering.md).
- Cutscenes in 3D and their effects match the original. See [cutscenes.md](cutscenes.md).
- Next: both screens as a whole, with the fades and shakes of BG0. Then a window, and
  a comparison of whole frames.
- Save states 2, 4, and 6 are paused in TEXT, at segments 5195, 7994, and 5201. New
  Game reaches 7994 first, which makes state 4 a good first comparison.
- Reference images and traces come from [tools/melon](tools/melon/README.md).
- Then let the debugger page follow the line on screen.

## Rendering

There is one software renderer with the accuracy of the DS, compared pixel for pixel at
its own size. An option to draw larger is still to come.

## After that

MAP3, NAVI, and SPACEPORT; rendering controls in egui; audio (ffmpeg for ADX,
vgmtrans-cli for Nitro music on first boot, stored as Opus); the battle last.

## Also open

- RESULT is implemented but no run has reached it.
- The run from New Game to MAP3 has not been compared step by step with the
  original.
- Native effects that are missing are listed in [scenes.md](scenes.md).

## Working notes

- GDB crashes the stub in melonDS. `tsukikage`, in `perihelion-docs`, talks to it on
  port 3333 instead.
- [tools/drive_page.py](tools/drive_page.py) tries the debugger page in Chromium.
