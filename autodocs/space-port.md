# Space port

The game calls this scene SPACEPORT. It covers the station in orbit and the ground below it.
`Port` in `perihelion-game` holds its state, and `PortView` in `perihelion-view` draws it.

## Views

`0x020dbac8` says with which view the scene opens. It outlives the scene.

| View | Opens with | Set by |
|---|---|---|
| 0 | The menu. The camera comes from farther away if the fleet has travelled | Script route 1 |
| 1 | The CTA panel | Script route 2, FORMATION, CHREDIT, STATUS, RANKING, HELPG |
| 6 | The ground | Script route 4 |
| 11 | The System panel | Script route 3, CONFIG, SAVE |

- MAP3 leaves the view as it was.
- `0x027e00fc` says that the fleet has departed since. It is 1 in a new game. Views 0 and 1
  clear it.
- For the scenes that do not run yet, `scene_after` holds the view after Back. That of
  NETPALY2 is assumed.

## Choices

- The menu comes from `services` in the table of places, and the ground from the same
  row and the events there. The item on the ground that leads back up is labelled "Elevator".
- Entering runs `0x129`. Most choices run a script, whose route decides what happens. Without a
  route, the player stays.
- The way down runs `0x1d1`, and the way up `0x1d2`. Departing runs `0x1cb` and then `0x1a4`.
- Leaving for any scene first enters the ships into party rows 10 to 19
  (`IS_PopulatePartyFromShipDefinition`), and then runs `0x16a`, which works out their values.
- Nobody can depart without a flagship.
- A touch is remembered until the next pass. An upper pass always replaces it, and a lower one only
  with another touch.
- Buttons on the menu light up in the original only if the touch falls on a lower pass, and Depart for one
  picture of the lower screen at most. With "Lit buttons" (`Input::lights_buttons`) they always do, for
  as long as their animations last. Labels on the panel always light up.
- The game saves when the fleet departs, if `0x1cb` allows it. "NOW AUTO SAVING" slides in while the
  card is written. See [saving.md](saving.md).

## Screens

| Screen | Layers |
|---|---|
| Upper | 3D, BG2 (`U000BG2.bgd`, priority 1, palette bank 7) |
| Lower | 3D, BG1 (`U000BG1.bgd`, priority 2, bank 0), the same BG2 scrolled by 256, and sprites (`U000OBJ.obd`) |

- BG1 holds the panel and is 64 tiles wide. The panel slides by scrolling it.
- The white of the way to the ground covers the 3D picture and BG1, but not BG2 or sprites.

## Models

- `/data/Config/SP%03d.dat` names the models, how fast they turn, and the light, for orbit and for
  the ground.
- Models of the ground replace those in orbit in texture memory, in the same place. In all
  477 files the sizes are equal, so nothing else is damaged.
- The stars turn only while space is in view.
- As in [voyage.md](voyage.md), the light is turned by the last matrix of the picture before.

## Comparison with the original

```text
exec 0x020ef168
exec 0x020efa5c
show 0x020f3f00 0x140
show 0x027e0060 0x17c
show 0x020dbac0 0x20
show 0x027e3a00 0x200
```

This probe for [tools/melon](tools/melon/README.md) starts from a save state made before
`0x020ef168`, where the scene begins.

```text
port_trace.py raw > trace
perihelion-tool port begin.ml trace --recording g --pictures ours > replayed
diff trace replayed
pictures.py compare raw ours shots/s FIRST
```

With `--after STATE`, the tool leaves the scene at the end, and prints every variable and table
cell that differs from a save state of the original in the next scene.

To start at another place, change variable 1165 before the scene begins. Each variable has four bytes in memory, and its
value is in the last two of them.

On 2026-12-24, seven recordings matched in state and in every geometry command. All pictures matched,
copies included, except for the copy of the last one before another scene opens. One of them has a
departure with a save, for which the tool needs `--delay 540`.

The recordings start with each of the four views, at five places. They cover both panels,
the way down and up, a special place, remodelling, departure with and without saving, and
a fleet without a flagship. They were made by changing variables in save state 1. After a departure
without saving, all table cells and variables were equal except for `PM_BGM_NOW`, the number of the
music, which ours did not set yet.

In our window, the first station was reached from New Game, and its tavern, elevator, panels, and
departure were tried.
