# Bugs in the original

What we found wrong, unfinished, or odd in the original game (USA version) while rebuilding it. It
is meant to be read by people, as material for an article. Add to it whenever something turns up.

Each entry says how sure we are:

- **Recorded**: seen in the original running in melonDS, usually because our version only matched
  once it did the same.
- **Read**: found in the program, a script, or a file, but not watched as it happens.

Whether something was a mistake or a choice is our judgement. Unless an entry says otherwise, our
version does the same as the original.

## Players can notice

### Models are lit from the wrong direction

*Voyage (NAVI) and space port (SPACEPORT). Recorded.*

The DS turns the direction of a light by the matrix that is loaded when the light is set. Both
scenes set their light at the start of a picture, before they load a matrix of their own. So the
light is turned by the last matrix of the picture before, which belongs to the *other* screen.
Ships and stations are lit depending on what the other screen has just drawn.

The star map sets its light once, on entry, and is not affected. Details: [voyage.md](voyage.md).

### Menu buttons light up only half of the time

*Space port. Recorded.*

The scene draws the two screens in turn. A button of the menu (System, Battle Sim, and so on) only
lights up if the touch falls on a pass for the lower screen, which is about every second one. Depart
shows its lit picture for one picture at most. The labels of the panel (Save, Load, and so on)
always light up, which suggests that all of them were meant to.

Ours has a switch, "Lit buttons", that makes them light up every time.

### Dialogue choices have a flash that never plays

*Dialogue (TEXT). Recorded.*

The sprites of the dialogue scene (`T000OBJ.obd`) include a choice box that flashes when it is
chosen, as animation 3. The program never shows it. "Lit buttons" turns it on in ours.

### Grown-up crew members have no voice

*Cutscenes in battles. Recorded.*

The name of a voice recording depends on whether the speaker is a man or a woman, and a child or an
adult. The program looks at the sex both times, and never at the age. So the adult voices, whose names
start with `MX` and `LX`, are on the cartridge but never play for ordinary crew members. The
main characters have voices of their own, and are not affected.

Ours plays the same voices as the original. Details: [sound.md](sound.md).

### The fifth ship switches off a display

*Voyage. Recorded.*

The number of fighters on the fifth ship uses the same animation slot (`0x53`) as one of the small
moving displays of the cockpit. With five ships in the fleet, that display is missing.

### A place borrows the looks of another

*Star map (MAP3). Read.*

The file `SP271.dat`, which says how place 271 looks, does not exist. The program does not notice, and
uses what it read for the place before. How place 271 looks therefore depends on its neighbours.

### The first ship does not shine

*Title screen (TITLE). Recorded.*

The title screen never chooses the colours of highlights. After the console was switched on they are
all black, so the ship has none. Back from the title menu it shines, in the colours of the region
that the menu showed, and not in those of its own.

### The camera of a melee cannot look up or down

*Battle (GAME), in a melee. Recorded.*

Up and down are meant to tilt the camera, by up to 1,000 units (about five degrees) either way. The program limits the
angle to between 1,000 and 1,000: the lower limit lacks its minus sign. So the camera always goes to the
highest angle, and both buttons do nothing. Left and right have the same limits, with the sign, and work.

### Posts are hard to touch

*Edit Crew (CHREDIT). Recorded.*

Touches on a post only count from the middle of its name to a little below it, 16 pixels of the 24 that a
post takes. The upper half of the name and the picture of the person do nothing. The file with the areas
(`ASCR000.hit`) seems to be a few pixels too low for the chart. Ours has a switch, "Large touch areas", that makes
the whole row count.

### Everybody wears the enemy's uniform

*Battle, in a melee. Read.*

Both crews are drawn with one texture, which is chosen by the enemy's leader. It has colours for both sides, but the
look of the player's crew depends on whom they fight. This may be a choice, to save memory.

## Hardly visible

### Sounds from the wrong place

*Battle. Recorded.*

The loudness of a sound depends on the distance from the camera. While the small view shows the target in the corner of the upper
screen, the program leaves the target's position at that of its little stage. Sounds and effects of the target
in that moment come from there, and not from where the ship is.

### The brightness changes in the middle of the picture

*Title menu (TITMENU). Recorded.*

In one of the pictures compared, the brightness of the screens changes two lines too late, so the
top two lines still have the old one.

### Pictures that are late

*Several scenes. Recorded.*

- The emblem of a nation on the star map changes one picture late, and its buttons can too. Each plane
  is copied to the screen only on the passes of one of the screens.
- The colours that pulse on ships during a voyage are one picture late.
- Buttons and signs in the database (LIBRARY) show one pass late.
- The list with its buttons after a battle (RESULT) shows one pass late, and so do the panels above it.
- On the screen for modules (SHIPEDIT), the name of the chosen module is one pass behind the rest of its description.
- On the screen for weapons (WEPEDIT), an old model is drawn once with the texture of the next one. Ours does not copy this.
- On the same screen, the last letter of a long name stays after the slot is emptied.
- On the screen for fighters (CVEDIT), plus still works when it looks off because the ship has no room. The player pays for
  fighters that never take part in a battle.
- On the same screen, a ship whose fighters the player has no blueprint of seems to have none, and Finish removes them.
- On the same screen, an old model is drawn once with the texture of the next one, too. Ours does not copy this.
- What is far away on the title screen (TITLE) turns one pass later than the ship.

### Turning forwards falls one step short

*Cutscenes. Recorded.*

To turn a camera from one angle to another, the program looks for the shorter way. Backwards it is
right. Forwards it is one unit short, of 65,536 in a full turn. It subtracts from `0xffff` where
`0x10000` is right.

### Models move because of the wrong cast

*Cutscenes. Recorded.*

Each screen has a cutscene with its own cast. Whichever screen is drawn, the program advances the models
of the *lower* one. It takes the list of which ones move from the screen that it draws. A model of
the lower screen therefore moves at double speed if the model with the same number above has a
motion, and those above never move.

### Cameras that read past the end of their file

*Cutscenes. Recorded.*

35 camera files, such as `CAM29029`, have only one entry, without a time. The program looks for the next
one, reads past the end of the file, and drifts slowly towards whatever is in memory there. It
shows in segments 20 and 189 of the script.

Ours holds the camera still instead.

### Only one thing can happen at a time

*Cutscenes. Read.*

If a cutscene has several events for the same moment, only the first happens.

### Particles that never start

*Effects of cutscenes. Read.*

Some effects name a shape that does not exist. The program then searches for a free place for the
particle in vain, and the rest of the effect does not appear either.

### The fleet is drawn many times

*Star map. Recorded.*

The sign for the player's fleet is drawn once for each place on the map, always at the same spot. Its
animation also advances each time.

### Choosing a gate is heard several times

*Map of the galaxy. Recorded.*

Choosing a star system asks for the same sound effect once for each line of the list, all in the same picture. Up to five are
asked for at once.

### A fade that does nothing

*Sound. Read.*

Scripts can start a recording with a fade. The number is passed on, and nothing uses it.

### Four silent effects

*Sound. Read.*

Sound effects 25 to 28 are in a collection that is only in memory during battles. Anywhere else,
asking for them does nothing.

## Mistakes in the scripts and files

### A code without its number

*Segments 53 and 54. Read, and the behaviour of the code was recorded.*

The code `\c,8` stands there without the number that it needs. The program never moves past it, so the
later codes of that page do not act.

### The letter "i" can hide a command

*All scripts. Read, and checked by running the original interpreter.*

Commands start with `[`. The program looks for that byte, but a character of text has two bytes, and
the second one of "i" happens to be the same as `[`. If a command follows an "i" directly, the
program can miss it.

### Choices that are counted wrong

*Six segments. Read.*

The script says how many choices follow, and in six segments the number is wrong. It does no harm,
because the program counts for itself.

### Leftovers in the route

*Star map. Recorded.*

When the player takes back the end of a route, the entries behind the new end stay in the list. Scripts can
still read them, so ours keeps them too.

## Saving

### One damaged save in 256 passes as intact

*Read.*

Saves are protected by a checksum of only eight bits, stored in 32. Damage at random therefore goes
unnoticed once in 256 times, and the program then trusts everything in the file.

### Settings are lost without a save

*Read.*

Done in the settings does not write anything to the card. The settings go there with the next save, and are gone
if the console is switched off before that. This may be deliberate.

## Left behind by the developers

These are no bugs, but good material.

- The names of all 2,096 script variables are on the cartridge, in `SpaceShip.h`. Much of what we know
  comes from them.
- After the last string of the script file come the Japanese names of all 945 script groups, and labels
  for cutscenes, characters, sound effects, and music.
- Cutscenes can start music with event 3, but none does.
- A choice can have a condition for being offered, but no script uses that.
- The original fades 16 colours for portraits that nothing shows.
- Ships of the same type each load their own copy of the same texture.
- The screen before a battle prepares 100 specks of dust and never draws them. It also listens to the direction keys, but
  nothing uses the result.

## Looked like bugs, but are not

- **Colours that alternate.** Each picture is shown twice: as the 3D hardware draws it, and as a copy
  with fewer colours. The background of the star map alternates between 12 and 8 of 255 in blue.
  This comes from showing 3D on both screens, for which the DS has only one 3D engine.
- **Thin lines on the star map.** The classic OpenGL renderer of melonDS draws them thinner than the DS rules
  for edges ask for. See [rendering.md](rendering.md).
- **A white screen forever after loading.** Loading a finished game from a space port hangs in TEXT. We only
  got there by changing the memory. A real save of a finished game is at place `0x1cf`, and
  the list refuses to load that one from a port. The developers seem to have known.
- **A white screen with five different ships.** The voyage did not load with such a fleet. It was made by
  changing a save state, with a ship taken from an enemy, so this may never happen in the game. Not
  looked into.
- **A silent space port after loading.** A save remembers the number of the music. The original always stores it.
  Ours did not before it had sound, so those saves stay silent until the space port opens, in the
  original as well.
