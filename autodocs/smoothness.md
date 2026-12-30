# Smooth pictures

The original draws each screen on every second frame, about 30 times a second. With "Smooth" on, the
window draws both screens whenever the display is ready for another picture, at any refresh rate. Only
the pictures change. The rules, the sounds, and the comparisons with the original do not know about it.

## How it works

- `GameView::step` turns a step of a screen into a `Shot`: the geometry commands with the state they
  start from, the texture memory of that time, and the flat picture. A shot can be drawn at any time.
- A `Reel` keeps the last two shots of a screen. `GameView::between` draws a moment between them.
- What is shown runs from the shot before the last one to the last one, so the picture is one step
  (33 ms) behind the original's. Nothing has to be guessed, and everything appears in the original order.
- `Motion` pairs the things that two command lists draw. A thing is what follows a load of a matrix.
  Two are the same if everything but their matrices, places, and alpha is the same. Matrices are
  mixed, and their rows keep their length.
- In flat pictures, scrolls, windows, fades, and places of sprites are mixed. Sprites are only paired
  if most of both lists look the same.
- Several things often look alike. `pairing.rs` tells them apart by where they are, for models and sprites. Their order
  in the list only counts if nothing in it contradicts the places. Each is expected to stay, to go on
  as in the step before, or to move with the others. Whatever cannot be told apart is held for a step.
- Places of models are in the world, not as the camera sees them. So dust stays where it is when the camera turns.
- Commands for cameras and lenses belong to no thing, and are mixed on their own.

Until 2026-12-27, lookalikes were paired by their order alone. When one of them came, went, or changed its look, all
later ones slid to their neighbours for a step. In SHIPEDIT, this happened whenever the player picked up one of
several modules of the same kind.

A new scene only has to return shots. Things that start again after some distance need care, though:

- Sprites that are drawn anew in other places in every step, such as the glints on white spots, set `Object::is_brief`.
  They have nothing to do with those before them, and are never moved.
- Sprites in a row that wraps, such as the chevrons in NAVI, keep their place in the list of sprites
  while they move.
- A list whose map only has the rows in view sets `Plane::list`, which tells how far it has moved.
  SAVE and LIBRARY do.

- Particles are paired by a name (`Command::Name`), which has the number of their place. The lights
  between the places on the star map start again in every step, and take any place that is free. So with
  `EffectView::restarts`, the name only has their effect and where they are. Otherwise dots
  slide to their neighbours whenever the light that travels along a line took or left a place.

- The people in a melee are particles that last for a step or a few, and take each other's places all the time.
  With the place alone, those with the same shape slid from one fighter to another in 635 of 691 steps. So the name of a
  particle has its place, its effect, its shape, and where the effect started.

- The signs on the map of the galaxy look alike, and a choice adds a ring and a second copy of a sign to the middle of
  the list. `gate_map.rs` names each by its kind and its place on the map. Without that, signs flew to other star
  systems for one step after each choice. They are too close to each other for `is_leap`.

The `smooth` tool counts such mistakes as ghosts: pixels that are the same in two steps, but not between them. Things that
are thin or fast leave ghosts too, so look at the pictures, and compare the numbers with those of an earlier commit.

## What keeps the original's steps

- Text, numbers, and anything else that changes its look and not its place.
- A thing that moves much farther than in the step before (`is_leap`), or that has no partner.
- A part of a model that moves 48 pixels or more away from most of the others, at the same distance from the
  viewer. The light around a post in CHREDIT waits 200 pixels to the left of the chart until it is needed.
- A flat layer or sprite that moves by 48 pixels or more.
- The whole picture, if more than half of its things leap or have no partner, and more than half of the different
  looks do. That is a cut. Specks of dust are most of the things in a battle, and do not decide it alone.
- Titles that slide in RESULT, such as "Game Over". The original paints them again in other
  tiles, 8 pixels or more apart, instead of scrolling them.
- Moments of the history, which are looked at one by one.

## Speed

Four parts of a screen are drawn at the same time (`bands.rs`), and both screens too. On 12 threads a moment
takes 3 to 6 ms in a release build. When nothing moves, nothing is drawn. When drawing takes
too long, there are fewer pictures, and the game keeps its speed.

On the test display, which has no refresh rate and draws in software, the window showed 74 to 126 different
pictures a second on 2026-12-25, in TITLE, TITMENU, SAVE, SPACEPORT, MAP3, NAVI, and TEXT.

## Checks

The tools are in `tools/digest`. Both take the paths of the ROM and a save:

- `cargo run --release --bin smooth -- ROM SAVE [DIRECTORY]` draws the middle between every two
  steps of each scene. It fits if it is closer to both than they are to each other. "Held" is the
  same as the step before. With a directory, it keeps the others and the ghosts between their neighbours, as raw pixels.
  In SHIPEDIT, it builds in the same module four times, and picks up one after another.
- `cargo run --release --bin pace -- ROM SAVE` measures how long steps and moments take. More arguments name scenes, and
  `software` adds moments without a graphics card.

On 2026-12-25, nearly all moments of SAVE, SPACEPORT, NAVI, ENCOUNTER, GAME, and CONFIG fitted. Of the others, a
selection was looked at. The held ones were changes of text, highlights, and blinking marks. The rest were
fades, a fast camera, or small changes where rounding decides. None had a misplaced model.
