# The battle

The game calls it GAME: scene `0x1a`, in overlay 0 (`0x020ecb40`, 37,440 bytes). It does not run yet.
This page is the survey that comes before it. "Confirmed" means seen in the running original; a lead is
only read from its code, or from `reveng/battle/` in `perihelion-docs`, and is still to be checked.

## The rules are scripts

Confirmed. Hits, damage, the enemy's decisions, command gauges, fighters, melee, and the outcome are all in
script group `0x137` and what it calls. Our interpreter already runs them as the original does. What is
missing is what surrounds them: input, pictures, effects, and sound.

| Recording | Steps | Steps that differ |
|---|---|---|
| A whole battle against one ship, played by touch | 1,990 | 0 |
| The fleet of save state 5 | 749 | 4 |
| Five enemy ships, until the battle ended | 442 | 1 |
| Five enemy ships, moving often | 1,859 | 10 |
| A carrier and three escorts | 1,115 | 2 |
| The same, three times longer in all | 6,802 | 14 |
| A late fleet of four, with fighters sent out | 1,890 | 2 |
| The same fleet against a carrier group: dogfights and anti-air fire | 2,588 | 11 |
| Several melees, with the fleets moved close together, until the battle ended | 2,168 | 1 |

The steps that differ do so only in the values that the test itself wrote while a step was running: the
order, the movement, the melee order, or the gauge. Each of the 91 differing values is the one written.
A step visits at most 1,364 segments.

Forced on a fleet without the weapons, anti-air fire sends both the original and our interpreter into
an endless loop.

The late fleet comes from `save-1` in `perihelion-docs`, slot 1, which starts at Rentinen. The `card` command of
[tools/melon](tools/melon/README.md) inserts it. On the way from there to the unknown place on its right, row 20 of
`Encounter` applies, whose first column is the chance of a battle. The first enemy and its share are in
columns 1 and 2. Setting these to 171 and 200 meets the carrier group.

## Time

- The two screens take turns, as in the other scenes. The script runs only in the pass of the upper screen,
  so 30 times a second. Confirmed.
- It can run more than once in a pass, as often as `0x027e00f4` says. That was 1 in 1,982 of 1,986 passes, and 2
  in the others. When drawing takes long, the original mostly slows down instead of catching up. In
  dogfights a pass often takes 2 to 6 pictures, and there the script never ran more than once.
- After the script, the scene moves the ships toward their places and carries out the orders for effects.

## Orders of the player

| Variable | Contents |
|---|---|
| `PB_PCMD_IN` (1230) | 1 Barrage, 2 Normal, 3 Dodge, 4 Melee, 5 Fighters, 6 AA, 7 to 9 special |
| `PB_PCMD_MOV_IN` (1233) | 10 Stand By, 11 Forward, 12 Back |
| `PB_HB_PCMD_IN` (1236) | in a melee: 1 Leader, 2 Slash, 3 Shoot, 4 Retreat; lead: 5 to 7 special |

The scene writes them from touch, copies them before the script runs, and clears them. `W000.hit` has one
plane for the battle and one for the melee. Leads: A, B, and Y or X give 11, 10, and 12; L, R, or touch skips an
event camera.

Melee needs a gauge above 6,000, a distance below 500 (`IB_HB_RANGE`), `PB_CAN_HB` (829), and
`PB_CANT_HB` (218) at 0. The length of the battlefield is 6,000. The distance is what the positions of both
fleets, `PB_PCOORD` (820) and `PB_ECOORD` (832), leave of it.

## What is shown

Confirmed by screenshots:

- **Battle.** The upper screen has the player's ships, a bar with the positions, the command gauge, a panel
  for each ship, and a small view of the target. The lower one has the cockpit, the enemy's ships as
  buttons, and the commands.
- **Event camera.** An attack replaces the upper picture with a camera path, a label such as "Barrage", and
  then "Hit", "Miss", or "Critical" with the damage. The lower screen keeps the bare cockpit.
- **Cockpit monitor.** It shows the upper picture. A lead: reduced to 64×48.
- **Melee.** Both crews stand in formation in the upper screen, with portraits, crew counts, skills, and two
  gauges. The commands are in the lower one. The screen fades through white on the way in and out.

Files, read from the start of the scene:

| Files | Use |
|---|---|
| `W000BG1`, `W000BG2`, `W000OBJ` | Labels and gauges |
| `C%03d`, `M%03d` | Cockpit and its monitor, by module and ship |
| `P%03d` | Two backdrops |
| `E000` to `E004`, `eff000.xef` | Effects, in the format that cutscenes use |
| `H000`, `W001BG1`, `eff002.xef`, `FACE` | Melee |

Leads for label numbers, lenses, lights, fog, and the movement of cameras are in `presentation.md` there.

## Orders for effects

The script leaves up to ten orders of four numbers at `0x020f5f80`, with their count at `0x020f5e0c`. That they
match is confirmed. Their meanings are leads:

| Order | Meaning |
|---|---|
| 0 | Event camera, from the table `BattleEvent` |
| 1, 2 | Fire, hit |
| 3, 9 | Numbers for damage |
| 4, 11 | Damaged texture of a ship |
| 5, 6 | Catapults |
| 7 | Effect of a weapon |
| 8 | Nothing |
| 10, 12 to 17 | One effect each |

## The end

A lead: the script ends the battle with 1, 2, or 3 as its result. After 60 frames group `0x1d0` chooses the next
scene.

## Parts

1. **A battle that can be played.** Steps, input, labels and gauges of both screens, the outcome, and the way
   out. Attacks and melees take effect, but are not drawn.
2. **The views.** Ships, backdrops, cameras, the small view of the target, the cockpit, and its monitor.
3. **Attacks.** Orders for effects, event cameras, damage, sounds, and the voices of the crew. Fighters and
   anti-air fire belong here.
4. **Melee.**

## Repeating the comparison

Record from a save state in a battle, with input or `poke` between the `run` lines:

```
load STATE
exec 0x020f0a08
exec 0x020f0a0c
show 0x0207414c 4
show 0x022897e0 0x20c0
show 0x021bcf00 0x2ba0
show 0x021c3ea0 0x400
show 0x020f5e0c 4
show 0x020f5f80 80
run 3000
```

A step takes about 160 KB of text. Then:

```
perihelion-tool --rom ROM battle STATE TRACE
```

Lines from after the battle must be ignored: other scenes have different code at the same addresses.
