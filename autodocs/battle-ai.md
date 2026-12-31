# How the enemy decides

Read from the scripts, with the numbers of all 398 fleets in `/data/enemytbl`. [battle.md](battle.md) tells how the rules as a
whole were compared with the original. The odds here have not been measured.

## The number of a fleet

Column 54 (`IPT_AI_ENEMYI`) of a fleet's first ship has seven weights from 0 to 3, as digits in base 4, the lowest first. Group `0x155`
takes them apart: barrage, normal fire, dodge, fighters, anti-air, special commands, melee.

| Number | Fleets | Barrage | Fire | Dodge | Fighters | Anti-air | Special | Melee |
|---|---|---|---|---|---|---|---|---|
| 807 | 123 | 3 | 1 | 2 | 0 | 3 | 0 | 0 |
| 0 | 36 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| 679 | 27 | 3 | 1 | 2 | 2 | 2 | 0 | 0 |
| 935 | 27 | 3 | 1 | 2 | 2 | 3 | 0 | 0 |
| 39 | 26 | 3 | 1 | 2 | 0 | 0 | 0 | 0 |
| 791 | 20 | 3 | 1 | 1 | 0 | 3 | 0 | 0 |

77 more numbers have 11 fleets or fewer each. Only 13 fleets have any weight for melee.

Other numbers are for one opponent: 20001 (fleets 18, 39, and 80) flees, 20004 (15 to 17) is Panfilov, and 192 (62)
only sends fighters, with a full gauge, and dodges while the player's gauge is above 7000.

## A decision

Group `0x2c4` runs in every twelfth step of the battle.

1. **Plan** (`0x2c5`, `0x2c7`). One of barrage, fire, fighters, special, and melee, at random by weight. What is impossible
   counts as 0. Some special commands add 2 to both kinds of fire, or to fighters.
2. **Carry it out.** It waits for the gauge, and until half of its weapons reach, or any of them once the gauge is full. Fire
   starts at 3000 in 7 of 10 cases, and else at about 6000.
3. **Lose patience.** A counter of 70 falls by 1 for each decision, by 2 more if its gauge is at 7000 or fighters attack it, and by 3 more if it is
   in range. At 0 it tries the plan at once in 7 of 10 cases, and then makes a new one.
4. In 1 of 10 cases it drops an order that is waiting.

Three things interrupt a plan:

- The player's gauge passes 6000, enough for a barrage: it dodges, with a chance of a third for each point of weight.
- The player's fighters are out: it plans anti-air fire, with the same chance.
- The battle starts: it plans fighters, with the same chance.

It looks at the player's stance in one place only. If it is about to fire a barrage at a fleet that dodges, 1 of 3 become normal fire.

## The target

Group `0x215`. In 9 of 10 cases it is the Hestia (hull 30), if she is there. Otherwise the front row in 16 of 20 cases, the second in
3, and the third in 1, and a random ship in that row.

## Melee

Column 55 has four decimal digits, the lowest first: the routine with more than two thirds of the crew, in the middle, with less than a third, and
an order that the fleet avoids. Group `0x18f` has the routines:

| Digit | What it orders |
|---|---|
| 0 | One of 1 to 6, at random each time |
| 1 | What beats the player's current order |
| 2 | The player's current order |
| 3 | What loses to the player's current order |
| 4 | Its own, in the order Leader, Shoot, Slash |
| 5 | Anything, at random |
| 6 | Its own, in the order Leader, Slash, Shoot |
| 7 | Its special attack in 5 of 11 cases |
| 8 | Retreat in 5 of 11 cases |
| 9 | Anything, at random and without a pause |

126 fleets have 0, 104 have 846, 74 have 855, and 29 have 555. While its order wins, a fleet keeps it until the player gives a new one.
The other routines in the category Melee, such as Simple idiot and Great pirate, are never called.

## Likely mistakes

- **Flight** (`0x05b`). A fleet that flees does not notice that its anti-air fire is on already, and so does not use its guns while the
  player's fighters are out. See [the list of bugs](original-bugs.md#a-fleeing-enemy-stops-shooting-while-your-fighters-are-out).
- **Distance** (`0x265`). The routine should pick the range of one of its weapons as the distance to keep, but
  [reads other values of the player's ships](original-bugs.md#the-enemy-keeps-a-distance-that-has-nothing-to-do-with-its-weapons).
- **Special commands that run out of patience** (`0x04f`) are [never given](original-bugs.md#the-enemy-forgets-its-special-command).
- **The routine for a melee** (`0x18f`) is soon always the one for less than a third of the crew, since
  [the crew at the start adds up](original-bugs.md#the-enemys-crew-adds-up-from-battle-to-battle) over all battles.
- **The order for a melee** (`0x2dc`) [asks for the player's permission](original-bugs.md#the-enemy-asks-whether-you-may-start-a-melee).
- **Orders after a withdrawal** (`0x0bb`). If the player withdraws in the step in which the enemy fires, and fails, the enemy
  [gives no more orders](original-bugs.md#a-failed-withdrawal-can-take-away-your-opponents-commands).

[tools/bug_check.py](tools/bug_check.py) shows these in the original interpreter, except for the first. All of them have a [fix](script-fixes.md).

## Movement

Group `0x26b` moves the fleet towards a wanted distance, `VB_DISTA_COM`. It gives a new order every 3 to 22 decisions, and backs away from anything beyond 3,500.

| Situation | Wanted distance |
|---|---|
| Waiting for the gauge | `VB_PLEN_CN_COM`, 50, and a tenth of what the gauge is short of |
| The gauge is ready | The range of one of its weapons, at random, less 20 |
| Dodge, fighters, anti-air | 6,000, as far as possible |
| Melee | 0 |

`VB_PLEN_CN_COM` starts as the range of one of its weapons, less 20, and grows if a shot comes from farther away.

This is with the fixes. Without them, the ranges are wrong, so the movement has no pattern. A fleet that wants a melee starts from its range,
and mostly loses patience on the way, unless the player comes closer.
