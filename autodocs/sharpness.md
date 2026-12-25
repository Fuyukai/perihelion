# Sharp pictures

The original draws everything in 256 by 192 pixels. With "Sharp" on, the window draws scenes in three
dimensions with the graphics card, in the size at which the window shows them. Text and other flat art keep their
pixels. Only the pictures change, as with "Smooth", and both work together.

## How it works

- `SpaceScene::mesh` turns the commands of a scene into a `Mesh`. It uses the same `Geometry` as the software
  renderer, so lights, matrices, and clipping are shared.
- `Picture::panes` turns the flat layers into what lies in front of the scene and what lies behind it.
- `crates/gpu` draws the mesh, and then puts the panes around it. Each pixel of the window is the average of
  2 by 2 points (`POINTS`).
- Textures are decoded in the shader, from a copy of the texture memory. They are not smoothed, as on the DS.
- Depth is the distance, as on the DS. Translucent polygons keep their order, and the stencil keeps those of one
  group from covering each other.
- Lines around polygons are half a pixel of the original wide.

The window shows whole multiples of the original's size, so that the pixels of flat art stay even. A window for
3 times the size needs 768 by 1152 pixels and the bar below it.

## Flat art made of polygons

Some scenes draw text, boxes, and lines as polygons that face the screen. Drawn at a finer size, their pixels
would become uneven, and neighbours in the texture would show at their edges. If a scene has upright polygons that
show their texture pixel by pixel, all its polygons that face the screen go to whole pixels of the original.
Thin slanted lines are widened to one of its pixels. This concerns TEXT, LIBRARY, PLAN, CHREDIT, SHIPEDIT,
WEPEDIT, and CVEDIT. The names on the star maps are not among them, and become sharper.

## Why emulators flicker at higher resolutions

The DS has one 3D engine for two screens. The original draws one screen in each frame, and shows the other from a
copy that display capture made, in 256 by 192 pixels. An emulator that draws at a higher resolution, but
keeps the copy at that size, shows a sharp picture and a coarse one in turns. This follows from how the original draws,
and was not looked at in an emulator. We draw both screens directly and have no such copy.

## Limits

- Pictures that the original copies from a screen stay in their size: the monitor in NAVI and GAME, and glints.
- Flat art made of polygons moves by whole pixels of the original.
- Wireframes and polygons that only draw at an equal depth are missing. No scene used them in whole runs.
- Fog is implemented, but was never seen: only the room of a melee has it, and the comparison does not reach that.
- Large models with few corners, such as the planet and the clouds at Popash, get brighter or darker in one step at a
  corner. The highlight of a light starts at once when the light reaches a corner, as in the hardware. The pictures
  in the original's size do the same.
- It has only run on drivers that draw in software (Vulkan and OpenGL) here. The owner uses it on a graphics card.

## Checks

`tools/sharp` opens every scene, draws it with both renderers, averages the larger picture down, and prints how much they
differ. With a directory, it keeps the pictures:

```text
cd autodocs/tools/sharp && cargo run --release -- ROM SAVE [DIRECTORY [SCALE]]
```

It asks for the limits of WebGL2. On 2026-12-25 the scenes differed by 0 to 7.7 of 255 on average, because of finer
detail. In the window, TITLE, SPACEPORT, MAP3, and NAVI were looked at, with touches, the option on and off, and
several sizes. The software renderer had not changed (`tools/digest/compare.sh`).
