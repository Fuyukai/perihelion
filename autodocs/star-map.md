# Star map

The game calls this scene MAP3. `StarMap` in `perihelion-game` holds its state, and
`MapView` in `perihelion-view` draws it.

## Passes

As in the dialogue scene, passes alternate between the screens, upper first. The picture
of a pass appears two frames after the frame that ends it.

| Screen | Layers |
|---|---|
| Upper | BG0 (3D, priority 3), BG1 (`P000BG1.bgd`, priority 1, palette bank 0), BG2 (`P000BG2.bgd`, priority 1, palette bank 8) |
| Lower | BG0 and BG1, with BG1 scrolled down by 256 |

- There are no objects. BG2 is the emblem of a nation, and BG1 covers it.
- The original copies BG1 to the screen on upper passes only, and BG2 on lower passes only.
  So the buttons show as of the last upper pass, and the emblem changes one upper picture
  late.
- The backdrops sway with the frame counter as it was before the picture was counted.
- A button keeps a look for at least 2 steps, or 12 if it was pressed.

## Input

- Buttons on the lower screen are found in `P000.hit` at the point where a touch starts
  (`0x027e0078`, `0x027e0074`). They count only while the curtain is open.
- Places are picked with a touch that is held (`0x027e0070`, `0x027e006c`), within 10 dots,
  if the place shows clearly.
- Up and R look at a deeper layer, Down and L at a shallower one. The view covers a tenth of
  the way on each lower pass.
- Launch and return have no keys.

## Route

- Only open places that the end of the route is connected with can be picked. The place
  before the end takes the end away.
- Variable 1169 says how the map opens: 0 at a place, 1 underway on the route as it is, 2 the
  same but with only its first two places, 3 between the places in variables 1168 and 1165.
- Underway, picking the place that was left turns the fleet around.
- **Different from the original:** if 1169 is 2, variable 1273 forbids Return, and the fleet has not moved since Launch
  (1166 equals 1187), an event has refused the route. Ours then opens as with 0, at the place the fleet is at, and
  allows Return. The original keeps the first leg. See
  [original-bugs.md](original-bugs.md#a-refused-route-stays-on-the-star-map).
- When a route gets shorter, the original writes the new end over the old one. The entries
  after the end are left over, and are kept because scripts and scenes can read them.
- Launch runs `0x1a5`, and its route passes through the shared router.
- Return leads to NAVI if the fleet is underway, to SPACEPORT at a planet, and to [MAP4](void-gates.md) at a gate.
  It gives up the changes to the route only if the fleet is underway. Variable 1273 turns it off.

## Looks

- `SP%03d.dat` holds the models of a place. If the file is missing, as for 271, the original uses
  what the place before it had.
- The light comes from the AREA file, words `0x50` to `0x64`, and is set once on entry.
  Its direction matches here.
- NAVI sets its light on every pass, while the matrix of an earlier model is still in place.
  SPACEPORT is said to do the same. The geometry engine keeps
  its matrices between commands, so the lights have to be sent at the same point as in the
  original.
- Names of places exist only as models, not as text. Their letters, the rings around places, and
  the dots between places are thin polygons, so they show how a renderer treats edges. See
  [rendering.md](rendering.md).

## Comparison with the original

```text
exec 0x020edcc8
show 0x020dbae0 0x170
show 0x020f3e20 0x3c
show 0x027e0060 0x17c
show 0x02074134 0x18
```

This probe for [tools/melon](tools/melon/README.md) runs from a save state made just before the
map opens. The driver's `geometry` command also records what is sent to the 3D hardware.

```text
map_trace.py raw > trace
perihelion-tool map start.ml trace --recording g --pictures ours > replayed
diff trace replayed
pictures.py compare raw ours shots/s FIRST
```

On 2026-12-24, five recordings with 1,000 pictures matched in state, in every geometry
command, and in every pixel. Their copies with fewer colours, which the original shows
in turn with them, matched too outside of fades (see [rendering.md](rendering.md)). They cover all four ways to open the map, two star systems
besides the first, picking, turning around, changing layers with keys and touches, launching,
and returning. They were made by changing variables in save state 7, not by playing.
