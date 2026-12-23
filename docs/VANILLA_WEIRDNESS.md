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

**Who does it:** Background Bonuses 1.16.1, its druid and drifter (`StartTile`).
