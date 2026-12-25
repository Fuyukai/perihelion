# Scenes

`perihelion-game` holds the running game. A `Game` is a plain value: it advances
by one script segment or one player's choice, and can be cloned at any moment.

Scenes start their scripts from fixed groups. Every route that a script asks for
passes through `Game::follow`, so no scene knows which one comes next.

| Scene | On entry | Player's choices |
|---|---|---|
| TITLE | none | Start: TITMENU; after a while: MOVIE. See [title.md](title.md) |
| LOGO | none | Skip or wait: MOVIE. See [films.md](films.md) |
| LOGO2 | none | Skip or wait: the next logo, then MOVIE. See [films.md](films.md) |
| MOVIE | none | Skip or wait: MOVIE or LOGO2 after a logo, TITLE after the opening, TEXT after the ending. See [films.md](films.md) |
| TITMENU | none | New Game: `0x1d6`; Extra Mode: `0x36`; Load Game: SAVE; the database: LIBRARY; Back: TITLE. See [title-menu.md](title-menu.md) |
| TEXT | `0x1d7` | replies in dialogue |
| MAP3 | none | places to pick; Launch: `0x1a5`; Back: NAVI, SPACEPORT, or MAP4. See [star-map.md](star-map.md) |
| MAP4 | none | star systems to go to: `0x1b4`; Back: MAP3. See [void-gates.md](void-gates.md) |
| NAVI | none; `0x171` as the fleet travels, `0x1a2` on arrival | Travel on; Open the map: MAP3. See [voyage.md](voyage.md) |
| SPACEPORT | `0x129` | the buttons on screen; Depart: `0x1cb`, then `0x1a4`. See [space-port.md](space-port.md) |
| SAVE | `0x48` for each ship | the saves; Back or done: `0x61` or `0x21d`. See [saving.md](saving.md) |
| CONFIG | none | the options; Default; Done or Back: SPACEPORT. See [settings.md](settings.md) |
| STATUS | none | Back: SPACEPORT. See [progress.md](progress.md) |
| RANKING | `0x344`, exit ignored | Back: `0x391`. See [ranking.md](ranking.md) |
| HELPG | none | articles to read: TEXT, at the segment of the article; Back: `0x254`. See [help.md](help.md) |
| ENCOUNTER | `0x155`, exit ignored; goes straight to GAME if `PS_SKIP_ENCOUNT` is 1 | Battle: GAME. Escape: `0x189`, offered if `IPT_CANT_LEAVE` of party row 5 is 0. See [encounter.md](encounter.md) |
| GAME | `0x137` in every pass of the upper screen | The script ends it with 1, 2, or 3, which `PC_RESULT_FG` keeps, then `0x1d0`. See [battle.md](battle.md) |
| RESULT | `0xf8`, exit ignored | Accept: `0x1b0`; after a defeat, the program resets to TITLE. See [results.md](results.md) |
| SHIPMENU | `0x48` for each ship | ships to buy, name, sell, and remodel; Back: `0x1cc`. See [shipyard.md](shipyard.md) |
| FORMATION | `0x48` for each ship | numbers for ships; Clear; Done or Back: `0x2e6`. See [formation.md](formation.md) |
| CHREDIT | none | people for the chosen post; clearing posts; Done or Back: SPACEPORT. See [crew.md](crew.md) |
| PLAN | none | blueprints to tick; Buy or Back: `0x1d4`. See [blueprints.md](blueprints.md) |
| SHIPEDIT | none | modules to add, place, and take out; Clear; Done or Back: SHIPMENU. See [modules.md](modules.md) |
| WEPEDIT | none | weapons to put into slots; Clear; Done or Back: SHIPMENU. See [weapons.md](weapons.md) |
| CVEDIT | none | fighters to take on board, and how many; Clear; Done or Back: SHIPMENU. See [fighters.md](fighters.md) |
| other scenes that a space port opens | wait, and do not run yet | Back: SPACEPORT |
| LIBRARY | none | Info: TEXT, at the segment about the record; Back: TITMENU. See [database.md](database.md) |
| others | wait, and do not run yet | none |

## The fade between scenes

All scenes share one fade through white, `Curtain`. The original moves it on every frame,
in `0x02012f9c`.

- The level of each screen (`0x027e0084` upper, `0x027e007c` lower) goes from -17,
  closed, to 0, open. The requests (`0x027e0120`, `0x027e008c`) are 1 to open and 2 to
  close. Both screens always move together in TEXT.
- The level is the brightness in sixteenths, but from 15 on the screens are entirely white.
  `0x027e0168` chooses white, and nothing sets it to anything else.
- A scene starts closed. TEXT keeps it closed until it has something to show.
- When a script asks for a route, `0x02032930` stores the next scene in `0x027e0134` and
  closes. The scene goes on without input, and hands over once the level is -17.
- The original then takes a few frames to load. Ours does not.

## Starting data

At the title menu (save state 3), all 17 tables equal `/data/tbl/*.bin` and all
variables equal the defaults in the script file. Ship records are zero, except for
a type of -1.

## Records of the player's ships

There are ten, of 0x174 bytes each:

| Offset | Contents |
|---|---|
| `0x00` | Name, 12 characters. `0x79` is a blank |
| `0x0c` | Type. Zero or less means that there is no ship |
| `0x10` | Number in the fleet. The flagship has 1, and ships outside of the fleet 0 |
| `0x14` | Place in the formation |
| `0x18` | Five weapons |
| `0x2c` | Type and number of fighters |
| `0x34` | 40 modules |

The names in `/data/defship` are still those of the Japanese version. From `0x24` on, its characters are
katakana, where the American version has small letters. A ship keeps such a name until it gets
another one, so the debugger shows the type of the ship instead.

The crew is kept apart from the ships, as 35 posts on the flagship.

## Native effects of scripts

| Effect | State |
|---|---|
| Prepare enemies | `/data/enemytbl/enemy_%03d.bin` over party rows 5 onward, after clearing `IPT_SITUATION`, `IPT_ORGANIZE_NO`, and `IPT_NAME_SHIP` |
| Reset ship | `/data/defship/SHIP%03d.sdp` (0x174 bytes), then both values set to 0 |
| Update unlocks | Categories 1 and 2 give the same tables as `020340bc` run in the CPU emulator on save state 3. Category 0 tells whether a place is ahead on the route |
| Queue battle effect | Done. See [battle.md](battle.md) |
| Load area | Done. The file of the region says what is in the sky |
| Music and sound | Done. See [sound.md](sound.md) |

## Limits

- From New Game to MAP3, the segments outside of ENCOUNTER are the same as in the
  earlier run on save state memory. ENCOUNTER differs because enemies now load.
  Neither run was compared with the original step by step.
- Six segments give a number of choices that differs from the choices written. The
  original offers the choices written, and so do we.
- Resets of the whole program return to TITLE.
