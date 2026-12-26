# Sound

`crates/sound` plays music, effects, and recordings the way the original's own driver and
the sound chip do. `crates/game/src/sounds.rs` holds what the game asks for.
`crates/window/src/output.rs` plays it on the computer's output, and [browser.md](browser.md) tells how a page does.

Nothing is converted beforehand. Tools for the music format give notes and instruments for
another synthesizer, which would only come close. Playing the format directly can be
compared with the original, needs no first run, and loops and fades like the original.

## Files

- `/data/Sound/se/ar_sounds.sdat` has music and effects. The list at `0x020645e4` says
  which sequence a piece of music is, and the one at `0x02064678` where an effect is: a
  collection, an unused number, and the place in the collection.
- Only collections 0 and 4 are always in memory. Effects 25 to 28 are in collection 5, which a melee loads as well
  (`0x020f1ae0`), right after its music has started. The next change of music frees it (`0x02027f70`), so these effects are
  silent elsewhere. Confirmed by calling the player in a melee: all three collections play there, and after other
  music only 0 and 4. `Request::MeleeEffects` says which.
- `/data/Sound/adx/NAME.adx` has recordings with one channel at 24,546 Hz. The original
  makes four samples out of three, and plays them on hardware channel 2.

## The driver

- It takes a step every 174,592 cycles, which is 170.5 samples. A sample is 1024 cycles.
- Notes can use every channel except 2. Noise needs channel 14 or 15.
- Every piece plays at volume 42 of 127. Fades count frames.
- Songs 9, 10, 16, 17, 23, and 27 place notes to the left and right at random.

## What the game asks for

`PM_BGM_NOW` (variable 569) has the number of the music. Zero is none, and 99 is a
recording in its place, which no other music or recording interrupts.

| Function | Meaning |
|---|---|
| `0x02027f2c` | Change music, unless it plays already. Ends the old one at once |
| `0x02027fd8` | Stop music, with a fade in frames |
| `0x02028008` | Play an effect. 0 is none |
| `0x020280b8` | Play an effect that comes from a place |
| `0x020281d4` | Stop an effect, or all with -1, with a fade |
| `0x02028338` | Play a recording by number. The fade it is given has no effect |
| `0x020283c8` | Play a recording by name |
| `0x02028444` | Stop the recording |

| In a script | Meaning |
|---|---|
| `\m,0` `\m,1` `\e,62` | Music |
| `\m,2` | Stop music at once |
| `\m,3` | Stop music with a fade: scene parameter 1 in dialogue, 20 elsewhere |
| `\s,0` `\s,1` | Effect, in dialogue only |
| `\s,2` `\s,3` | Stop an effect, at once or over 20 frames, in dialogue only |
| `\v` | Play or stop a recording |
| `\e,61` | Play a recording in place of music, or end it, in dialogue only |

An effect from a place has volume 127 less the distance from the camera, in units of 4,096, but at least 5. The
distance is rounded. Only battles use this.

Scenes answer the player with effect `0x13` (chosen), `0x14` (done), `0x15` (taken back),
or `0x16` (pressed). LIBRARY has music 14, and TITLE music 15, or recording 119 once
`PB_CLEAR_FG` is 2. Loading a game
starts its music again, in the pass that restores the game: the first in which "Loading..." has
arrived. Saves that ours made before it had sound have no number, and stay silent until the space
port opens, in the original too.

The debugger's history runs the script that opens a scene, so each record keeps what it asked for, and the session
passes that on while the game runs by itself. `perihelion-tool` runs the game without the history, so it cannot show
whether a sound gets lost there. The alarm of ENCOUNTER, recording 50, once did.

## Voices of the crew

Event 6 of a cutscene lets one of the bridge crew speak. Only cutscenes of battles have
it. The name is two letters for the voice, one for the
post, and three digits.

- The post is value `a`: captain, operator, engineer, or gunner, with the letters `CPEF`.
  Row 0 of the party table has who holds it, in the columns of variables 87, 85, 75, and 78.
- Characters 1, 2, 3, and 45 have voices `Y`, `C`, `T`, and `V`, followed by `Y` or `A` for
  the part of the story (`PS_PART`).
- Everyone else has `BX` or `GX` as a child, and `MX` or `LX` as an adult. The original
  looks at the column for the sex (variable 324) again instead of the age, so the voices of
  adults are in the ROM but never play.

Event 3 (music) exists in the code, but no file has it.

## How this was checked

Record with `sound PREFIX` and `call` in [tools/melon](tools/melon/README.md), and play the
same with `perihelion-tool sound`. [tools/sound_compare.py](tools/sound_compare.py)
compares every change to a channel, and the loudness.

- 28 of the 33 songs match in every change for 40 seconds. Songs 10, 16, 17, 23, and 27
  differ in what is random.
- All effects match, as do a fade and a mix of music and effects. A recording is the same in
  every sample.
- Those of a melee match too: 25 to 28, with `call` for `0x02027de0` (5, 0x37) in the original, and
  `perihelion-tool sound melee-effects effect=25`.
- `--sounds` also writes `melee-effects`, which has no counterpart in what `sound_trace.py` writes.
- Two songs or effects that start together have not been compared in every combination.

For what scenes ask for, trace the functions above and the loop of the scene with `exec`,
and condense that with [tools/sound_trace.py](tools/sound_trace.py). `--sounds` of
`perihelion-tool` writes ours. 76 recordings of the scenes that run agree in every pass.

## Differences

- The original takes 5 to 8 frames to load music and recordings. Ours start at once.
- The sound of a film starts at once too. See [films.md](films.md) for how it was checked.
