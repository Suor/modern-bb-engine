# Weird things the original does

Behaviour of the original's engine (1.5.2.3) that surprises, found by probing it: what
happens, why, how it was checked, and what `bb` does. A deliberate difference also has its
line in [differences](differences.md).

## W1. A tile kept from an earlier battle is another tile of this one

A script that keeps a battle's tile object (`actor.getTile()`) and uses it in a later battle
gets no error. The object reads, writes and takes part in `getDistanceTo` and the like as
some tile of the new map.

**Why.** The object is a raw pointer. A tile takes 256 bytes, a map's column is one block
of them, and the tile's `ID` is its address. The end of a battle frees the blocks, and the
next map is allocated over the same memory. The pointer keeps its address, so the kept
tile's `ID` doesn't change, while its coordinates do.

**Which tile it is, nobody chose.** Probed 2026-12-24 under Proton, on all 1024 tiles of
32 × 32 maps, by where each kept tile's `SquareCoords` land on the next map:

1. The same place only for 15 to 30 of them. A new map's columns mostly take the old ones'
   blocks in the reverse order, some rows off.
2. The same launch repeated gives the same answer, as it allocates in the same order.
3. The first map to the second differs from the second to the third. After that it holds
   from battle to battle while nothing else changes.
4. A save loaded between battles changes it: 26 tiles of 1024 stay as they were. So do a map
   of another size and small arrays a script keeps.
5. Some land between tiles and read garbage, coordinates like `875706929,1380668493`: none
   to two in ordinary battles, about 80 with those small arrays.

It is the memory allocator's doing, so there is nothing to match.

**On the world map**, with no battle, the memory is free: a read may give the old value,
garbage, or crash the game.

**bb:** a script error naming the member, on any later map or none: a mod that keeps a
tile learns of it (`squirrel-bb/src/native/map_epoch.rs`). The same for the world's tiles
and paths.

**Off the map** (never placed, removed) an entity's `getTile()` is a null pointer, not null:
an object of `ID` 0, as no tile on a map has. `isSameTileAs` takes it, reading `Items` or
`Coords` crashes the game. MSU goes by that 0. bb: the same object, a script error where the
original crashes; a tile's `ID` is its index plus one.

**Who does it:** Background Bonuses 1.16.1, its druid (`StartTile`): the next battle hangs here
at its start. A mod must forget the tile in `onCombatFinished`.

## W2. The save stream writes 0 for what isn't a number, and nothing complains

`writeU8` to `writeF32` given a table, null, a bool, a string or any other value write 0
(probed 2026-12-24, `campaign/save_number_types`). `World.getEntityByID` and
`Tactical.getEntityByID` given one answer null.

**Vanilla leans on it.** `confront_warlord`, `raid_caravan`, `root_out_undead`,
`find_artifact`, `slave_uprising`, `free_greenskin_prisoners`, `barbarian_king` and
`decisive_battle` do `UnitsSpawned.push(party)` where the list holds IDs. A save then has a
0 there, and the contract's next update drops the party from the list as one that is gone.

**bb:** the same, with a warning in the log for a write.

## W3. A `createVec` given for tile coordinates names the tile its float bits spell

`World.spawnEntity`, `getTile` and `tileToWorld` take a tile's `Coords`, a `vec2i`. Given a
`vec2f` they read its two 32-bit floats as whole numbers (probed 2026-12-24,
`campaign/vec_bits`): `createVec(0, 0)` is the tile 0, 0, `createVec(1.4e-45, 0)` is 1, 0,
and `createVec(2, 3)` is far off any map. The other way round, tile coordinates given for a
position (`worldToTile`, `getAllEntitiesAtPos`) are tiny floats, a point next to 0, 0.

**Why.** A native reads the object it was handed without looking what it is.

**bb:** the same, with a warning in the log. Any other object there is a script error.

**Who does it:** Blazing Deserts+ 0.12 spawns a party at `createVec(0, 0)` as a new campaign
starts, and without this the campaign never began.

## W4. Percentage heights reach through flex boxes, and flex items shrink below their content

The UI's page is in quirks mode: a percentage height below parents with no height of their
own is a part of the nearest ancestor that has one. The original looks for it through flex
boxes and their items too (probed 2026-12-24, `bb-ui/probes/percent_heights.js`), where a
modern browser stops at them and the box collapses. And a flex item there shrinks as far as
it's told, not only down to its content (`bb-ui/probes/flex_shrink.js`).

**bb:** the same (`bb-ui/src/host/percent_heights.js`, `compat.js`). Only a height that a
script reads in the very call that built the box is still the browser's own.

**Who does it:** Blazing Deserts+ 0.12, its arena window.

## W5. The page's request 57 gets empty replies meant for nobody

Each call from the page into the scripts (`SQ.call`) has a number, counted from 1, and is
replied to by it. When a call's script calls back into the page, the original sends extra
empty replies. In a battle's first turn they all go to number 57, whichever call has it (probed
2026-12-26, seven battles on two maps; with the count moved by 1, 5, 16 or 72 it's still 57).
If 57 is the call of the first turn itself (`onEntityEntersFirstSlot`), the turn bar takes
the empty reply for its answer, logs "Failed to query entity data" and stays locked.

**Why.** Not known: the number looks like a leftover in memory, not like any call's own.

**bb:** each call gets one reply, its own.

**Who does it:** a battle started right after a campaign's load, by bbtales: its runner in the
original moves the count past 57 at the main menu.

## W6. `show()` on a shown state does nothing, `hide()` on a hidden one runs `onHide` again

A state (`world_state`, `tactical_state`, ...) runs its `onShow` only when `show()` finds it
hidden. `hide()` runs `onHide` every time (probed 2026-12-26, `campaign/state_visibility`, for
the root, the menu, the world, a battle and a state of our own). Two more things there:

1. Before the state's `onInit` neither does anything, and `isVisible()` stays false. The last of
   them is done right after `onInit`, unless `onInit` itself showed or hid the state.
2. The state's hooks are taken when it is added. An `onShow`, `onHide` or `onFinish` replaced on
   the instance later (`::RootState.get("WorldState").onShow = ...`) never runs, one replaced in
   the class before does.

**Vanilla leans on it.** A save loaded from a running campaign ends with `this.show()` on the
world, which is shown already: its `onShow` doesn't run. From the main menu it does.

**bb:** the same.

**Who does it:** a mod that refreshes something in `world_state.onShow` after a load has it work
from the main menu and not from a running campaign. The player's view is such a thing: a load
sets its radius to 1 (`campaign/load_player_view`), which hides everyone until the company's
next update.

## W7. An entity killed while the navigator carries it crashes the game

A unit killed in flight, with `Tactical.getNavigator()` still moving it, takes the game down with
an access violation in `Tactical.update()` some frames later. Probed 2026-12-30 in plain vanilla:
a thug killed right after `teleport` crashes it, the same blow once he has landed doesn't.

**bb:** the flight ends as the unit dies, the battle goes on.

**Who does it:** scripts that hurt a unit right after moving it. Ask
`Tactical.getNavigator().isTravelling(entity)` first, as vanilla's skills do.

## W8. A unit neither the map nor a roster holds is finished for good

A tactical unit lives while the map or a roster holds it. As the last of them lets it go its
`onFinish` runs, `isAlive()` is false, `getSprite()` gives null and `Tactical.getEntityByID` doesn't
find it. Placing it on the map again doesn't bring it back (probed 2026-12-30, `campaign/gone_units`).

**bb:** the same.

**Who does it:** scripts that go on with a unit after its death or its leaving the roster, as an
`onUpdateInjuryLayer` run by `setHitpoints` on a dead one: `getSprite("body").setBrush` raises.

## W9. A location beaten off the screen stays until the camera sees it

`fadeAndDie` lets an entity die 500 ms later, in its next think or as it is drawn. Locations don't
think, so one off the screen stays in the world, dead by its script (`isAlive()` is false) and still
holding its tile, till the camera comes. Probed 2026-12-30: with the company at 0,0 in 1280x720 a
camp 1080 px aside stayed for as long as the probe ran, parties at any distance were gone soon after
the world was unpaused.

**bb:** any location dies in 500 ms, seen or not.

**Who does it:** scripts that wait for a `WeakTableRef` of a location to become null. Ask
`isAlive()` too.

## W10. A tile's `IsContainingItemsFlipped` reads `IsContainingItems`

Whatever is written to it, reading it gives whether the tile has items: false right after
`= true` on an empty tile, true right after `= false` on one with items. Vanilla only writes it, as a
dead man's things fall. Probe: `menu/tile_items_flipped`.
