# Sharp pictures

The original draws everything in 256 by 192 pixels. With "Sharp" on, the window draws scenes in three
dimensions with the graphics card, in the size at which the window shows them. Text and other flat art keep their
pixels. Only the pictures change, as with "Smooth", and both work together.

## How it works

- `SpaceScene::mesh` turns the commands of a scene into a `Mesh`. It uses the same `Geometry` as the software
  renderer, so lights, matrices, and clipping are shared.
- `Picture::panes` turns the flat layers into what lies in front of the scene and what lies behind it.
- `crates/gpu` draws the mesh, and then puts the panes around it. Each pixel of the window is the average of
  2 by 2 points, or a single point without "Antialiasing" (see Speed in `browser.md`).
- Textures are decoded in the shader, from a copy of the texture memory. They are not smoothed, as on the DS.
- Depth is the distance, as on the DS. Translucent polygons keep their order, and the stencil keeps those of one
  group from covering each other.
- Lines around polygons are half a pixel of the original wide.

## How polygons become triangles

The original fills polygons line by line, after it has cut them at the edges of the screen. If the texture of a
quadrilateral is uneven, what it shows depends on where it was cut. In a larger picture this is visible: some panels of
the sky at Popash slid by up to 2.7 pixels of the original while they crossed the edge. The dome turns once in about
16,400 passes, and only a few of its panels are uneven, so this came and went.

`space/surface.rs` starts from the corners before the cut. Uneven quadrilaterals become a grid of small triangles, and
others are divided along the same diagonal every time. The triangles are cut afterwards, without rounding. The texture
then stays in place on the model, but near the edges it can differ slightly from the original. Polygons that face the
screen keep the corners of the original, which flat art needs.

The window shows whole multiples of the original's size, so that the pixels of flat art stay even. A window for
3 times the size needs 768 by 1152 pixels and the bar below it.

## Even light

In the hardware, the highlight of a light starts at full strength as soon as the light reaches a corner, and drops to
nothing where it would be brightest, because the number overflows. Normals and lights are rounded too. If a light only
grazes a corner of a large model, rounding decides in each step whether it is lit, and a whole patch flickers. This is
strong at the planet of Perekop, where the light is longer than usual, and turns with the planet. The original does this
too: 2,398 of 2,400 pictures of Perekop from melonDS were equal to ours in its size, and the other two are from before the scene.

Sharp pictures use `Lighting::Even` instead. It does not round, the highlight fades in with the light, and nothing
overflows. In 4,000 passes at Perekop, no corner of the mesh blinked by more than 2 of 511. Before, it was up to 192. With "Sharp"
off, steps stay as in the original, flicker included.

Between two steps, "Smooth" also turns the light, which hangs on the last matrix of the picture before.

## Flat art made of polygons

Some scenes draw text, boxes, and lines as polygons that face the screen. Drawn at a finer size, their pixels
would become uneven, and neighbours in the texture would show at their edges. If a scene has upright polygons that
show their texture pixel by pixel, all its polygons that face the screen go to whole pixels of the original.
Thin slanted lines are widened to one of its pixels. This concerns TEXT, LIBRARY, PLAN, CHREDIT, SHIPEDIT,
WEPEDIT, and CVEDIT. The names on the star maps are not among them, and become sharper.
MAP3 says so itself (`SpaceScene::without_flat_art`): while its layers change, signs grow and shrink past the size of their textures, and
the whole map would jump to whole pixels for a step or two.

## Why emulators flicker at higher resolutions

The DS has one 3D engine for two screens. The original draws one screen in each frame, and shows the other from a
copy that display capture made, in 256 by 192 pixels. An emulator that draws at a higher resolution, but
keeps the copy at that size, shows a sharp picture and a coarse one in turns. This follows from how the original draws,
and was not looked at in an emulator. We draw both screens directly and have no such copy.

## Pictures made from earlier ones

The monitor in NAVI and GAME shows an earlier picture of the upper screen, and glints lie on the white spots of an earlier picture of the same
screen. The software renderer has to draw those pictures once more. With `Renderer::Hardware`, `GameView::step` gives them a name
instead (`Keepsake`), and the rest happens in `crates/gpu`:

- An `Album` keeps the last four of each screen in 256 by 192 pixels, without the curtain. A picture goes in when it is first drawn. With "Smooth",
  that can be up to half a step after it. If one was never drawn, the last one before it is taken.
- A `Relay` says where the monitor's texture is. `relay.wgsl` writes the picture there, into the memory for textures.
- `Glitter` says where to look for white spots. `compose.wgsl` looks there, and puts the sprites on. `Pane::BARE` marks
  pixels where other sprites are in front, or where a window hides them.
- The upper screen has to be drawn before the lower one.

For the first pictures after "Hardware rendering" was switched, both can be missing.

On 2026-12-31, over 400 passes of each of six battles, 91 to 95% of the pixels with glints in the usual pictures had them in sharp ones as well, and there were
about as many in total. In ENCOUNTER, with few glints, it was a third. A spot has to be exactly white, and the light is not quite the same in both
renderers, which is probably why.

## Limits

- Pictures that the original copies from a screen stay in their size: the monitor in NAVI and GAME, and glints.
- More than 128 glints can show at once. The original stops there, which only matters where a sixth of the screen is white.
- While the camera is flown, the monitor shows what it sees, and not what the ship's own camera does.
- Flat art made of polygons moves by whole pixels of the original.
- Wireframes and polygons that only draw at an equal depth are missing. No scene used them in whole runs.
- Fog is implemented, but was never seen: only the room of a melee has it, and the comparison does not reach that.
- It has only run on drivers that draw in software (Vulkan, OpenGL, and WebGL) here. The owner uses it on a graphics card.

## Checks

`tools/sharp` opens every scene, draws it with both renderers, averages the larger picture down, and prints how much they
differ. With a directory, it keeps the pictures:

```text
cd autodocs/tools/sharp && cargo run --release -- ROM SAVE [DIRECTORY [SCALE]]
```

It draws a few passes before each moment as well, because of the monitor and the glints. `WGPU_BACKEND=gl` tries OpenGL.
It asks for the limits of WebGL2. On 2026-12-25 the scenes differed by 0 to 8.3 of 255 on average, because of finer
detail. In the window, TITLE, SPACEPORT, MAP3, and NAVI were looked at, with touches, the option on and off, and
several sizes. The software renderer had not changed (`tools/digest/compare.sh`).
