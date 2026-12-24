# The settings

The game calls the scene CONFIG. `ConfigScreen` in `perihelion-game` holds its state, and
`ConfigView` in `perihelion-view` draws it. In the original it is in overlay 1: it starts at
`0x020ecb40`, and its main loop is `0x020ecd34`. The System panel of a space port opens it.

## What can be set

| Row | Variable | Left | Right | Default |
|---|---|---|---|---|
| Autosave | 1743 `PB_A_SAVE_CNF` | ON (1) | OFF (0) | OFF |
| Cruise Scenes | 2059 `PB_NAVI_CNF` | Normal (0) | Quick (1) | Normal |
| Encount Scenes | 2060 `PB_ENCOUNT_CNF` | Type 1 (0) | Type 2 (1) | Type 1 |
| Launch Scenes | 1680 `PB_EV_SC_FG_CNF` | ON (1) | OFF (0) | ON |
| Encount Rate | 2061 `PB_ENC_LV_CNF` | Normal (0) | UP (1) | Normal |

- The last row is only there if `PB_CLEAR_FG` (1744) is not 0.
- Nothing changes in the variables before Done. Cancel leaves them as they are.
- All five belong to the progress on the card, which each save writes. Leaving CONFIG alone
  does not write to the card, so settings are lost without a save.
- Done and Cancel both lead to SPACEPORT, with the System panel open.

## The screen

- The background is that of SAVE: the station (`U%03d`) in front of what is far away.
  `Station` in `perihelion-view` draws it for both.
- One plane, `I000BG1`, has the frame, the rows, and the buttons. The lower screen starts at its
  row 32. The names of the first four rows are part of the picture; that of the last is animation 20.
- Row `n` has animations `4n` to `4n + 3`: left off, left on, right on, right off.
- `I000.hit` has two numbers for each row, from 1, then 20, 30, and 40 for Default, Cancel, and Done.

## How it was checked

Two recordings start at the space port, the second with `PB_CLEAR_FG` poked in. They change every
row, use all three buttons, and tap an option that is already chosen. All 336 passes have the same
state and geometry commands. The pictures are the same, except for the last copy before the scene
changes, as in all scenes. After Done and after Cancel, all variables and tables are the same.

The probe for a recording is

    exec 0x020ecb40
    exec 0x020ece14
    show 0x027e0060 0x17c
    show 0x027e3a00 0x200

[tools/config_trace.py](tools/config_trace.py) condenses it, and `perihelion-tool config` replays that.
