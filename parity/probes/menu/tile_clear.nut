// mode: menu
// What a battle tile's `clear()` resets beside its details, and what `clear(flags)` leaves: camps
// clear the bushes off their ground, and who stands there isn't hidden any more.

::Tactical.resizeScene(12, 12);
local fields = {
	Level = 2, Type = 3, Subtype = 4, BlendPriority = 5, IsBadTerrain = true,
	IsSpecialTerrain = true, IsDefensibleTerrain = true, IsHidingEntity = true
};
local names = [];
foreach (k, v in fields) names.push(k);
names.sort();
local make = function( _x, _y ) {
	local tile = ::Tactical.getTileSquare(_x, _y);
	foreach (k in names) tile[k] = fields[k];
	tile.Properties.add("Corpse");
	tile.Items.push("thing");
	return tile;
};
local told = function( _key, _tile ) {
	local out = "";
	foreach (k in names) out += k + "=" + _tile[k] + " ";
	out += "IsCorpseSpawned=" + _tile.IsCorpseSpawned + " Corpse=" + _tile.Properties.has("Corpse");
	out += " Items=" + _tile.Items.len() + " IsContainingItems=" + _tile.IsContainingItems;
	::logInfo("PROBE " + _key + " = string " + out);
};
local tile = make(1, 1);
told("set", tile);
tile.clear();
told("clear()", tile);
local flags = [];
foreach (k, v in ::Const.Tactical.DetailFlag) flags.push([v, k]);
flags.sort(@( _a, _b ) _a[0] <=> _b[0]);
local all = 0;
foreach (i, f in flags) {
	all = all | f[0];
	tile = make(2 + i, 3);
	tile.clear(f[0]);
	told("clear(" + f[1] + ")", tile);
}
foreach (i, f in [0, all, -1]) {
	tile = make(2 + i, 5);
	tile.clear(f);
	told("clear(" + (f == all ? "all of them" : f) + ")", tile);
}
