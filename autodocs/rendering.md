# Rendering

A software renderer in `crates/graphics` draws with the accuracy of the DS. It is the reference, and all
comparisons with the original use it. The window can also draw larger pictures with the graphics card. See
[sharpness.md](sharpness.md).

Scenes are turned into planes, sprites, and geometry commands in `crates/view`.

## Three dimensions

`Geometry` takes the commands of the DS geometry engine and makes polygons.
`draw` turns them into pixels with six bits per component and five of alpha. The
models in the ROM hold such commands, and the game sends the rest itself.

Only what the dialogue scenes use is implemented. In 7 segments, that was:

- Anti-aliasing, blending, and highlights are on (`DISP3DCNT` is `0x1b`).
  Depth is the distance (W), and translucent polygons keep their order.
- Textures of formats 3, 4, and 6. Formats 1, 2, and 7 are implemented, but no
  recording has used them yet.
- Lines around polygons, which only LIBRARY uses. An edge gets the colour of its group if a neighbour is of
  another group and farther away. It then covers half of its pixel.
- Fog, which only the room of a melee uses. It covers opaque polygons that ask for it, and translucent ones over them. It comes
  after the lines around polygons and before the smoothing of edges.
- No shadows, shininess table, or generated texture points. Drawing
  must be extended if a later scene needs them.

### Renderers of melonDS

The software renderer of melonDS and its OpenGL renderer with compute shaders fill the
edges of polygons as the DS does, and ours follows them. Its classic OpenGL renderer leaves
that to the graphics card, so thin polygons come out thinner. The names on the star map show
this best. Pictures from the classic renderer, including the one inside save state 7, are no
reference for shapes.

## Colours on screen

The original shows each picture as it is drawn, with six bits per component, until
the next pass ends. Then it shows a copy from display capture, which keeps five bits, while the 3D
hardware draws the other screen. So colours alternate slightly: the background
of the star map is 12 of 255 blue in one and 8 in the other.

`Frame` gives both. The window shows only the copy, because the alternation would flicker.
The brightness of the whole screen applies after the copy is made.

## Comparison with the original

`geometry` in [tools/melon](tools/melon/README.md) records the commands of the
original, and the picture that melonDS draws from them. This command draws the
same commands, and lists the pictures that differ:

```text
perihelion-tool geometry PREFIX [--pictures DIRECTORY]
```

It checks the renderer only, not which commands we send. A frame takes 200 KiB, so
recordings grow quickly.

On 2026-12-24, 2,558 of 2,600 pictures from segments 18, 20, 22, 189, 1934, 5821,
and 8681 matched in every pixel. The other 42 show the title screen's box, whose
lights were set before the recording started.

The behaviour of the hardware was learned from the source of melonDS 1.1, which is
also what the pictures are compared with. Where melonDS differs from a DS, so do we.
