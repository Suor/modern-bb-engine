// mode: campaign seed=vecbits
// The natives that take tile coordinates (a vec2i) given a createVec's vec2f, and those that
// take a position (a vec2f) given a vec2i. Blazing Deserts+ 0.12 spawns a party at
// createVec(0, 0) as a new campaign starts. A small float's bits spell a small whole number:
// 1.4e-45 is 1.
local function p( _k, _f )
{
	local v;
	try { v = _f(); } catch (e) { v = "ERROR " + e; }
	::logInfo("PROBE " + _k + " = " + v);
}
local at = @( _t ) _t == null ? "null" : _t.Coords.X + "," + _t.Coords.Y;
local xy = @( _v ) _v.X + "," + _v.Y;
// The float whose bits are the whole number _n
local bits = @( _n ) _n * 1.401298464324817e-45;
local party = "scripts/entity/world/party";
local W = ::World, coords = W.State.getPlayer().getTile().Coords;
local mine = ::createVec(bits(coords.X), bits(coords.Y));

p("vec2f keeps small floats", @() mine.X > 0 && mine.Y > 0);
p("getTile(createVec(0, 0))", @() at(W.getTile(::createVec(0, 0))));
p("getTile(bits of the player's) is it", @() at(W.getTile(mine)) == xy(coords));
p("tileToWorld(createVec(0, 0))", @() xy(W.tileToWorld(::createVec(0, 0))));
p("tileToWorld(bits of 5, 7)", @() xy(W.tileToWorld(::createVec(bits(5), bits(7)))));
p("tileToWorld(5, 7)", @() xy(W.tileToWorld(W.getTile(5, 7).Coords)));
local e;
p("spawnEntity(createVec(0, 0)) is at", function () {
	e = W.spawnEntity(party, ::createVec(0, 0));
	return at(e.getTile());
});
p("spawnEntity(createVec(0, 0)) pos", @() xy(e.getPos()));
if (e != null) e.die();
e = null;
p("spawnEntity(bits of the player's) is there", function () {
	e = W.spawnEntity(party, mine);
	return at(e.getTile()) == xy(coords);
});
if (e != null) e.die();
p("worldToTile(coords 0, 0)", @() xy(W.worldToTile(W.getTile(0, 0).Coords)));
p("worldToTile(the player's coords)", @() xy(W.worldToTile(coords)));
local count = @( _pos ) W.getAllEntitiesAtPos(_pos, 100.0).len();
p("getAllEntitiesAtPos(coords, 100) is as at 0, 0",
	@() count(coords) == count(::createVec(0, 0)));
