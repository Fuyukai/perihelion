# The help

The game calls the scene HELPG. `HelpScreen` in `perihelion-game` holds its state, and `HelpView` in
`perihelion-view` draws it. In the original it is in overlay 1: it starts at `0x020ed37c`, and its main loop is
`0x020ed548`. The CTA panel of a space port leads here.

## Articles

- There are 198, about 14 topics. The scene lists the topics, and then the articles about one of them.
- The player may read an article once its variable, `PS_HG_1` to `PS_HG_198`, is not 0. Scripts set these as the game
  goes on.
- The text of an article is dialogue, in the script groups `0x23f`, `0x24e`, `0x2f0`, `0x26c`, `0x28e`, `0x2ba`,
  and `0xe4`. Each has room for 30 articles, after a segment of its own that only stops.
- An article ends with route 17, which leads back here. It also sets `0x020dbab8` to 1, so that the scene opens at the place
  that the player left. The place is in `0x020dbaa4` to `0x020dbab4`. The space port clears the flag.
- Leaving runs `0x254`, which leads to SPACEPORT with the CTA panel open. After 30 articles it can lead to a
  dialogue once instead (event 617).

## The screen

- The files are `H000BG1`, `H000BG2`, `H000OBJ`, and `H000.hit`. The areas for touches are 1 to 5 for rows, 10 and 20 for
  the arrows, 30 for the header, 40 for Exit, and 60 for Back.
- The list moves by half of what is left in each pass. Its background repeats after a row, so it moves by the
  position modulo 24. It shows only in rows 32 to 152 of the screen.
- In the original, no button moves the list. In ours Up, Down, and the wheel do.
- Names of topics fade by 1 of 31 in each pass. The names of articles change in every second pass at most.
- The pictures on the signs only go on in passes of the lower screen.
- The upper screen shows a room, from the models `W069`, `W070`, and `W071`.

## How it was checked

Three recordings: the topics and their lists, reading an article, and the way back from one. All passes
have the same state and geometry commands. The pictures are the same, except for the last copy before the scene changes,
as in all scenes. The sounds of the first two are the same.

The probe for a recording is

    exec 0x020ed37c
    exec 0x020ed68c
    show 0x027e0060 0x100
    show 0x020f2200 0x44
    show 0x027e39d0 0x20

[tools/help_trace.py](tools/help_trace.py) condenses it, and `perihelion-tool explain` replays that.
