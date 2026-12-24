# Voyage

The game calls this scene NAVI. `Voyage` in `perihelion-game` holds its state, and
`VoyageView` in `perihelion-view` draws it.

## Travel

- Passes alternate between the screens, upper first, as in the other scenes.
- Script `0x171` runs on every 16th pass, or on every 4th if variable 2059 is set. It says
  how far the fleet gets (1167) and what remains until the next place (1166). In between, the
  fleet covers an equal part on each pass. While hurrying, the script runs on every pass.
- Its route can stop the voyage: arrival at a place runs `0x1a2`, and enemies and
  events lead to their scenes through the shared router.
- Each run of the script exhausts the crew (`0x9a`). From New Game through place 73 to 74 without
  a stop, the exhaustion is 3660 of 5000 on arrival, as in save state 1. Leaving a space port clears it.
- At a place that is not the end, the route moves up by one and the voyage goes on.
- L, R, or the upper right button hurries. B or the lower right one opens the map. The upper
  left one changes the monitor, and the lower left one what the upper screen shows.

## Screens

| Screen | Layers |
|---|---|
| Upper | 3D (priority 3), `E000BG2.bgd` (priority 0, palette bank 8), and sprites `E000OBJ.obd`, which show only in columns 4 to 239 of the first 24 rows |
| Lower | 3D, `E000BG1.bgd` (priority 1, bank 0), which glows over the scene, and BG2 scrolled down by 256 |

- Pictures of the moving displays leave out cells that stay the same. What shows
  depends on all earlier steps of a round.
- The original keeps the fighters of ship 5 in the same animation slot (`0x53`) as the first
  display, so that display is missing with five ships. Ours does the same.
- Colours on ships and in the cockpit take turns and pulse with the frame counter. Those of
  the ships are one upper picture late.
- Ships of the same type each have their own texture.

## Lights

The light is sent at the start of each pass, before any matrix is set. It is turned by the
last matrix of the picture before, which belongs to the other screen. When a view starts in
the middle of a voyage, it first runs the commands of the picture before.

## Monitor

It shows a film (`MOB.mo`), one picture for each upper pass, or a quarter of the size
of what the upper screen showed two upper pictures earlier.

Films (`crates/film`) are MODS files of version N3 with Mobiclip pictures. The header gives
the number of pictures at `0x08`, the width at `0x0c`, the height at `0x10`, and the
pictures per second at `0x14` in 8.24 fixed point. A table (offset at `0x28`, length at `0x2c`) lists
the pictures that can be decoded on their own. Each picture starts with a word that has its
size above bit 14. Sound is not read yet. All six films decode without an error, but only the
monitor's has been compared with the original.

## Comparison with the original

```text
exec 0x020f0674
show 0x020dbae0 0x170
show 0x027e0060 0x17c
show 0x02074134 0x18
show 0x027e3a00 0x600
```

This probe for [tools/melon](tools/melon/README.md) starts from a save state made just before
the first pass.

```text
navi_trace.py raw > trace
perihelion-tool voyage start.ml trace --recording g --pictures ours > replayed
diff trace replayed
pictures.py compare raw ours shots/s FIRST
```

On 2026-12-24, six recordings with 1,333 passes matched in state, random numbers, and every
geometry command. All 2,516 pictures matched, copies included, except for the copy of the
last one before the map or another scene opens. They cover all buttons, L and B, both views
of up to five ships, both travel intervals, passing a place, and a gate as the goal. They were
made by changing variables in save state 5, not by playing, and all of them are in region 1.
Arriving at the end of a route has only been tried in our window.
