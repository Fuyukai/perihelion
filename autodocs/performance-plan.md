# Plan: less time for each picture

Agreed on 2026-12-30, after `a31500d`. All four steps and turbo are done. What was done before is under
"Speed" in `browser.md`.

## Where it stands

Processor time for each picture, in milliseconds. "Bench" is a native release build, with only the step and the mesh: no window, egui,
uploads, or graphics driver. "PC" is what "Frame rate" showed on the owner's (Ryzen 5 2600, GTX 1050 Ti, desktop build).

| Scene | Bench, mean | PC |
|---|---|---|
| SPACEPORT | 1.0 | 3.4 to 3.5 |
| NAVI | 2.1 | 6 to 8 |
| GAME | 3.7 | 7 to 12 |

On 2026-12-31 `pace` was changed to play through `Session`, with its history, and to use real battles. The battle it had before ended in an
endless script after 49 frames, so the number for GAME above is not one of a real battle. With the word `paced`, frames come as often as in the
window. The sandbox runs on the owner's PC, so these are times of the same processor, for the step and the mesh:

| Scene | Back to back | Paced |
|---|---|---|
| SPACEPORT | 1.1 | 2.5 |
| NAVI | 2.2 | 4.0 |
| ENCOUNTER | 2.7 | 4.6 to 5.2 |
| GAME, six battles | 2.7 to 3.4 | 3.9 to 5.2 |

So the same work takes about 1.5 to 2.5 times as long when the processor rests in between. It has the governor `schedutil`, from 1.55 GHz up. The history
takes at most 0.1 ms.

The phone (Galaxy A54 5G, Firefox) shows 100 to 120 pictures a second in cutscenes and dialogue, and 60 or more in battles.

## Steps, in this order

1. Done on 2026-12-31: the owner recorded the desktop build with `cargo run --release -- --times target/times.csv`
   (`crates/window/src/times.rs`), with the GTX 1050 Ti at 60 Hz. Medians in milliseconds for each picture, before step 2:

   | Scene | Work | Step | Mesh | Upload | Submit | Controls and rest |
   |---|---|---|---|---|---|---|
   | SPACEPORT | 4.5 | 0.2 | 2.2 | 1.0 | 0.1 | 0.4 |
   | NAVI | 7.3 | 1.7 | 2.3 | 2.6 | 0.1 | 0.5 |
   | GAME | 6.3 | 2.9 | 2.0 | 0.7 | 0.1 | 0.4 |

   So neither the driver nor egui explains the gap, and the thread hardly waits. It is the clock of the processor, which goes down when it is mostly
   idle, and our own work in `Screen::load`. A battle's first ten seconds or so take longer, up to 14 ms with fewer than 60 pictures a second, since
   the step then takes 4 to 7 ms.
2. Done on 2026-12-31 for uploads. Flat layers change in 95% of the pictures on NAVI. `Picture::panes` paints rows from back to front, and takes
   half the time. Panes, corners, and their order go to the graphics card as they are in memory. At full clock, an upload went from 1.4 to 0.7 ms on
   NAVI, and from 0.8 to 0.45 in a battle. A new recording on the owner's PC would show what that is there.
   What is left of it: panes 0.3 ms, of which 0.1 is starting threads, and comparing the memory for textures, 0.1.
   `eframe` counts waits in `submit` and `present` as work in "Frame rate", which `strain.rs` relies on. That matters with Mesa's software Vulkan
   (21 ms shown, 3.6 worked), but not with the driver of this card.
3. Done on 2026-12-31. With hardware rendering, the graphics card makes the cockpit's monitor and the glints from pictures it keeps (see
   "Pictures made from earlier ones" in `sharpness.md`). Mean step before and after, in milliseconds at full clock, with `Session`:

   | Scene | Before | After |
   |---|---|---|
   | NAVI | 0.96 | 0.24 |
   | ENCOUNTER | 0.30 | 0.09 |
   | GAME | 2.04 | 0.59 |
   | RESULT | 0.53 | 0.24 |
   | TITLE | 0.62 | 0.59 |

   In a battle, both had to go to gain this, since they shared the geometry. The rest of TITLE's step is something else, and was not looked at.
   The owner's second recording was made before this, from a new game to a spaceport. A step took 3.0 to 3.5 ms there in battles and 2.8 on
   NAVI, and a third one after it. Medians there, for each picture:

   | GAME | Work | Step | Slowest half second, work | Lowest rate |
   |---|---|---|---|---|
   | First recording | 6.3 | 2.9 | 13.8 | 37 |
   | Second | 6.4 | 3.2 | 10.0 | 48 |
   | Third | 4.5 | 1.0 | 5.3 | 60 |

   The mesh is now the largest part of a battle's picture, with 2.1 ms.
4. Done on 2026-12-31. A surface of a model is skipped if a box around it is out of view (`Geometry::misses`). The number of surfaces is per pair of
   screens, and times are means at full clock in milliseconds. "Share" is how much of the time for surfaces went to those out of view.

   | Scene | Surfaces | Out of view | Share | Mesh before | After |
   |---|---|---|---|---|---|
   | ENCOUNTER | 28 | 17 | 55% | 1.13 | 0.55 |
   | RESULT | 204 to 210 | all | 100% | 0.15 to 0.28 | 0.07 |
   | HELPG | 60 | 28 | 30% | 0.97 | 0.75 |
   | MAP4 | 96 | 48 | 27% | 1.06 | 0.87 |
   | SPACEPORT | 18 | 4 | 14% | 1.03 | 0.87 |
   | GAME, six battles | 224 to 231 | 190 to 196 | 10 to 17% | 0.83 to 1.03 | 0.82 to 0.92 |
   | NAVI | 19 | 0 | 3% | no difference beyond the noise | |

   Most of what is out of view in a battle is dust, with a few points each. The meshes of all scenes and battles stayed the same, bit by bit, over up
   to 600 passes. What is left is the work for surfaces in view, about 0.7 ms in a battle.

The owner's fourth recording was made after this. Medians for each picture: GAME 4.3 ms of work (mesh 1.9), RESULT 2.9 (3.8 before),
SPACEPORT 3.4, MAP3 2.2. A step on NAVI took 1.4 ms, and 0.3 in the third recording. The reason was not looked for.

## Decided

- The commands of the DS are still replayed on the processor for every picture. Models are not kept on the graphics card: the code
  stays simple and the pictures stay like the original's, which is worth a small loss of speed.

## Afterwards: turbo

Done on 2026-12-31. "Turbo" in the bar or the key ` keeps it on, and Space turns it on while held. The options have 2, 4, and 8 times the speed, and 4 is the
default. `Window::advance` runs several frames of the game in place of one, and arranges pictures only for the last two, one for each screen. The speed is
an upper limit: once the work for a picture has taken 8 ms (`TURBO_BUDGET`), only the frames that are shown still run.

- The game runs every frame as always, so scripts, chance, and the time played go on as if the player had waited. Held buttons repeat
  faster too.
- Frames are cheap without their pictures. Over 1,200 frames of each scene, natively, one took 0.01 to 0.05 ms on average in battles, and up to 0.75 in others
  (HELPG). Arranging one picture took 0.05 to 0.56 ms.
- Most pictures are the same as without skipping. With 4 times the speed and the software renderer, these differed:
  - The monitor shows a newer picture, and glints are where white spots were a few steps earlier. Neither lasts after turbo.
  - Shades in the port differ slightly, as the light at the start of a picture depends on the end of the one before.
  - When a scene ends, a screen can show a slightly older picture for one frame.
- With 4 and 8 times the speed, steps are shown as they are, without "Smooth". Motion compares two steps next to each other, and cannot tell a leap from
  a movement when several lie between them. Cutscene 64 jumps between drawings that lie side by side, and slid from one to the next. With twice the speed, no
  step is left out.
- Music plays at its usual speed. Effects start as the game asks for them, so there are more at once. The sound of a film ends early, along with its pictures.
- `strain.rs` rests meanwhile, since a busy processor says nothing about the graphics card.

In the window, with Mesa's software Vulkan, a battle ran at 4 times the speed (about 240 frames a second). In Chromium, a voyage reached its port with Space held,
but the speed there was not measured. How effects sound with turbo has not been heard, as the sandbox has no sound.
