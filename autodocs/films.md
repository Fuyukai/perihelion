# Films and logos

LOGO, LOGO2, and MOVIE are in overlay 5 of the original. `Logo` and `Movie` in `perihelion-game` hold
their state, and `LogoView` and `MovieView` in `perihelion-view` draw them. `crates/film` decodes films,
and `crates/sound` plays their sound.

## What happens when the console is turned on

| Scene | Shows | Then |
|---|---|---|
| LOGO | `SEGA_logo` | MOVIE with film 2 |
| MOVIE | film 2, `pglogo`, with sound | MOVIE with film 3 |
| MOVIE | film 3, `nmlogo`, without sound | LOGO2 |
| LOGO2, three times | `logo` (Mobiclip), `CRI_logo`, `Nintendo_logo` | itself, then MOVIE with film 0 |
| MOVIE | film 0, `OPT001`, the opening | TITLE |

- Film 1, `EDD001`, is the ending. A script asks for it, and it goes on to TEXT.
- In the original, LOGO4 comes between the ending and TEXT. It shows nothing. Ours leaves it out.
- After a reset of the program, LOGO goes straight to TITLE. The word at `0x027ffc20` tells the
  two apart. `Game::new` turns the console on, and `Game::at_title` is what a reset does.
- `0x020dbaf0` has the number of the film, and `0x020dba54` the number of the logo in LOGO2.

## LOGO and LOGO2

They start at `0x020ee7a8` and `0x020eec30`, and their loops are `0x020ee984` and `0x020eed74`.

- The curtain opens. From the next pass on, passes are counted.
- The scene ends at 180, or from 91 on with a touch, A, or Start. The curtain closes as usual.
- The lower screen is white.

## MOVIE

It starts at `0x020effc0`, its loop is `0x020f0268`, and it ends at `0x020f03b0`.

- The upper screen shows 24 pictures per second, so one stays for 2 or 3 pictures of the screen.
  Both screens do not take turns here.
- The lower screen is black for the opening and the ending, and white for the logos, from the start.
- The loop goes around once for each picture of the film, and not for each of the screen. The curtain
  opens by one step each time.
- With sound, the first five rounds only read ahead. The first picture shows when the curtain has
  six steps less, together with the first sound.
- The sound chip plays 0.12% to 0.26% faster than the header says, because its period is rounded down.
  So the pictures have to keep up. A round whose stock of sound is no more than
  `3 * (blocks per picture + 1)` blocks shows nothing and goes on at once, but never two in a row.
- It ends five rounds after the last picture was read, without closing the curtain.
- A touch, A, or Start ends it once more than 30 rounds have passed. Nothing ends the ending early.

## Sound in films

The header has the format at `0x18`, the number of channels at `0x1a`, the samples per second at
`0x1c`, and the offset of tables at `0x24`. All films with sound use format 1 with one channel.

- The word before each picture has the number of blocks of sound in its lowest 14 bits. The blocks
  come after the picture. After a picture that can be decoded on its own, 4 bytes come first.
- A block gives 128 samples. It is decoded in `0x0205047c`: a header with the coefficients of
  a filter, pulses, and a repetition of what came before.
- The tables take `0xc34` bytes.
- The sound chip plays it with the period `0xffb0ff` divided by the rate, at full volume in the middle.

## Comparison with the original

`perihelion-tool boot` plays the start of the game. Record the original in
[tools/melon](tools/melon/README.md) without `load`:

```text
exec 0x020ee7a8
exec 0x020eec30
exec 0x020effc0
sound s
run 360
record 1500 shots/p
```

```text
run 1757
poke 0x020dbaf0 1 4
run 2
record 100 ending/p
```

The second script shows the ending in place of the opening.

On 2026-12-25:

- Every pass of the four logos matched, 848 in all, from the first step of the curtain to the last.
- Every picture that ours shows of films 2 and 3, and of the opening up to the end of the recording,
  is in the recording in the same order and with the same brightness.
- Later parts of the opening and the ending, 100 frames at each of four places, only had
  pictures that our decoder gives, in order.
- The opening takes 15,119 frames in the original, and 15,118 in ours. The original drops 28 pictures in it and
  5 in the ending. Ours drops 13 and 5. Most of the others make up for pictures that the
  console decodes too slowly.
- The sound of film 2 matched for 163,339 samples, all but its end.
- All 140 passes of a logo matched that a touch ended, after another one that came too early. In film 2, too, a
  touch in round 20 did nothing, and one after 100 frames ended it at once.

## Differences

- The original takes about 5 to 12 frames to load each scene. Ours starts at once.
- The original does not wait for the screen to change the picture of a film. So some of its frames show two
  pictures, one above the other. Ours never does.
- Whether a picture stays for 2 or 3 frames depends on when in a frame the original starts the film. Ours
  always starts in the same way.
- The last twentieth of a second of the sound differs, where the buffer of the original runs out.
