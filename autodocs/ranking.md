# The ranking of fleets

The game calls the scene RANKING. `Ranking` in `perihelion-game` holds its state, and `RankingView` in
`perihelion-view` draws it. In the original it is in overlay 1: it starts at `0x020f0da0`, and its main loop is
`0x020f0ff8`. The CTA panel of a space port runs script `0x258`, which leads here. The first time, it leads to a dialogue
instead.

## Scripts

- `0x344` runs before the scene opens. When a new chapter has started, it lets other fleets become more famous. It
  puts the player's fame (`PC_FAP`, 823) into row 0 of the table, and works out a place for the player beyond the hundredth
  (`PS_RANK_OUT`, 1348, up to 5,000).
- `0x391` runs when the player leaves. It notes each group of ten places that the player has reached for the first time, and then
  leads to TEXT. Without a new one it leads to SPACEPORT, with the CTA panel open.

## The list

- It has the 103 rows of the table of fleets (14), by `IRA_FAP_B` (1399). Fleets with 0 are out of the running and
  come last, except for the player's.
- The library's quicksort leaves fleets with the same fame in an order of its own. They share a rank, and the next
  fleet gets the next number.
- The scene puts the player's place into variable 430, or 200 if it is beyond the hundredth. `0x391` reads it.
- It shows 100 fleets. If the player is not among them, their fleet comes below a line, with `PS_RANK_OUT` as its rank.
- It opens at the start, and moves until the player's fleet is in the middle.
- Each pass of the upper screen moves it by a quarter of what is left. Holding an arrow moves the target by 4 in each pass, and
  Up or Down by 2.

## The screen

- The background is that of CONFIG and SAVE. See [settings.md](settings.md).
- `B000BG1` has the frame and the buttons. The lower screen starts at its row 32.
- `B000BG2` has the list, only on the lower screen, and only inside of 17 to 237 by 40 to 152. It repeats after 32 rows, so it
  moves by the position modulo 16, and the fleets in view are always written from row 5 on.
- Its pictures come in five colours: four for all names, and one for the player. The first two ranks have their
  own; see `RankingView::write` for the numbers.
- `B000.hit` has 1 to 5 for Top, Player, Close, and the arrows.

## How it was checked

Four recordings: the player is first, 51st, not among the hundred, and shares a place with another fleet. They use all
buttons, both arrows, and the keys, also while the screen fades in. All 2,100 passes have the same state and geometry commands.
The pictures are the same, except for the last copy before the scene changes, as in all scenes. The variables and tables
afterwards are the same, and so are the sounds.

The probe for a recording is

    exec 0x020f0da0
    exec 0x020f1198
    show 0x027e0060 0x100
    show 0x02074134 0x10
    show 0x020f2240 0x20
    show 0x027e3630 0x40

[tools/ranking_trace.py](tools/ranking_trace.py) condenses it, and `perihelion-tool ranking` replays that.
