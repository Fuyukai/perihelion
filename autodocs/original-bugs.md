# Bugs in the original Infinite Space

A carrier in the second fleet slot can launch fighters faster than the same ship in the
first. A bartender takes your money and tells you that you lost Fame too, but your
reputation is safe. And a military official who claims to have checked your battle
records can pay you for pirates you fought five chapters ago.

These findings come from rebuilding the US version of the game. **Story spoilers follow.**

- [Fixed in the port](#fixed-in-the-port)
- [Fighters and carriers](#fighters-and-carriers)
- [Battles and crews](#battles-and-crews)
- [Training and recruitment](#training-and-recruitment)
- [Story, Fame and rewards](#story-fame-and-rewards)
- [Controls and menus](#controls-and-menus)
- [Ships, maps and animation](#ships-maps-and-animation)
- [Cutscenes and sound](#cutscenes-and-sound)
- [Scripts and saves](#scripts-and-saves)
- [Traces of development](#traces-of-development)
- [Things that looked like bugs](#things-that-looked-like-bugs)

## How we checked

**Recorded** means we saw it in the original game running in melonDS.
**Interpreter** means we ran the original ARM script interpreter with
[the CPU emulator](tools/script_oracle.py), supplying the relevant game state and
choices. These tests isolate what the script does. A suggested route can still need
a full playthrough to establish whether a player can reach that state.
**Read** means we found it in code or data by inspection.

Script groups are in hexadecimal and segment numbers in decimal. The port generally
follows the original, including its quirks. We mention known differences below.
Some of the behaviour may have been deliberate.

## Fixed in the port

Always:

- [Text that ran off the screen](#some-pages-have-more-text-than-the-screen) goes on after a page break. This also ends the
  writes past the list of sprites.
- [Adult crew members](#adult-crew-voices-sit-unused-on-the-cartridge) have adult voices.
- [A stationary camera](#a-stationary-camera-drifts-past-the-end-of-its-file) stands still.
- [The command gauge](#the-command-gauge-has-a-hole-at-one-level) has no hole.
- [Fighters without a blueprint](#finish-can-remove-fighters-you-already-own) show up in the hangar, and Finish keeps them.
- [The fighter shop](#the-fighter-shop-sells-more-fighters-than-fit) only sells fighters that the ship has room for.
- [Sounds of enemy ships](#enemy-ships-sound-as-if-they-faced-the-other-way) come from where their effects are.
- [Long talks with bartenders](#too-many-talks-with-a-bartender-lock-up-the-game) no longer lock up the game, nor does the
  prison on Lari go back in the story.
- [The cockpit display](#a-fifth-ship-switches-off-a-cockpit-display) stays on with five ships.
- [Taps in dialogue](#dialogue-clicks-when-there-is-nothing-to-continue) are silent when there is nothing to continue.
- [The ship on the title screen](#the-title-ship-only-shines-after-a-trip-to-the-menu) always shines.
- [A camera right above or below a ship](#the-title-ship-can-vanish-with-all-of-space) shows it.
- [A route that an event refuses](#a-refused-route-stays-on-the-star-map) disappears from the star map.
- In the weapon and fighter editors, the old model no longer
  [wears the texture of the next one](#parts-of-the-picture-arrive-late).

With an option, on by default:

- **Button animations:** [space port buttons](#spaceport-buttons-light-up-on-alternate-passes) always light up, and so do
  [the choices in dialogue](#dialogue-choices-have-a-flash-that-never-plays).
- **Larger touch areas:** the whole row of [a post in Edit Crew](#aim-low-when-assigning-crew) responds.
- **Fix script bugs:** [two hints](#two-hints-are-not-highlighted) are highlighted, and
  [three sets of scripts](#too-many-talks-with-a-bartender-lock-up-the-game) no longer fill the stack of callers. Thirteen more
  bugs in rewards, payments, and lessons are fixed, and [the crew speaks](#nobody-speaks-while-the-fleet-dodges-and-the-engineer-never-does)
  while the fleet dodges. [Leave](#leave-doesnt-always-leave) leaves, and the status screen shows
  [the current Fame](#the-status-screen-shows-old-fame). [Fleeing enemies](#a-fleeing-enemy-stops-shooting-while-your-fighters-are-out)
  keep shooting, and [a failed withdrawal](#a-failed-withdrawal-can-take-away-your-opponents-commands) takes no commands away: [the list](script-fixes.md).
- **Hardware rendering:** [patches of a planet](#patches-of-a-planet-flicker) fade in instead of flickering.

With an option, off by default, since it changes how hard the game is:

- **Fix balance bugs:** [every carrier](#only-the-flagship-takes-time-to-launch-fighters) takes its time to launch,
  [a dogfight](#most-of-your-fighters-barely-get-hurt-in-a-dogfight) hurts all your fighters, and
  [crews](#on-a-voyage-the-flagships-crew-comes-back-at-once) recover bit by bit on a voyage. The enemy's fighters
  [fly home](#enemy-fighters-use-an-old-speed-on-the-way-home) at their own speed, and the flagship always has
  [its own bonus](#a-new-flagship-leaves-port-with-the-old-ones-bonus). [Gunners](#your-artillery-officers-dont-help-you-hit) help you hit, and
  [maintenance staff](#maintenance-staff-count-twice) count once. The enemy [keeps the range of its weapons](#the-enemy-keeps-a-distance-that-has-nothing-to-do-with-its-weapons),
  and no longer mixes up its [crew](#the-enemys-crew-adds-up-from-battle-to-battle), its [melees](#the-enemy-asks-whether-you-may-start-a-melee), and its
  [special commands](#the-enemy-forgets-its-special-command). [New fighters](#a-squadron-that-was-wiped-out-relaunches-at-once) take their time to launch.

## Fighters and carriers

### Only the flagship takes time to launch fighters

**Interpreter.** Try putting a loaded carrier in the second slot and leaving the
flagship without fighters. On the first launch update the whole squadron goes
straight to flight. It also skips the landing delay on return. The fighters still
have to fly to the enemy and back.

The launch order prepares all five ships. The next script processes the flagship,
advances to ship two, then asks whether it has reached ship five. It only continues
if the answer is yes. The enemy script keeps going while the index is **at or below**
ship five. Compare group `0x2ee`, segment 11886, with `0x243`, segment 9252.

We gave each side two Elegantas carrying 50 fighters apiece. Each ship could launch
16 fighters per update. After one update the sortie counters looked like this.

| Fleet | First ship | Second ship |
|---|---:|---:|
| Player | 16 | 0 |
| Enemy | 16 | 16 |

With fighters on the second ship alone, the fleet switched to flight while the ship
still reported its fighters as stowed. That explains why the [battle](battle.md)
also skips landing time. The landing loop checks all five ships but only waits for
those marked as having launched. We checked timing and state changes. We didn’t test
damage or count the fighters drawn.

### Enemy fighters use an old speed on the way home

**Interpreter.** Outbound, the enemy squadron takes the speed of its slowest active
fighters. On the way back, group `0xee` recalculates the *player’s* speed and moves
the enemy by its last known speed.

We set the player’s speed to 20, the enemy’s to 40 and the enemy’s previous speed to
12. Segment 3910 called the player calculation and the enemy moved from 1000 to 988.
The enemy calculation alone gave 40. One place to look for a visible difference is
a sortie where the slowest enemy carrier sinks before the fighters return.

### Most of your fighters barely get hurt in a dogfight

**Interpreter.** A dogfight splits the damage between the ships by how many of the fighters are theirs. Group `0x2ea`
keeps the number of all your fighters in `VT_GP_2` for this. While it goes through your ships, segment 11850
uses the same variable for the durability that is left of a ship's fighters. From your second ship with fighters
onwards, the damage is divided by that instead. The share often rounds down to nothing, and only
the fixed 10 points that each ship takes are left. The enemy's half uses `VT_GP_3` and is right.

We gave each side five carriers with 50 fighters of durability 120 and strength 30.

| Lost durability | First ship | Each other ship |
|---|---:|---:|
| Player, one round | 35 | 10 |
| Enemy, one round | 35 | 35 |
| Player, 40 rounds | 1,205 | 400 |
| Enemy, 40 rounds | 1,353 | 1,353 |

Your fleet lost 2,805 points in total, and an equal enemy 6,765. With fighters on one ship only, both sides lose the
same. Weaker fighters make less of a difference: with three ships, 20 fighters each, and a durability of 40, it was
10 instead of 19. This only concerns dogfights, not the anti-air fire of ships.

### A fleeing enemy stops shooting while your fighters are out

**Interpreter.** Three enemy fleets (18, 39, and 80) only try to [get away](battle-ai.md). Group `0x5b` orders anti-air fire
if your fighters are out, unless the fleet does that already. But segment 1667 compares
`PB_ECMD_MOV_ST`, the movement, with the number of the command. It should be `PB_ECMD_ST`, as for dodging a few
lines earlier. A movement is never 6, so a fleet with an anti-air weapon gives the same order again each time
and never reaches the part that fires its guns.

With a full gauge, weapons in range, and anti-air fire already on, it ordered normal fire while your fighters were on
board, and anti-air fire once they were out. Without an anti-air weapon, it fired in both cases.

### A squadron that was wiped out relaunches at once

**Interpreter.** Fighters take off a few at a time. With 20 fighters and 2 catapults, that is 10 updates. When fighters land,
`IPT_SITU_STA_CV` of their ship goes back to “stowed”. When all of them are shot down, it stays at “launched”. If the ship gets
new fighters in the same battle, the next launch takes them for launched already, and **all are out after one update**.

This happens on both sides. Group `0xf1`, which starts a launch, resets the counter of fighters but not this state.

The port [fixes the script](script-fixes.md), with the option for balance.

### The fighter shop sells more fighters than fit

**Recorded.** When a ship runs out of room, the plus button looks disabled but still
takes your money. You can keep buying up to the editor’s limit of 60 spaces.
Only the fighters that fit count in battle.

In the port, the button does what it looks like. The port also won’t put a type on a ship that has no room for even
one of them.

### Finish can remove fighters you already own

**Recorded.** If the ship carries a type you lack blueprints for, the
[fighter editor](fighters.md) shows an empty hangar. Choosing Finish clears the
fighter type and leaves the old count in the ship’s record.

The port shows these fighters and keeps them. You can take some away and put them back, but not buy more.

### On a voyage, the flagship's crew comes back at once

**Interpreter.** Every 10,000 units of a voyage, each ship should get a few people back, up to the number it has room
for. Group `0x82` compares the crew with `VT_GP_1`, but only loads the ship's limit into it inside the branch that the
comparison guards. For the flagship it is still 0, so its crew is always filled up completely.

The next ships are compared with the limit of the last ship that was filled up. A ship with more people than that is
filled up too. Any other ship gets its few people without a look at its own limit, and can end up with **more
crew than it has room for**. We gave five ships a full crew and ran the group.

| | Ship 1 | Ship 2 | Ship 3 | Ship 4 | Ship 5 |
|---|---:|---:|---:|---:|---:|
| Room for | 1,000 | 200 | 1,000 | 500 | 300 |
| After one run | 1,000 | 207 | 1,000 | 506 | 307 |
| After ten runs | 1,000 | 270 | 1,000 | 560 | 370 |

With 100 people on each of five ships with room for 1,000, the flagship went to 1,000, and the others to 106 or 107.
The recovery during a battle, `0x1b8`, uses each ship's own limit, so it also removes the surplus.

### A new flagship leaves port with the old one's bonus

**Recorded.** The flagship's `IPT_CT_A` gets a bonus for every other ship in the fleet, from `ISB_BONUS` of its class
and two of its modules (`IPT_MSET_OPE` and `IPT_MSET_BRIEF`). Group `0x16a` works it out whenever you leave the
space port screen. But it reads the flagship from row 0 of the party table, and only afterwards copies the current
flagship there. So the bonus belongs to the flagship **as it was when you last left the screen**.
`IPT_CT_A` is the ship's part in how fast the command gauge fills in battle (`VB_CT_P` is the average of the fleet).

After loading a save, row 0 is still empty. So the first departure gives only the smallest bonus: 3 instead of 15 with
the four ships of a late save, and 141 instead of 153 for the flagship.

We loaded a save with five ships and made another ship the flagship in Edit Fleet. The old flagship has neither
module, and the new one has module 140.

| | Bonus (`VB_SHIP_BO`) | Flagship's `IPT_CT_A` |
|---|---:|---:|
| Before | 4 | 158 |
| New flagship, then Depart | 4, should be 8 | 159 |
| New flagship, a look into the shipyard, then Depart | 8 | 163 |

The same happens when only the modules change: with module 142 written into the flagship's record, the bonus stayed at
4 on departure, and was 24 after a detour through the shipyard. After changing the flagship or these modules, open any
other screen and come back before you depart.

## Battles and crews

### A failed withdrawal can take away your opponent's commands

**Interpreter.** One side fires, and in the same step of the battle the other side starts to withdraw. If the withdrawal then
fails, the side that fired **gets no more commands for the rest of the battle**. It works both ways: you can lose your
commands, and so can the enemy.

Firing sets the stance (`PB_PCMD_ST` or `PB_ECMD_ST`) to 2, takes 3,000 from the gauge, and starts an event, the attack. The end of
the attack sets the stance back. But segments 3136 and 3137 of group `0xbb` start the withdrawal without a look at whether an event
has just begun, and put their own in its place. The shot is lost, nobody sets the stance back, and with a stance of 2 every order
is refused.

| | Withdrawals that failed | Obeyed an order afterwards |
|---|---:|---:|
| You fire, the enemy withdraws | 11 | 0 |
| The enemy fires, you withdraw | 7 | 0 |

We gave each side 40 more orders to dodge. Without a withdrawal, the same orders worked.

The port [fixes the script](script-fixes.md). The withdrawal has to wait for the attack, and be ordered again.

### Your Artillery officers don't help you hit

**Interpreter.** A gunner's Artillery skill should raise `IPT_CRE_GUN`, which goes into the chance to hit. For the other posts,
group `0xfb` adds the skill to such a sum. Segments 2502, 2504, and 2505 of group `0x93` load the skill of the three gunners
and set everything up, but never call it. With a skill of 10 or of 90, the result is 0. A navigator gets 6 and 46.

Only the captain's Artillery skill counts, since it is added separately. The gunners' special skills work, because those parts of
the same script do have the call.

The port [fixes the script](script-fixes.md), with the option for balance.

### Maintenance staff count twice

**Interpreter.** Segment 10729 adds up a ship's maintenance, and adds the value of the staff (`IPT_CRE_MAI`) twice. For a ship with
30 of its own, staff worth 10 gave 50, and staff worth 40 gave 110. The result goes into repairs on a voyage and into how
fast fighters recover.

The port [fixes the script](script-fixes.md), with the option for balance.

### The enemy's crew adds up from battle to battle

**Interpreter.** The [enemy's plan for a melee](battle-ai.md#melee) depends on how much of its crew is left: more than two thirds,
something in between, or less than a third. The crew at the start is in `VB_HB_STAT_CREW`. Group `0x42` adds the crews of the
enemy's ships to it before each battle, but no script ever sets it back to 0, and it is part of the save.

So the enemy believes it has lost most of its people as soon as you have a few battles behind you. From the third battle against 300
people, a full crew of 300 used the plan for the last third. In saves of real games, the sum was 2,225 in Chapter 1
and at its limit of 32,767 later. Of 374 fleets, 208 have a last plan that differs from the first. For 183 of them, it is the one that
orders a retreat in 5 of 11 cases.

The port [fixes the script](script-fixes.md), with the option for balance.

### The enemy asks whether you may start a melee

**Interpreter.** An enemy that wants a melee waits until its gauge is at 6,000 and a melee is possible. Segment 11652 reads
`PB_PCMD_HB` for that, your permission, instead of `PB_ECMD_HB`, its own. So it holds back if your own gauge is too low, and
gives an order that is refused if only you could start one.

This is not why you hardly ever meet an enemy that boards. Only 13 of 374 fleets ever want a melee, and for two of these it is forbidden. Even they
need to come close first.

The port [fixes the script](script-fixes.md), with the option for balance.

### The enemy keeps a distance that has nothing to do with its weapons

**Interpreter.** Group `0x265` should pick one of the enemy's weapons and return its range, as the distance to keep. It looks
at your ships instead of the enemy's, and it reads the range from columns 7 to 11, which hold other values such as shield and
durability. It also only accepts weapons whose traits are exactly 1, and 298 of 374 fleets have none. We gave you weapons that reach 800, and put 1,111 into those columns: the result was 1,091, after the 20 that the
script takes off. With weapons on the enemy's ships only, it was 0.

For six fleets against a late save, the distances went from 0 to 14,980, with weapons that reach 400 to 2,300. So some enemies
charge at you, and others stay out of their own range.

While it waits for its gauge, an enemy that plans a barrage stays farther away by a tenth of what is missing. For normal fire, segments 11396 and 11397
leave out the division by 10, so it is up to 6,000.

With the option for balance, the port [fixes the script](script-fixes.md). The enemy then stays just outside its range while it
charges, comes closer to fire, and backs away to dodge.

### The enemy forgets its special command

**Interpreter.** An enemy that has waited too long for the right moment does what it planned at once, in 7 of 10 cases. For a
special command, the number of the command is in `VB_STEP_COM`. Group `0x4f` sets that to 0 in its first segment, and takes the
order from it later, in segment 1499. In 20 of 20 tries no order came out.

The port [fixes the script](script-fixes.md), with the option for balance.

### A special attack against Leader hurts your own leaders

**Interpreter.** In a melee, order a special attack while the enemy has Leader. Your own captain or security chief is hurt in more than half
of the rounds, **even if your attack wins**. Against the other two orders, your leaders were never hurt. The same goes for the enemy.

| Special attack | Winner against Leader | Your leaders hurt | Theirs hurt |
|---|---|---:|---:|
| 5 | nobody | 33 of 60 | 3 of 60 |
| 6 | the enemy | 41 of 60 | 0 of 60 |
| 7 | you | 39 of 60 | 0 of 60 |

Group `0x2dd` sets the chance to 50, in `VT_GP_3` for you and `VT_GP_4` for the enemy. It may be that the two are swapped, and that
the target should be hurt. But the same values are set for an attack that loses, where a risk of your own would make sense.

## Training and recruitment

### Paying with your last hundred hides Torlo

**Interpreter.** Two instructors in the guild on Subpremi train you for 100 G. If Torlo is aboard, he is one of the three people to choose
from. But he is **missing if the last four digits of your money are below 100** and you have at least 10,000 G, such as with 10,099 G.
The money is kept in two parts, and the payment has to break a ten-thousand.

Segments 10205 and 10232 put whether Torlo is aboard into `VT_GP_2`, and then call group `0x1e4` to take the money. That
uses the same variable to break the ten-thousand. With 5,000 G and with 10,100 G the list has all three people.

The port [fixes the script](script-fixes.md).

### Noldau will train you for your last few credits

**Interpreter.** At Kallas & Company on Noldau, choose Training Room and pick a
staffed Artillery or Radar Squad. You can take the first lesson with **0 G**.
After that, you need one credit for each lesson already taken at this office.

The receptionist quotes the right fee. The script checks your balance against
the **lesson count**, then awards the points and tries to deduct the full fee.
Subtraction stops at zero. If you can afford the lesson, you pay full price.

| Previous lessons | Quoted fee | Balance before | Balance after | Artillery |
|---:|---:|---:|---:|---:|
| 0 | 1,000 G | 0 G | 0 G | 20 → 22 |
| 1 | 1,000 G | 0 G | 0 G | 20 → 20 |
| 1 | 1,000 G | 1 G | 0 G | 20 → 22 |
| 6 | 4,000 G | 6 G | 0 G | 20 → 22 |
| 8 | 8,000 G | 7 G | 7 G | 20 → 20 |
| 8 | 8,000 G | 8 G | 0 G | 20 → 22 |
| 8 | 8,000 G | 8,500 G | 500 G | 20 → 22 |

In group `0x33a`, segment 13089 checks `SF_NOIL_TRANING` where the price is
`SF_NOIL_TRANI_G`. The Hydrus office checks the price correctly at segment 729.

The port [fixes the script](script-fixes.md).

### Selecting the fourth pilot trains the third

**Interpreter.** At Kallas & Company on Hydrus, fill all four Pilot Squad posts
and choose the fourth name in the Training Room. The announcement names the fourth
pilot. The third gets the two points. If the third pilot is already at 99, the
lesson is wasted. It still counts and you still pay.

We started with Piloting scores of 20, 21, 22 and 23. Choosing either of the last
two names gave 20, 21, 24 and 23, and cost 1,000 G. Group `0x1b7`, segment 7047
prints the name from `VT_GP_3` but reads and writes the skill through `VT_GP_2`.
Even the message about reaching the maximum follows the third pilot’s score.

The port [fixes the script](script-fixes.md).

### One extra lesson can cost you Phyllis French

**Interpreter.** After **seven lessons**, cancel back to the facility menu and
select Training Room again. If you buy an eighth lesson first, you miss the
invitation at that office. The other Kallas office keeps a separate count.

Both offices check for exactly seven lessons when you enter training. Buying a
lesson takes you straight back to squad selection, bypassing the check. We tried
both entrances (738 and 13098) with Phyllis absent. At seven she joined. At eight
we went straight to training. Neither counter has a scripted reset. Whether the
window was meant to be this narrow is unclear.

The port [fixes the script](script-fixes.md): seven or more lessons will do.

### The Acerenza guild can change Franny Porolo’s crew status

**Interpreter.** On a first visit to the guild in Adult Chapter 4 or later, the
game chooses whether Franny or Thomas comments on the clientele. In the process
it writes a temporary value into Franny’s crew record. The assignment appears
to run backwards.

We entered the guild with Franny aboard and supplied 0, then 6, in `VT_GP_0`.
Each time segment 989 copied that value into her membership field. The crew
screen lists her only when it holds 1. Supplying 1 with Franny absent restored
her flag. A first visit in Chapter 3 and a repeat visit in Chapter 4 both left
her alone.

The open question is which values normal play leaves in that temporary before
the visit. We have yet to establish a reliable way to lose or regain Franny here.

The port [fixes the script](script-fixes.md): it reads the field, as the branches after it expect.

### Sparring with Semias teaches you nothing

**Interpreter.** In prison, accept the first sparring session with Semias Alastar.
Semias praises the fight and the game announces “Yuri’s Combat skill increased
by 1!” The skill stays where it was.

We ran group `0x126`, segment 4738 through to its end. The only value that changed
was `SF_OP_SYUBEIN`, which tracks your progress through the scene. No character
record is written.

The port [fixes the script](script-fixes.md).

## Story, Fame and rewards

### Chapter 2 pirates can count as Chapter 7 transports

**Interpreter.** Letero announces that you’ve destroyed four transports. Back on
Universala, an official says he verified the records and pays you 2,000 G.
The four battles he counted can all predate the mission by five chapters.

Here’s the route to try in Boyhood. We tested the individual events with staged
inputs and have yet to play the whole route in melonDS.

1. Early in Chapter 2, win exactly four random pirate battles before asking a
   bartender for information about Balik.
2. Get the information and trigger Digo without another qualifying battle.
3. In Chapter 7, support Nova Nacio. Win an ordinary battle before accepting the
   transport mission. Watch for Letero’s announcement.
4. Visit the base on Universala when the mission becomes available (story step 15).

Both chapters use `SF_CN_BT_NUM` (1401). At Chapter 2 steps 0 and 1, group
`0x306` counts a battle against enemy 19, 20, 21 or 23 if any enemy slot from
5 to 7 has zero HP. Digo requires at least two qualifying battles and leaves
the count intact. No intervening script clears it.

The transport mission normally resets the count at segment 11255. Before that
happens, the Chapter 7 post-battle check at 3543 can already see **exactly four**
and request event 76. It never checks whether you took the job.

We ran the post-battle script once per pirate ID, then supplied Chapter 7 step 1,
an untouched mission and enemy 60. Four earlier battles triggered the completion
scene. Three returned us to navigation. At step 15 the base raised our balance
from 140 G to 2,140 G. The bartender subroutine wrote step 1 but hit the test
limit when run without its caller.

The port [fixes the script](script-fixes.md).

### Three conversations misreport Fame

**Interpreter.** We started each choice with 500 Fame. The last column shows
the change to the value the game uses for Fame checks.

| Conversation | Choice | Message | Actual change |
|---|---|---:|---:|
| Soneto, Boyhood Chapter 5 | Oh, I'm sorry to hear that. | +5 | +20 |
| Soneto | I guess that's a fact of life. | −10 | −50 |
| Delis interrogating Villo, Boyhood Chapter 7 | Do nothing. | −20 | −50 |
| Arenberg bartender, looking for Director Lennox | Pay him 100 G. | −50 | 0 |

- **Soneto.** Talk to friends in a tavern with Soneto aboard early in Chapter 5
  (`SF_W_SHINKOU` 44–46). The conversation comes up on roll 3 of 0–4 and only
  plays once. Segments 10604 and 10605 apply the changes.
- **Delis.** In event 101, stopping him gives the promised 20. Doing nothing
  subtracts 50 at segment 4508.
- **Arenberg.** Ask the bartender at step 17. Paying takes 100 G. Segment 11597
  announces the Fame loss but never deducts it. Roughing him up really does cost
  50 Fame. Both answers open the smugglers’ hideout on Wahlstatt.

Soneto and the bartender also leave the [display copy](#the-status-screen-shows-old-fame) alone. Delis changes both
values immediately.

The port [fixes the script](script-fixes.md).

### The status screen shows old Fame

**Interpreter.** The game keeps a copy of the Fame (`PC_FAP`) for the status screen, in `PC_FAP_DISP`. Of the 81 segments
that change the Fame, 34 leave the copy alone. The screen then shows the old value until an update, such as the results of a
battle at segment 4053. Checks for Fame use the right one.

The port [fixes the script](script-fixes.md).

### Thomas finds one ship’s plans and the database learns about two others

**Interpreter.** After Hierarch Zaazhad’s capture in Adult Chapter 7, Thomas
hands over the Tsahih battleship plans. You get the right blueprint. The
database registers **Roma and Scheidt**.

We started all three ship records empty. Segment 831 set blueprint ownership for
Tsahih (74) and the database field for ships 41 and 92. Those numbers match the
two *characters* the script registers immediately beforehand. The scene leaves
Tsahih’s database field untouched. Prior encounters can hide the discrepancy.

The port [fixes the script](script-fixes.md).

### First place marks the top 90 prize as collected

**Interpreter.** The Corsair reward works, but the game leaves first place
marked as pending. Segment 979 checks `SF_RANK1` and segment 976 writes the
collected value to `SF_RANK90`. We saw the latter go from 0 to 2 while first
place stayed at 1.

Usually you’ve already collected the top 90 prize. The [ranking](ranking.md)
check at 14784 only queues first place when its flag is zero, so this alone
doesn’t give you a second ceremony.

The port [fixes the script](script-fixes.md).

### Two fleets have a retreat scene that cannot work

**Recorded.** In Adult Chapter 6, fleets 235 and 236 approach you on the way through the places 383 to 391. After the
battle, group `0x96` has a branch for a retreat: it moves you 300 units back and opens the map. **A player can't reach
it.** Both fleets show “No Escape”, and the same flag forbids retreating during the battle.

The branch would not run even without the flag. It asks for 4 in `PC_RESULT_FG`, a retreat by the player. The battle
script writes that, but the battle scene replaces it with 3, a draw, as soon as the script ends. For anything
other than a victory or a retreat, the group stops without choosing a scene.

We cleared the flag in memory for fleet 235 and made the retreat succeed. The first press of Exit on the result screen
did nothing. The second led back to the voyage, where the same fleet attacked again at once, because the
distance had not changed. With 4 put back before Exit, the branch worked and the distance went from 600 to 900.

An enemy retreat would end the same way, since the flag only holds back the player. As far as we read the
scripts, the AI of these fleets never retreats.

### Linus has a homecoming scene you can never see

**Interpreter.** In the Heraklion tavern, Linus Zografos tells Yuri about
finding his childhood home. There are two versions with slightly different
wording and pauses. Both give you the Security 7 blueprint.

Segment 14698 checks that Linus is aboard and the gift is unclaimed. The next
branch asks for the same things plus a chapter other than 3. The first branch
always wins. We tried chapters 3 and 8. Both selected 14718, leaving 14717
unreachable.

The port [fixes the script](script-fixes.md).

### Marjeno’s relief fund checks your mileage instead of your wallet

**Interpreter.** Side with Nova Nacio in Boyhood Chapter 8 and Paulo Marjeno may
offer you a chance to chip in 1,000 G for relief supplies. Accept with empty
pockets and you’re thanked for your payment and given **+50 Fame**.

Group `0x297`, segment 10550 should test your money. It tests `PS_CN_DISTA`, the
running count of distance travelled. The Kalymnos version of the offer, at
segment 10551, checks money correctly.

We supplied 0 G and a high distance count. The offer appeared, accepting it left
us at 0 G and Fame went from 500 to 550. With 50,000 G and a low count, Marjeno
never asked. That second case should be rare: it needs the counter to be less than
1,000 past a multiple of 100,000.

The offer comes up when you talk to friends in a tavern with Marjeno aboard
(`SF_W_SHINKOU` 94–95), on roll 4 of 0–4, and only once.

The port [fixes the script](script-fixes.md).

### Soneto’s spare parts are free when you’re broke

**Interpreter.** Before the battle with Lugovalos, Brava Soneto may ask for money
for spare parts. You can give her 2,000 G for **+50 Fame** or 500 G for **+30**.
Neither choice checks what you have. With 100 G, the 2,000 G gift takes the 100
and still earns the full 50.

This is group `0x284`, segment 10271. There is no option to refuse, so letting a
poor captain through may be intentional. Paying out the full reward is harder
to explain.

Two other payments skip the check too: a navigator’s information about Ochoa
(group `0x25a`, 300 or 200 G) and Torlo’s food for the evacuees (segment 9585,
2,000 G). We ran both with 0 G and the story carried on. Neither pays Fame, and
they may be there to stop you getting stuck.

### The Medic Organization turns down exactly 500 G

**Interpreter.** Offer to donate 500 G while holding exactly 500 G and Yuri
apologises for being short of funds. With 501 G the donation goes through.

Group `0x230`, segment 8924 refuses a balance **at or below** 500. Other payment
checks only refuse a balance below the price.

The port [fixes the script](script-fixes.md).

### Voyage earnings never carry into the ten-thousands

**Interpreter.** The game keeps your money in two halves: ten-thousands
(`PC_MONEY_T`) and the rest (`PC_MONEY_D4`). On arrival, group `0x5e`, segment 1696
adds your earnings, clears the pending amounts and then asks whether the **cleared
amount** has reached 10,000. It should ask about your balance, so the carry never
happens.

Starting with 9,000 in the lower half and earning 5,000 left 14,000 there. You
normally won’t notice, because the two halves still add up to the right total.
The lower half stops at 32,767, though. Adding 9,000 to 30,000 lost 6,233 G.

Other income and [battle](battle.md) results tidy the two halves, so you would
need several voyages without either to lose anything. We supplied the balances
and haven’t tried to build them up in play.

The port [fixes the script](script-fixes.md).

### Nadja never asks you to stop by her lab

**Interpreter.** When Nadja Musin joins you in the tavern on Ostrog, she should ask you to make time for her lab on the way,
since she wants to bring some of her equipment. The visit is worth it: **it gives you a blueprint**, Analysis Room 1. But the
line never appears, so nothing tells you to go.

Segment 8595 shows it if `SF_C_NAAJA` is 7. The segments before it have just set that to 8, or to 6 if you declined. In
the rest of the game, 7 means something else, and only the lab sets it. The lab itself asks for 8, and works.

The port [fixes the script](script-fixes.md).

## Controls and menus

### Spaceport buttons light up on alternate passes

**Recorded.** The game draws the two screens in turn. Tap System or Battle Sim
while it’s drawing the lower screen and the button lights up. Tap during the
upper screen’s turn and you get no highlight. Depart lights up for one picture
at most. The panel labels, including Save and Load, respond every time.

The port’s **Lit buttons** option makes the menu respond every time too.

### Dialogue choices have a flash that never plays

**Recorded.** Animation 3 in `T000OBJ.obd` flashes the selected answer.
The [dialogue](dialogue.md) scene never plays it. **Lit buttons** enables it
in the port.

### Dialogue clicks when there is nothing to continue

**Recorded.** A tap or A counts whenever the text on a page is complete, even if the page turns by itself or shows nothing, as at the
start of many cutscenes. The next page then starts with the sound of a pressed button. In segment 1254, 59 of 60 taps
made that sound. While text appears or a cutscene holds it up, taps are silent. The port only makes the sound if the page
waited for the player.

### Aim low when assigning crew

**Recorded.** In Edit Crew, tap from the middle of a post’s name to just below
it. Only 16 pixels of the 24-pixel row respond. Tapping the portrait or the
upper half of the name does nothing. The touch areas in `ASCR000.hit` appear
to sit a few pixels too low. The port’s **Large touch areas** option makes
the whole row respond.

### The melee camera only turns sideways

**Recorded.** Left and Right turn the camera by up to about five degrees either way. Up and Down have no effect. The
program (`0x020ed180`) still changes the angle for them, by 100 units for each step. But the limits right after that are
both +1,000, so it always ends up there.

It looks like a forgotten minus sign, since the limits for the sides are −1,000 and +1,000. But it is **probably on
purpose**. The model of the room ends too early for other angles. We tried it in the port with the minus sign, and
counted the black rows at the edges of the screen, which has 192:

| Angle | At the top | At the bottom |
|---:|---:|---:|
| 1,000, as in the game | 6 | 0 |
| 0 | 17 | 0 |
| −1,000 | 29 | 35 |

So the port leaves the camera as it is.

### The weapons editor leaves a letter behind

**Recorded.** Empty a slot that held a weapon with a long name and the last
letter can stay on screen.

### “Leave” doesn’t always leave

**Interpreter and read.** Some conversations in prison offer Talk and Leave, then
start talking whichever you pick. The script jumps straight on without looking
at your answer.

We chose Leave at segment 4741, with Semias, and got the conversation anyway.
The same pattern appears at segment 4746 (Semias), 11183 and 13072 (Franny
Porolo) and 13215 (Gen Nadiy). In melonDS, all five do this.

The port [fixes the script](script-fixes.md). Whoever leaves can come back for the talk.

## Ships, maps and animation

### One screen lights the ships on the other

**Recorded.** During a [voyage](voyage.md) and in [port](space-port.md),
the lighting on ships and stations depends on what the other screen just drew.
The DS transforms a light’s direction by the matrix loaded when the game sets
the light. Both scenes set it before loading their own matrix, so they inherit
the last one from the other screen. The star map sets its light once on entry
and escapes the problem.

### Patches of a planet flicker

**Recorded.** A highlight starts at full strength as soon as a light reaches
a corner of a model. When the light only grazes a corner, rounding decides at
every step whether it is lit, and a whole patch of a planet flickers until it
has turned away. Perekop shows it most, along with panels of its station.
With “Sharp” on, the port fades highlights in instead. See
[sharp pictures](sharpness.md).

### The title ship only shines after a trip to the menu

**Recorded.** On a cold start the highlight colours are black. The title
screen never sets them, so the ship looks matte. Return from the title menu
and the ship shines in the colours of whichever region the menu last showed.

In the port, it always shines in the colours of the region that the title screen shows.

### The title ship can vanish with all of space

**Recorded.** Now and then, everything behind the logo on the title screen is black for about eight seconds, in the third
shot of the flight. The camera's angles are random, and it can end up exactly above or below what it looks at. The
game finds out which way is right from how far the camera is to the side, which is nothing at all then. All the
models shrink to a point. We saw it by writing the pitch `0xc008` into the camera of the running game.

It happened in 3 of 480 random starts of the port, which now takes the side from the camera's other angle there.
The same camera shows the ships before and after a battle.

### A fifth ship switches off a cockpit display

**Recorded.** During a voyage, the fifth ship’s fighter count takes animation
slot `0x53`. One of the small moving cockpit displays uses that same slot
and disappears. The port shows both.

### The command gauge has a hole at one level

**Recorded.** The [battle](battle.md) has a picture of the command gauge for each of its 37 levels.
The one for level 6, a sixth of a full gauge, lacks a tile on the right. The original paints each level
over the last, so the old tile shows there, and the bars are only a little off in colour.
When we made the gauge jump there from empty, a black notch appeared. The right tile is in
`W000BG2.bgd`, but no picture uses it. The port puts it in its place.

### Place 271 borrows its neighbour’s model

**Read.** The [star map](star-map.md) tries to load `SP271.dat`, which is
missing. It reuses the data for the last place it loaded. The appearance of
place 271 therefore depends on the order in which the map loads its neighbours.

### Crowded maps speed up the fleet marker’s animation

**Recorded.** The star map draws the fleet marker once per place, always at
the same position. Each draw advances the animation.

### The enemy chooses both crews’ uniforms

**Read.** In a melee the enemy leader determines the texture for both crews.
It includes separate colours for each side, but your crew’s appearance changes
with the opponent. Sharing a texture may have saved memory.

### Parts of the picture arrive late

**Recorded.** A pass draws one screen. Several scenes update parts of the
display on different passes, sometimes leaving two states visible together.

| Scene | What lags behind |
|---|---|
| Title | Distant scenery turns one pass after the ship. |
| Title menu | In one capture a brightness change came two scanlines late. The top two lines kept the old brightness. |
| Star map | The national emblem changes one picture late. Buttons can too. Each layer is copied only on one screen’s turn. |
| Voyage | The colours pulsing on ships trail by one picture. |
| Database | Buttons and signs trail by one pass. |
| Battle results | The list, its buttons and the panels above it trail by one pass. |
| Module editor | The module name follows the rest of its description one pass later. |
| Weapon and fighter editors | The old model briefly wears the next model’s texture. The port avoids this texture mix-up. |

### A refused route stays on the star map

**Read.** Set off for Ropesk early in the story, and an event turns you back. It tells the star map
to cut the route (`PS_MOVE_INTERRU` is 2), which keeps its first leg. So the way to Ropesk is still selected, although
the fleet has not moved. The only way out is to turn around on the spot. The leg stays lit even then,
as the way that the fleet came.

In the port, the map opens as it was before the choice, with the fleet at its place and nothing selected. Return
leads back to that place, too. This also takes away a stop before the refused place.

### Shortening a route leaves the old destinations in memory

**Recorded.** Undo the end of a route and the game moves the end marker.
Entries beyond it survive. Scripts can still read them, so the port keeps
them too.

## Cutscenes and sound

### Adult crew voices sit unused on the cartridge

**Recorded.** To choose a generic battle voice, the game needs the speaker’s
sex and age. It reads sex twice. Ordinary crew members never get the adult
recordings whose names begin with `MX` or `LX`. Main characters have their
own recordings. The port fixes this: anyone over 18 has an adult voice. See
[voice selection](sound.md).

### Nobody speaks while the fleet dodges, and the engineer never does

**Recorded.** Ten scenes for a barrage that the fleet dodges have lines for the operator, the captain, and the
engineer. They need Launch Scenes to be off, and an attack that qualifies for a long scene. But with
Launch Scenes off, no attack qualifies. No other scene has lines for the engineer, so none of those recordings play.
The enemy has a long scene for dodging too, without lines.

With Launch Scenes on, the barrage before it already has a long scene, so the condition may be there on purpose: otherwise,
two long scenes would play in a row. The port [fixes the script](script-fixes.md#the-long-scene-of-dodging) so that the barrage
is short if the long scene of dodging follows.

### The target’s sound follows its close-up

**Recorded.** In battle the upper screen sometimes shows a small view of the
target in one corner. While that view is active, the game leaves the target
at the position used to stage the close-up. Its effects originate there too.
Since sound volume depends on distance from the camera, the move can change
how loud the ship sounds.

### Enemy ships sound as if they faced the other way

**Read.** A shot, a grazing hit, and a thruster each start an effect at a point on the ship, and a sound at the same
point. Enemy ships face the player, so the game turns the point around for the effect. It forgets to do so for the
sound. The thrusters of an enemy are heard at its bow, and its guns on the wrong side.

The volume depends on the distance, so only that is wrong. In a battle that we played in the port with and without the
mistake, the thrusters of enemies were up to 13 steps of 127 too loud. The port plays the sounds where the effects are.

### The upper screen can make a model below move twice as fast

**Recorded.** Each screen has its own cast. The game reads the motion list
for the screen it’s drawing but always advances the lower screen’s models.
A lower model can advance twice if its counterpart above also has a motion.
The upper models never advance. See [cutscenes](cutscenes.md).

### A stationary camera drifts past the end of its file

**Recorded.** Thirty-five camera files, including `CAM29029`, contain one
entry with no time. The game reads beyond the file looking for the next entry
and slowly steers towards whatever it finds in memory. The drift shows up in
script segments 20 and 189. The port holds the camera still.

### A forward turn falls one unit short

**Recorded.** When the camera picks the shorter path between angles, the
forward calculation subtracts from `0xffff` instead of `0x10000`. It loses
one unit in a full turn of 65,536. Backward turns are accurate.

### Simultaneous events and missing particles

**Read.** When several cutscene events share a time, only the first fires.
A separate problem can cut an effect short. If an effect refers to a shape
that doesn’t exist, the search for a free particle slot fails and the rest
of the effect disappears with it. Only two effects do that, both in
`EFF001.xef`, and there is no rest to lose. In effect 103, the bad shape comes
last, after four good ones. Effect 197 has two bad shapes and nothing else,
so it never shows anything.

### A single gate selection can request five sounds

**Recorded.** Choose a system on the [galaxy map](void-gates.md) and the
game requests the same sound once per list row, up to five times in one picture.

### A discarded fade and four silent effects

**Read.** A script can specify a fade when it starts a recording. The game
passes the value along but never uses it. Sound effects 25–28 have a separate
restriction. Their collection is loaded only during battles, so requests
elsewhere fall silent.

## Scripts and saves

### Too many talks with a bartender lock up the game

**Recorded.** In Boyhood Chapter 4, visit the tavern on Chios or Volos after the bartender's two talks about the
Kreios Pirates. Talk to the bartender **31 times** without leaving, then choose “Talk to your friends”. The menu
stays on the screen and nothing responds any more. Only a reset helps.

A script that calls another leaves an entry on a stack, which a return takes off again. This bartender never returns.
Group `0x03c` calls the tavern, `0x2fd`, which opens a new menu, so each talk leaves four entries. The stack has room
for 127. Once it is full, the interpreter (`0x01ff89e4`) still makes the call but does not note the caller. No memory
is overwritten. The next return then goes to an old entry, here segment 6 of `0x03c`, which has nothing after its call,
and the script stops.

Seven sets of scripts call each other in a circle like this. What happens depends on what returns while the stack is
full, and where to.

| Scripts | Where | With a full stack |
|---|---|---|
| `0x03c`, `0x2f7`, `0x2fd`, `0x301`, `0x340`, `0x38c` | Taverns on Chios and Volos | **Locks up** after a talk with friends, or with Rhea |
| `0x02a`, `0x128`, `0x397`, `0x39a` | ENR headquarters, Adult Chapter 6 | **Locks up** at the shop on the first floor, after 63 trips to the second |
| `0x1c5`, `0x2bb`, `0x338` | Prison on Lari | **Goes back in the story**, see below |
| `0x14c`, `0x2f8`, `0x341` | Tavern on Dodecanese | Nothing. The old entry leads to the same menu |
| `0x0d5`, `0x393`, `0x394`, `0x395` | Asking about Ian and Minas | Nothing. None of them returns |
| `0x170`, `0x2be`, `0x304` | Detention facility, east wing | Not reached, from reading. The story only moves forward |
| `0x186`, `0x2d7`, `0x2e4` | Faz Mati | Not reached, from reading. The story only moves forward |

In the prison, each return to Yuri's cell from the corridor adds an entry. We went there 130 times, and then had the
talk that starts the escape. Going to the east cell block afterwards led back into the corridor from before that talk,
and the cell played it again.

We set the chapter, the place, and the progress in memory, and started the headquarters, the prison, and the questions
about Ian in the middle, without the scripts that lead there. In play, their stack fills up a few entries earlier. We
didn't try Leo on Chios and Volos, whose talk returns like Rhea's. Leaving a scene empties the stack, so leaving the
tavern now and then avoids all this.

In the port, the stack has no limit. After 60 talks on Chios it held 241 entries, and the talk with friends led back to
the menu. [Fixes in the scripts](script-fixes.md#scripts-that-call-each-other-in-circles) keep the
stack from filling up there, also in the original program.

### Some pages have more text than the screen

**Recorded and read.** The dialogue box shows three lines, but 81 pages have more, up to six. The rest is below the edge
of the screen. The text does not scroll, and the next page goes on after the missing part.

Lennox's entry in the database (segment 10571) stops at “The director of the Galactic Federation's Federation Security
Network (FSN).” The player never sees the rest: “Under orders from the Galactic Federation president, Brad is secretly
keeping an eye on Yuri.”

Only one other page is in the database, about a civilian escort ship (segment 3857). The other 79 are in conversations
and narration all over the story, in 61 scripts. Some have too many lines. In others a line is too wide and wraps, which
pushes the last ones out. The meeting with Dietrich Schneizer (segment 675) was written for wider lines, and loses text
on 11 pages.

We saw this in the original on two pages (segments 10571 and 1865), and read the positions of the characters from its
memory for one that wraps (segment 675), by starting the segments directly. The others were found by playing every
segment in the port, whose layout matches the original's. [tools/digest/src/bin/pages.rs](tools/digest/src/bin/pages.rs)
lists them. We did not check which of them a player can reach.

**The longest pages also write past the end of a list.** Each visible character is a sprite, including those below the
edge. The function that makes them (`0x020378c0`) has no limit. The first 107 of the 128 sprites are meant for text, and
20 pages have more characters than that. Five have more than 128: segments 117, 1865, 7313, 9543, and 10571. What is too
much lands in the colours of the backgrounds, which follow the list at `0x020d5834`. We recorded this for the longest page, with 151
visible characters: it wrote as far as `0x020d58e9`, over the first 91 colours, except for every fourth. We
have not seen it change the picture.

The port adds a page break after the third line.

### A missing number blocks the rest of a page’s commands

**Read and recorded.** In segments 53 and 54, the command `\c,8` lacks a
required number. The program never advances past it. Later commands on that
page have no effect.

Both are in the meeting before the end of Adult Chapter 9 (group `0x003`), so every player passes them. In both, the command is the
last one of its page, so nothing is lost, and the original goes on: we played them in melonDS on 2026-12-31.

### Two hints are not highlighted

**Read and recorded.** Dialogue highlights important text with `[\f,00000,2,2]`, where the last number is the
colour. In two of 1,022 places, it is the word `”黄”` ("yellow") instead: where the bartender on Driutesk says where
the pirates are (segment 9044), and where the tutorial asks for the Forward command (group `0x1f5`). The game reads
the word as 0, the normal colour. In a recording of segment 9044, the hint had the same palette as the text around it, while
a correct one in segment 8310 had another. The port [fixes the script](script-fixes.md).

### The letter “i” can hide a command

**Interpreter.** Commands start with `[`. The [script engine](script-engine.md)
looks for that byte in text where each character occupies two bytes. The second
byte of “i” happens to match `[`. If a command immediately follows the letter,
the scanner can miss it.

### Six script segments give the wrong number of choices

**Read.** Six segments declare the wrong number of options. The game counts
the options itself, so the discrepancy does no harm.

### A damaged save can pass the checksum

**Read.** The [save format](saving.md) reserves 32 bits for a checksum that
uses only eight. Random damage has roughly a one-in-256 chance of passing
the check. The game then trusts the contents.

### Settings wait for the next save

**Read.** Done closes the settings screen without writing to the card. Switch
off before saving the game and the changes are gone. This may be deliberate.

## Traces of development

- The cartridge includes the names of all 2,096 script variables in
  `SpaceShip.h`. Those names helped us interpret the scripts.
- Some scenes can't be reached, whatever you do. Tatiana reminds Yuri of Cadmus in event 104, but the test for it is in the
  departure check for Chapter 6 and later, and asks for Chapter 5. Another reminder, event 243, does its job. Events 61 and 99 are never
  asked for. The Black Bazaar has an answer for an earlier visit than it allows, and a fight with fleet 119 on the fifth
  floor of Faz Mati has no way in. The scene for an enemy who fails to withdraw is cut as well.
  [A search through all scripts](tools/script_reach.py) found these. **Read.**
- After the last string in the script file come the Japanese names of all
  945 groups and labels for cutscenes, characters, sound effects and music.
- Cutscene event 3 can start music. No cutscene uses it. The script engine
  also supports conditional menu options that no script uses.
- The game fades 16 colours for portraits that never appear.
- Ships of the same type each load a separate copy of the same texture.
- The encounter screen prepares 100 specks of dust and never draws them.
  It also reads the direction keys and discards the result.

## Things that looked like bugs

- **Alternating colours.** The DS has one 3D engine for two screens. Each
  picture appears twice, first as drawn and then as a copy with fewer colours.
  The star map background alternates between blue values of 12 and 8 out of 255.
- **Thin lines on the star map.** The classic OpenGL renderer in melonDS
  draws them thinner than the DS edge rules specify. See [rendering](rendering.md).
- **A white screen after loading a completed game.** We forced this by changing
  memory. Loading from a spaceport hung in dialogue. A real completed save
  places the fleet at `0x1cf`, which the original spaceport load menu rejects.
- **A white screen with five different ships.** A voyage failed to load with
  a fleet assembled by editing a save state to include an enemy ship. We
  haven’t established whether a legal fleet can reproduce it.
- **A silent spaceport after loading.** The original stores the music number
  in every save. Early versions of the port, before sound support, omitted
  it. Load one of those saves in either version and the music stays silent
  until the spaceport opens.
