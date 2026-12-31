# Plan: less time for each picture

Agreed on 2026-12-30, after `a31500d`. Step 1 waits for a recording from the owner's PC, with `--times`. What was done before is under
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

1. Profile the desktop build on the owner's PC, with its real driver. Split the time into the step, the mesh, uploads and
   submission, and egui. The sandbox has no real graphics card, so the owner has to record it:
   `cargo run --release -- --times target/times.csv`, for about 20 seconds each in SPACEPORT, NAVI, and a battle. It writes a line for every half
   second (`crates/window/src/times.rs`). Where "running" is well below "work", the thread waited for something, probably the driver.
2. Fix what explains the gap between the two columns. The processor clocks down because it is mostly idle, which
   explains a good part of it (see above). Uploads, the driver, and egui are not measured yet.
   `eframe` only leaves out the wait for the next picture of the window from the time that "Frame rate" shows, and not waits in `submit` or
   `present`. With Mesa's software Vulkan that showed 21 ms where the processor ran for 3.6. `strain.rs` relies on the same number.
3. Draw the cockpit's monitor and the glints with the graphics card. The software renderer draws them at every step, for
   roughly 2 ms of a battle's step (`crates/view/src/monitor.rs`).
4. Try to skip whole models that are out of view, before their points are worked out. First measure how many there are.

## Decided

- The commands of the DS are still replayed on the processor for every picture. Models are not kept on the graphics card: the code
  stays simple and the pictures stay like the original's, which is worth a small loss of speed.

## Afterwards: turbo

Several steps for each picture, without drawing those in between. A step of a battle takes about 3.4 ms in Node.js, so 3 to 4 times the
speed looks possible on a PC already. Leaving out the monitor in steps that are not shown would help, but some later pictures
depend on earlier ones (`GameView::watch`), so check that first.
