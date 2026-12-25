# The shop for blueprints

The game calls the scene PLAN, and the player gets there through a company on the
ground, such as Ship Co. or Module Co. `BlueprintShop` in `perihelion-game` holds its state, and `BlueprintsView` in `perihelion-view` draws it.
The model on the upper screen is a `Preview`, which the database uses as well. See [database.md](database.md). In the
original it is in overlay 6: it starts at `0x020ecb40`, its main loop is in `0x020ece7c`, and `0x020ef0d4` ends it.

## What is in stock

One shop sells one kind of blueprint. Two columns of its table matter:

| Kind | Table | Stock, by variable | Ever seen, by variable |
|---|---|---|---|
| 0, ships | Ship | 418 | 585 |
| 1, fighters | Cv | 198 | 584 |
| 2, modules | Module | 222 | 1774 |

- The first of the two is 0 for nothing, 1 for in stock, and 2 for owned. The shipyard offers a ship once it is 2.
- Script `0x1d3` runs on the way in. It looks at `MS_PLANS` of the place, puts what the place sells in stock unless the
  player has it, and opens the scene with the right kind.
- Script `0x1d4` runs on the way out. It takes everything that was not sold out of stock again.
- At places 2, 65, 201, and 351, script `0x1d4` also closes the shop for good, sets `PS_EV_FORCE`, and leads to TEXT.
  The story only goes on there after a visit. It does not matter whether anything was bought.
- Place 154 closes its shop as well, but leads back to the ground like all others.
- A shop can be empty, when the player has everything that the place sells.

## Buying

- A ship costs what its table says, and fighters and modules a tenth of that.
- A touch on a row chooses it, and ticks it or takes the tick away. One that costs too much is only chosen.
- SelAll ticks from the top until something costs too much, and then says so. CanAll takes all ticks away.
- Rows that cost more than what is left are grey. They follow the sum of the pass before.
- Buy and Back ask first. What the answer changes happens after the screen went dark.

## The picture

- What is not ticked shows only as lines: the model is drawn without light, in polygon group 8. The colours of the lines are
  those of the database.
- Ships are scaled to about the same size, with a factor of 0.2 for the difference.
- L and R move the model.
- An empty shop shows no space and no model.
- The knob of the list stays while the scene closes.

## State

| Address | Contents |
|---|---|
| `0x020dba70` | The kind |
| `0x027e00a8` | The money |
| `0x027e0100` | Whether the player bought |
| `0x020f3f00 + 0x40` | Distance of the model |
| `0x020f3f00 + 0x48`, `0x4c`, `0x54` | Where the list is, whether the knob is held, and where the list goes |
| `0x020f3f00 + 0x58` | How fast the model turns |
| `sp + 0x1c` | Address of the stock, nine words for each blueprint |
| `sp + 0x20` | Sum of what is ticked |
| `sp + 0x2c` | The chosen row |
| `sp + 0x30` | What the scene does: 0, or 5 and 6 while it asks |
| `sp + 0x28`, `0x24`, `0x18` | The question, its answer, and how far it has slid in |

In the main loop, `sp` is `0x027e3ae0`.

## How it was checked

| Recording | Passes |
|---|---|
| Modules: ticking, both buttons for all, zoom, buying | 751 |
| Ships | 699 |
| Fighters, with too little money | 361 |
| Fighters, all of them | 267 |
| An empty shop, at place 85 | 243 |
| Place 65, where the story goes on | 173 |
| Modules, scrolling | 453 |
| The knob of a short list | 233 |

State, geometry, and sounds are the same in every pass, and so are the pictures, except for the last copy before the scene
changes, as in all scenes. After leaving for the space port, the variables and tables are the same. After place 65, the
scene is TEXT with `PS_EV_FORCE` 234. One thing differs without showing: the original counts the knob of a list that is
too short to move as held, and ours does not.

The recordings start from states in `save-1`, whose stock, money, and place were changed in the memory of the original.
The probe is

    exec 0x020ecb40
    exec 0x020ed480
    show 0x027e0060 0x17c
    show 0x027e3ae0 0x40
    show 0x020f3f00 0x60
    show 0x020dba70 4
    show STOCK 0x480

where `STOCK` is what `sp + 0x1c` holds. It differs with the kind. [tools/plan_trace.py](tools/plan_trace.py) condenses the
trace, and `perihelion-tool plan` replays that, from a state inside the scene.

In our window, a new game was put at place 33. Its Ship Co. was opened from the ground, two of its blueprints were
bought with touches, and the debugger went back to moments inside the shop.
