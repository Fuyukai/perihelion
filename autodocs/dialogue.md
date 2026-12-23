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
- Start hides the dialogue once the page is complete, 10 passes after the last
  advance at the earliest. The text still moves on the pass that hides it, and
  does not on the pass that shows it again. Nothing moves in between.
- The number of choices is the number of `\x` in the page. The number that `\y`
  gives is not used.
- The loader writes the selection to the variable of `\y`, in a call at
  `0x02033e0c`.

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
- `\e,61` (stop music, play sound) is ignored. The sounds for choosing (`0x13`) and
  advancing (`0x16`) are not requested. `\m,3` fades by scene parameter 1 in the
  original, and by 20 in ours. These wait for audio.

## Picture

Read from the original, and not implemented yet:

- BG0 is the 3D cutscene, BG1 the nameplate and window (`TA000BG1.bgd`), BG3 the
  portrait (`v%03d_%02d.bgd`). Objects come from `T000OBJ.obd`.
- A character is an 8x16 object with tile `code + 0x103`, moved right by
  `(8 - width) / 2`.
- The portrait fades by palette entries 64 to 79, over levels 0 to 31 in steps of 2.
- The lower screen shows one cutscene layer with the portrait and the text. The
  upper screen shows the other layer.
