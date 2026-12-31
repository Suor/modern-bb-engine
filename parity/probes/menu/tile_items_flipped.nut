// mode: menu
// A battle tile's `IsContainingItemsFlipped`: what is read back after each write to it and to
// `IsContainingItems`.

::Tactical.resizeScene(12, 12);
local tile = ::Tactical.getTileSquare(1, 1);
local told = function( _key ) {
	::logInfo("PROBE " + _key + " = string flipped=" + tile.IsContainingItemsFlipped
		+ " items=" + tile.IsContainingItems);
};
told("fresh");
tile.IsContainingItemsFlipped = true;
told("flipped, no items");
tile.IsContainingItems = true;
told("items");
tile.IsContainingItemsFlipped = false;
told("items, not flipped");
tile.IsContainingItems = false;
told("no items");
tile.IsContainingItemsFlipped = true;
tile.clear();
told("cleared");
