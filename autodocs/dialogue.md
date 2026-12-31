# Dialogue scene

The game calls this scene TEST, and we call it TEXT. It is overlay 5, with `Init`
at `0x020ecb40` and `Main` at `0x020ecf28`. Its state in our code is `Dialogue`.

## One pass

The main loop starts at `0x020ecf94` and runs once a frame. A phase word at
`0x027e00f0` alternates between 0 and 1.

1. Read the player. This happens on every pass.
2. In phase 1, turn the page if it is time (`0x02033d58`), then reveal text
   (`0x0203771c`). While a page has no characters, repeat this in the same pass.
3. Change cutscenes. Layer `phase` changes, and layer `phase ^ 1` is drawn.

## Pages

A segment is split at each `\r` and `\z`. The layout (`0x020372f8`) gives every
character and every code a delay. The reveal counts the delays down, 2 steps a
pass, or 10 while the player skips. A code acts when its delay is below 3.

- Some commands act during layout: assignments, computations, tables, area
  loading, native reads and writes, and unlocks. Scene parameters, music, sound,
  shakes, portraits, cutscenes, and pauses act when they are revealed.
- Commands 38 and 39 (queue battle effect, prepare enemies) do nothing here.
- The end of a page waits for 4 more passes of phase 1.
- A reveal code without a number it needs blocks the later codes of its page,
  because the original does not move past it. Only `\c,8` in segments 53 and 54
  does this.

## Player

- A, L, R, or a touch between Y 129 and 191 continues. L and R do it while held.
- Whatever continues counts on every pass in which the page is complete (`0x02037a30`), also if the page needs no player. The turn
  (`0x02033d58`) then plays effect `0x16`, unless L or R is held. On 2026-12-31, taps every 13 to 27 frames made the same sounds
  on the same passes in ours, in segments 18, 29, 815, 1254, 1934, 2080, 2678, 4471, 5166, 5821, 6131, 7994, and 9226. With `Fast`, pages
  come sooner, so there are more sounds in the same time, but never more than one for a tap.
  Since then, ours only plays it if the page waited for the player. **A comparison with the original therefore lacks some of these
  effects**, and has no others.
- Start hides the dialogue once the page is complete, 10 passes after the last
  advance at the earliest. The text still moves on the pass that hides it, and
  does not on the pass that shows it again. Nothing moves in between.
- The number of choices is the number of `\x` in the page. The number that `\y`
  gives is not used.
- The loader writes the selection to the variable of `\y`, in a call at
  `0x02033e0c`.
- The original never shows animation 3 of `T000OBJ.obd`, a box that flashes. With "Lit buttons"
  (`Input::lights_buttons`), the chosen box plays it, and the choice counts once that is over, eight
  lower passes later.

## Leaving

If a script has set variable 927, leaving (`0x020ee1d8`) clears it, enters the ships into the
party, and runs `0x16a`, as a space port does. This is how the first ship of the game gets its
speed and crew. Without it, the first voyage was too slow and hardly exhausted anyone.

## Text speed

`TextSpeed` in the player's input makes text appear faster than in the original. The
window starts with `Fast`, and comparisons use `Original`.

- Only the reveal of characters is faster. Pauses and cutscenes keep their length.
- Pages that turn by themselves keep the original speed, since they would be gone
  before they could be read.
- With `Fast` and `Instant`, A or a touch completes a page that is still appearing. The
  original ignores A until the page is complete.

## Text that does not fit

The original loses text below the third line, see
[original-bugs.md](original-bugs.md#some-pages-have-more-text-than-the-screen). In ours, `split` in `layout.rs` cuts such
a page after its layout. **A comparison with the original therefore differs on these pages.**

- The first part ends with a `\r` that is not in the script, so it waits for the player like any other page.
- Codes between the parts, such as a change of speaker, act with the second one. Commands that act during
  layout still run once, before the first.
- Both parts count as the same page for the debugger. Pages with choices are not cut.
- [tools/digest/src/bin/pages.rs](tools/digest/src/bin/pages.rs) plays every segment and lists these pages. On 2026-12-30, 81 of
  37,391 were cut in two. A comparison with the version before showed that none lost any text, and that the others stayed
  as they were. Pages after a choice are not reached.

## Comparison with the original

`perihelion-tool dialogue` replays the input of a trace, and prints the state of
each pass: characters with positions, delays, and palettes, codes, waits, speaker,
and fades. `tools/text_trace.py` prints the same for the original. On 2026-12-23
these matched on every pass:

- 28 segments, chosen to cover the codes, with random input. Choices included.
- Two runs from New Game to the first battle, with random input.

A probe for [tools/melon](tools/melon/README.md), from save state 3 (title menu):

```text
load game.ml3
run 10
touch 190 137
run 6
release
poke 0x020dba7c SEGMENT 4
exec 0x020ecf94
show 0x027e01f4 0xa0
show 0x020e0f18 0xb0
show 0x020dde8c 0x14
show 0x027e0060 0x17c
show 0x0228b8c0 0x1c00
```

Leave out `poke` to get New Game. `0x0228b8c0` is the list of characters; it is
allocated, so its address holds for this start only. Then add input, and run:

```text
text_trace.py TRACE > original.txt
perihelion-tool dialogue original.txt [--segment SEGMENT] > ours.txt
```

Not covered:

- Codes that no segment with text uses: `\e` 13, 17, 21, 25, 29, 38, 39, 40, 44,
  47, 49, 51, 56, and 62.

## Picture

The main engine draws the lower screen in phase 1 and the upper screen in phase 0.
The other screen shows a 15-bit capture of its last picture. [cutscenes.md](cutscenes.md)
describes the cutscenes of both.

| Layer | Contents | Priority |
|---|---|---|
| BG0 | Cutscene, in 3D | 3 |
| BG1 | Nameplate, `TA000BG1.bgd`, palette bank 0 | 0 |
| BG3 | Portrait, `v%03d_%02d.bgd`, palette bank 1 | 2 |
| Objects | `T000OBJ.obd`: window (1), choice box (2), hidden mark (9), prompt (10) | |

- A character is an 8x16 object with tile `code + 0x103`, moved left by
  `(8 - width) / 2`. 107 objects are set aside for them, but the original does not check that. Codes 0 and 1 are not drawn.
- Sprites are added twice a pass, one animation step apart.
- The portrait has a level from 0 to 31, in steps of 2, and shows from level 4. It
  is darkened by `16 - level / 2` sixteenths with the blend unit. It slides in from
  8 pixels away, and covers 0.35 of the rest on each pass. The original also fades
  palette entries 64 to 79, which has no visible effect.
- The nameplate follows variable 275, `PS_NAMEPLATE`. 0 is a name by speaker and a
  frame, 1 is name 200 and a frame, 2 is animation 0.
- A shake is `trunc(frames * sin * strength * 0.00001)`. The angle follows the frame
  counter at `0x027e00a0`, at speed 2.0 for the portrait's X, 2.1 for its Y, and
  3.5 for BG0.
- The scene appears once the upper layer has its first cutscene, and disappears before
  the next scene starts. See the fade in [scenes.md](scenes.md). Meanwhile, input
  and text stand still, but everything else goes on.
- The brightness of a pass reaches the screen one frame before
  its picture, so a picture appears with the brightness of the next pass.
- When a cutscene layer is not at level 16, BG0 fades. The lower one fades to black,
  or to white if variable 1596, `PS_FADEPATTERN`, is set. The upper one fades to
  black.
- A shake moves the cutscenes of both screens. Black shows where they move away.
- Blending down adds 7 before it divides by 16, blending up adds 8, and the
  brightness of the whole screen adds nothing. This is what melonDS does.

### Comparison with the original

[tools/pictures.py](tools/pictures.py) compares every pixel of the screen
that each pass draws. `--clock` sets the frame counter, which shakes depend on, and
`--dice` the random numbers of effects.

```text
pictures.py record PROBE shots/m 1100 > probe
melon-script game.nds < probe > trace
text_trace.py trace > original.txt
perihelion-tool dialogue original.txt --segment SEGMENT --clock CLOCK --dice DICE --pictures ours
pictures.py compare trace ours shots/m
```

On 2026-12-24, all of the 3,669 pictures of segments 18, 22, 163, 164, 1934, 2678, 4160,
5821, 8681, and 9496 matched. Segments 163 and 164 leave the scene.

These were pictures as they are drawn. Their copies with fewer colours, compared later, match
too, except for one at the start of the closing fade in segments 18, 163, and 164: the brightness
has changed by the time the original shows it.

Once in every recording from the same save state, a pass ends a frame late, although its
picture is on time. `pictures.py` allows for this.

Segments 20, 189, and 4353 matched too, but prove little. The upper layer has no
cutscene when they start on their own, so both screens stay white.

An earlier comparison covered only the planes and sprites, in 11 segments of up to 1,100
frames. In pass 207 of segment 159, the portrait differed by one step of brightness for
one frame. The cause is not known.
