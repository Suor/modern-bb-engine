// mode: campaign seed=goneunits
// What is left of a unit off the map: one no roster holds is finished for good, a roster's stays
// whole. "leaving" is how it is seen from its `onRemovedFromMap`, once each time that runs.

local at = @(_x) ::Tactical.getTileSquare(_x, 8);
local look = function (_what, _e) {
	::logInfo("PROBE " + _what + " = string alive " + _e.isAlive() + ", placed " + _e.isPlacedOnMap()
		+ ", by id " + (::Tactical.getEntityByID(_e.getID()) != null) + ", body " + _e.hasSprite("body")
		+ ", tile empty " + at(2).IsEmpty);
};
// What a battle has and the units' callbacks ask for
::Tactical.resizeScene(16, 16);
::Tactical.OrientationOverlay <- {
	function addOverlay(_e) {}
	function removeOverlay(_e) {}
};
::Tactical.TurnSequenceBar <- {
	function addEntity(_e) {}
	function removeEntity(_e) {}
};
::Tactical.Entities <- {
	function addInstance(_e) {}
	function removeInstance(_e) { look("leaving", _e); }
};
local place = function (_e) {
	::Tactical.addEntityToMap(_e, at(2).Coords.X, at(2).Coords.Y);
};
local wolf = @() ::Tactical.spawnEntity("scripts/entity/tactical/enemies/direwolf", at(2).Coords.X, at(2).Coords.Y);
local roster = ::World.getTemporaryRoster(), other = ::World.createRoster(987654);
local bro = @() roster.create("scripts/entity/tactical/player");

local e = wolf(), body = e.getSprite("body");
look("a wolf", e);
e.removeFromMap();
look("off the map", e);
::logInfo("PROBE off the map, getSprite = bool " + (e.getSprite("body") != null));
::logInfo("PROBE off the map, its sprite held = bool " + body.HasBrush);
place(e);
look("placed again", e);
e.removeFromMap();
look("off the map again", e);

e = wolf();
e.die();
look("died", e);

e = wolf();
at(2).removeObject();
look("tile's removeObject", e);

e = bro();
look("a bro in a roster", e);
place(e);
look("on the map", e);
e.removeFromMap();
look("off the map, in a roster", e);
other.add(e);
roster.remove(e);
look("in the other roster", e);
// Off the map its callback asks for nothing: shown by a stand-in the unit's `onFinish` calls
local shown = function (_e, _roster) {
	_e.onRemovedFromMap = function () { look("leaving a roster of " + _roster.getSize(), _e); };
	return _e;
};
shown(e, other);
other.remove(e);
look("in none", e);
roster.add(e);
look("in a roster again", e);
roster.clear();

e = bro();
place(e);
roster.remove(e);
look("on the map, in no roster", e);
e.removeFromMap();
look("off the map, in no roster", e);

e = bro();
place(e);
e.die();
look("in a roster, died", e);
::logInfo("PROBE in a roster, died, roster of = integer " + roster.getSize());
roster.remove(e);
look("in a roster, died, then in none", e);

bro();
e = shown(bro(), roster);
roster.clear();
look("its roster cleared", e);

e = other.create("scripts/entity/tactical/player");
::World.deleteRoster(987654);
look("its roster deleted", e);

e = wolf();
::Tactical.clearScene();
::logInfo("PROBE its scene cleared = string alive " + e.isAlive() + ", by id "
	+ (::Tactical.getEntityByID(e.getID()) != null) + ", body " + e.hasSprite("body"));
foreach (key in ["OrientationOverlay", "TurnSequenceBar", "Entities"]) delete ::Tactical[key];
