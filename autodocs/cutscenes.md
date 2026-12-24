# Cutscenes

The window can add pictures between those of the original; see "Between two steps" at
the end.

A cutscene is a camera path, a cast of models, and a list of events, named by three
file numbers (`CAM`, `MPOS`, `EVEFF` in `data/Cg/Scene`). `Cutscene` in `crates/game`
holds its state, and `CutsceneView` in `crates/view` turns that into geometry
commands. The dialogue scene plays one on each of its two layers.

## Time

- A pass draws first, and loads a new cutscene at its end. The counter is 1 after a
  load, and 2 in the first pass that draws.
- Both layers move the same camera. Whichever moved it last decides where the next
  one starts. The camera is `0x1000` away from the point that its pose names.
- A camera record holds until the counter reaches the time of a later one. The first
  is used even if its time is 0.
- Only the first event of a moment happens.

## Cast

- Models load in the order of the file. `P000` stands for the two backdrops of the
  area, and `S000` for the player's flagship. Models without a file are left out, but
  the others then take the places from the start of the list.
- Backdrops are drawn first, around the camera, and through a lens of their own.
- A model keeps its rest pose until an event gives it a motion. Models of the upper
  layer, and those without a `.mot` file, never move. Passes of both layers advance the
  motions of the lower one.
- The lower layer fills texture memory upwards from the end of the effects' texture,
  and the upper one downwards from `0x40000`. Palettes likewise, up to `0x4000`. The
  cast shares textures with the same number, and backdrops do not.

## Area

`AREA###.dat` gives the backdrops, their speeds, and from `0x10` the 32 colours of
highlights. A new game starts in area 1.

## Events

| Kind | Meaning | State |
|---|---|---|
| 0 | Start an effect at the place of a model | Done |
| 1, 2 | Sound effect, recording | Done |
| 3, 6 | Music, voice | Left out. No file has the first, and only battles have the second. See [sound.md](sound.md) |
| 5 | Give a model a motion | Done |

## Effects

`EFF001.xef` has 512 effects. Each is a list of particles, which can start further
effects. `Effects` in `crates/game` keeps up to 150 of them. They are cleared when
either layer loads a cutscene.

- Events of both layers start effects. Passes of the upper layer move them, and
  passes of the lower layer draw them.
- The shapes are in the models `E005` to `E009`. All use the colours and the texture of
  `E005`.
- They are drawn from the farthest to the nearest. The original's sort is not stable, and
  many particles have the same distance, so ours swaps in the same order.
- Chance comes from a 64-bit generator at `0x02074134`. Its state at the start of a
  scene is not predictable, so comparisons copy it.
- The original also rotates colours in a copy of the palette of `E005`. In the
  recordings, this never reaches video memory. We leave it out.

## Comparison with the original

`perihelion-tool dialogue --recording` compares the commands of every pass with a
recording by `geometry` in [tools/melon](tools/melon/README.md). Differences go to the standard error stream.
`--dice` takes the state of the generator, which this line in the probe shows:

```text
show 0x02074134 0x18
```

On 2026-12-24, all commands matched in segments 18, 22, 1934, 2678, 4160, 4353, 5821,
8681, and 9496. 2678, 4160, 4353, and 9496 have effects. The pictures in three dimensions
matched too, apart from 14 in 2678 that a shake moves. [dialogue.md](dialogue.md) covers
whole frames, shakes included.

Known difference: 35 camera files, such as `CAM29029`, have a single record without a
time. The original reads past the end of the file, and drifts slightly with whatever is
in memory there. We hold still. This shows in segments 20 and 189.

## Between two steps

The original draws each screen on every second frame. With "Smooth" on, the window also
draws the other screen on each frame, halfway to its next step (`Moment::Ahead`). Only
the pictures change. The game and the comparisons do not know about it.

- The camera is halfway between its pose and the next one, which the keys already say.
- The original moves the models of the lower layer on both passes, if the model with the
  same number in the upper layer has motions. Those are halfway already. Others are
  placed between two samples of their motion.
- Particles have moved when the upper screen is drawn, so half of their last step is
  taken back. Those that have just appeared are shown where they are, because some
  effects start a new one on every step.
- A step much larger than the ones before and after it is a cut or a leap
  (`is_leap`). At a cut the last picture stays. A part that leaps waits.
- Text, portraits, fades, and shakes keep their steps.
- When the window is late, it leaves the added pictures out.

On 2026-12-24, eight recordings were drawn with the added pictures. The original's
pictures matched as before. The added ones were closer to both neighbours than these are
to each other, apart from 40 among about 2,000 with movement. The four of these that were
looked at had effects or many small ships in them, and no misplaced models.

Drawing both screens takes 8 to 10 ms in a release build, on two threads, and 11 to 14 ms
in a debug build. On the test display, the lower screen changed 59.3 times a second, and
30.0 times without the added pictures.
