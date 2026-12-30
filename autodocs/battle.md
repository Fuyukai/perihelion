# The battle

The game calls it GAME: scene `0x1a`, in overlay 0 (`0x020ecb40`, 37,440 bytes). It is complete,
except for what is listed under "Still open". "Confirmed" means seen in the running original; a lead is
only read from its code, or from `reveng/battle/` in `perihelion-docs`, and is still to be checked.

## The rules are scripts

Confirmed. Hits, damage, the enemy's decisions, command gauges, fighters, melee, and the outcome are all in
script group `0x137` and what it calls. Our interpreter runs them as the original does.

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
| `PB_PCMD_MOV_IN` (1233) | 1 Stand By, 2 Forward, 3 Back |
| `PB_HB_PCMD_IN` (1236) | in a melee: 1 Leader, 2 Slash, 3 Shoot, 4 Retreat, 5 and up a skill: `PB_HB_PSPTYPE` (806) + 4 |

The scene writes them from touch, copies them before the script runs, and clears them. Confirmed:

- Plane 0 of `W000.hit` has 1 to 9 for the commands, 10 Stand By, 11 Forward, 12 Back, 13 and 14 for the camera,
  and 15 to 19 for the enemy's ships. B gives 10, Y 12, and A 11, in this order if several are pressed.
- Plane 1 has the buttons of a melee in the order of their numbers, and 6 for the view.
- A also switches the monitor of the cockpit.
- L, R, or a new touch skips an event. Holding L or R is enough, except for damage (`IB_EV_BT_DAMAGE`). A fleet that
  leaves (`IB_EV_BT_LEAVE`) cannot be skipped.
- `PB_EV_KEYFLAME` (671) is the length of the event, from `+0x0c` of `EVEFF*.eve`.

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

## Passes and pictures

Confirmed, all of it by comparison.

- On entry, the clock starts at 0, and the scene scatters its own 100 specks of dust.
- The upper screen has glints like the title screen, but only in passes without an event or a melee.
- The camera has a target (`+0x00`) and an eye (`+0x24`), from which the picture is drawn. During an event they
  are 0x1000 apart. The loudness of sounds and the places of damage numbers depend on the eye, as the pass before
  left it.
- The matrix of the main camera is sent at the start of each pass, but on the lower screen not during an event, and
  in no pass that starts in a melee. The lights of the lower screen are turned by it.
- The small view of the target has a camera of its own at the origin, and leaves the target there. Whatever
  happens to the target in the same pass happens there too.
- Outlines come from the edge colours at `0x020f5860`: the target by the gauge of the enemy, and the player's ships
  while they dodge.
- The monitor shows the upper picture before the last one.
- Colours take turns on ships, in the cockpit, and on effects. Those of ships show two passes of the clock late on
  the upper screen, and the others one.
- After the script has ended the battle, everything goes on until the fade is over. The countdown stays at -1.
- On the way out, effects 25 and 26 and the recording stop. If the battle ended in a melee, the music
  starts again in the next scene.

## Orders for effects

The script leaves up to ten orders of four numbers at `0x020f5f80`, with their count at `0x020f5e0c`:

| Order | Constant | Meaning | First value | Second | Third |
|---|---|---|---|---|---|
| 0 | `E_CSC_FLG` | Event camera | Row of `BattleEvent`, or 255 to end the event | Ship | Added to the number of the effect file |
| 1 | `E_AT_FLG` | Fire | Ship | Weapon slot | Not read. The script gives the target |
| 2 | `E_HIT_FLG` | Hit or miss | Ship | Weapon | 0 for a miss |
| 3 | `E_DM_FLG` | Number for damage | Ship | Damage. 0 is a miss, and 10000 more a critical hit | Weapon, for the sound |
| 4 | `E_DE_FLG` | Looks of a wreck | Ship | | |
| 5, 6 | `E_APS_FLG`, `E_APR_FLG` | Catapults, on the way out and back | Ship | | |
| 7 | `E_AA_FLG` | Anti-air fire | Ship | Weapon slot | |
| 8 | `E_ESC_FLG` | Nothing | | | |
| 9 | `E_AADM_FLG` | Number for damage by fighters | Ship | Damage | |
| 10 | `E_HEAL` | Number for repairs | Ship | Durability | |
| 11 | `E_REVIVAL` | Looks of a whole ship | Ship | | |
| 12 to 17 | `E_CRT_UP`, `E_DEX_UP`, `E_AGI_UP`, `E_DEF_UP`, `E_ATK_UP`, `E_ALL_REC` | Numbers of other kinds and colours | Ship | Number | |

Confirmed in `0x020ed9fc` of overlay 0. Ships are rows of `Party`. The original does not read the values without a meaning here.
Only orders 0, 2 and 3 read the third one.

## The end

Confirmed: the script ends the battle with 1 for victory, 2 for defeat, or 3 for a draw. A countdown from 60 falls
by one in each pass, on either screen. Below 0, group `0x1d0` chooses the next scene.

## A melee

Confirmed. When variable 1679 is set, the next pass changes the music to `PM_BGM_R_H` and starts the fade
to white. The melee appears when that is complete. It ends in the same way, and the music of the battle returns.
If the battle ends in it, `PS_HB_END` (572) becomes 1, and the battle does not appear again.

What shows, all confirmed:

- The state is at `0x020f5d80 + 0x9c`: 1 ordered, 2 fading out, 3 fighting, 4 ending, 5 the end of the battle. The phase at
  `+0x0c` is 2 while the melee shows.
- The people are effects from `eff002.xef`, with the shapes of `E010` to `E014`. All of them wear the uniform of the enemy's
  leader: texture 2330 plus column `ICR_TEAM`.
- Ten on each side stand in a row, the leader first. Each repeats a move until its time is up. The move depends on what
  the side does (`PB_HB_PCMD_ST` and `PB_HB_ECMD_ST`). In one of ten moves there is a sound, for what the *other* side does.
- When a side has lost ten people since somebody last fell, the next one falls. Places are filled again while there are enough people.
- The camera does not follow anyone at first. A touch on the portraits (6 in the hit file) makes it follow the player's leader, the enemy's, and then
  nobody again. L and R change the distance, and left and right the angle. It stays where it is for the next melee.
- The room is `H000`. It is the only model with fog: grey (`0x3108`) without opacity, densities in steps of 4, and shift 2.
- Portraits come from `FACE` and replace the first 128 tiles of `W001BG1`, with palettes 0 and 1.
- The lower screen keeps the cockpit behind the buttons, with the light of an alarm. Its lamps stand still. Dust and effects are left out.
- Labels only change while the crews fight, so they stand still during the fades.

## The unused free camera

The original has code to fly the camera of a battle, which nothing switches on. This was only read in the disassembly, not run.

- The mode is at `0x020f5d80 + 0x84`, and `0x020f1820` looks at it. The only write that was found sets it to 0 when the scene starts
  (`0x020f5054`).
- Mode 1 flies the camera of the melee (`0x020d60dc`), and mode 2 that of the cockpit (`0x020d6424`), both with `0x0202a4a0`. The main
  camera (`0x020d6034`) has no mode.
- Up and Down fly forward and back, and Left and Right sideways. With R, Up and Down raise and lower the camera. With L, the direction keys
  turn it, by up to 16,000 up or down. In mode 1, touches at the edges of the screen count too.
- It flies 30 in each pass, while the camera of the melee is 67,500 away.

The port has [a free camera of its own](debugger.md#playing) for all scenes instead.

## How ours was checked

Each recording starts just before the scene, and is played by touch. In each pass, the comparison covers every
variable, every cell of the table of parties, the random numbers, the event, the glow of the buttons, and the countdown.

| Recording | Passes | That differ |
|---|---|---|
| New Game, without the tutorial | 3,697 | 0 |
| New Game, first battle of the tutorial, until the way out | 713 | 0 |
| A late fleet of four, until its victory | 1,229 | 0 |
| The same, moving forward | 2,295 | 0 |
| The same, until it leaves (a draw) | 1,555 | 0 |
| The same in a melee, with Leader and Slash | 4,559 | 0 |
| The same with Shoot | 3,652 | 0 |
| The same with the skill, which wins the battle | 2,988 | 0 |
| The same, retreating from the melee | 3,755 | 0 |
| The same, losing the melee (a defeat) | 3,568 | 0 |
| The same against a carrier group | 2,762 | 0 |
| Three battles of other fleets | 9,975 | 0 |

For the melees, `PB_CANT_HB` was set to 0 in the state before the battle.

Then the commands for the 3D hardware, the sounds with their loudness, and the names of voices were compared, before ours
gave adults [their own voices](sound.md#voices-of-the-crew) and moved
[the sounds of enemies](original-bugs.md#enemy-ships-sound-as-if-they-faced-the-other-way). They are the
same in every pass of twelve recordings, among them four with melees: 2,830, 4,559, 3,198, and 2,988 passes.

The pixels were compared in New Game's first battle, the late fleet's victory, and these four. Of about 31,000 pictures, 61 differ:

- The first pictures of the recording, which depend on what was shown before it.
- The monitor in the cockpit, when a pass has taken three frames. The picture is then copied once more, and a colour can
  lose one step. This is timing, and is left as it is.
- One or two pictures at the start and the end of a melee, when the original stops to load.
- **Not explained:** during the fade to a melee, the button Forward goes out in the last two pictures before white. Ours stays lit.

## Still open

- In one setup, the original stopped for good in melonDS when the single ship of an early fleet left the battle. That
  battle was forced by changing memory, and is one that cannot be left in the game. In a random battle of the
  real game, the owner could leave without trouble. So this is most likely a result of the setup, and no bug.
  Leaving has not been compared in a battle that came about by itself.
- Following a leader in a melee was read from the program, but not compared.
- Multiplayer battles are left out.

## Repeating the comparison

For the scene, record from a save state in ENCOUNTER:

```
load STATE
exec 0x020ed41c
exec 0x020f06f8
show 0x02074134 8
show 0x0207414c 4
show 0x027e0060 0x100
show 0x020f5d80 0xd0
show 0x022897e0 0x20c0
show 0x021bcf00 0x2ba0
touch 230 164
run 6
release
run 60
poke 0x020f099c 0xe3a00001 4
run 3000
```

The `poke` lets the script run once in each pass, even after slow loading. Then:

```
tools/battle_trace.py RECORDING > TRACE
perihelion-tool --rom ROM fight STATE TRACE [--pictures DIRECTORY]
```

The output has the format of the trace. For the rules alone, record from a save state in a battle, with input or `poke` between the `run` lines:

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
