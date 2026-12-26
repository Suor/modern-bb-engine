// mode: campaign seed=tilefloats
// Tactical.getTileSquare and getTile(x, y) given floats, in a battle against bandits, the AI
// paused: which tile the original takes (Hardened's map info passes them Math.ceil's floats). Then the
// tiles' IDs: 0 is of no tile on a map, only of a unit off it (MSU goes by that). A group of its own:
// it fights, and waits (`BbProbe.DeferDone`).

::BbProbe.DeferDone = true;
::__tileFloats <- {
	Waited = 0,
	function later( _ms, _f ) { ::Time.scheduleEvent(::TimeUnit.Real, _ms, _f, null); },
	function p( _k, _f )
	{
		local v;
		try { v = _f(); } catch (e) { v = "ERROR " + e; }
		::logInfo("PROBE " + _k + " = " + typeof v + " " + v);
	},
	function answerIntro( _ )
	{
		local screen = ::World.State.getEventScreen();
		if (screen != null && screen.isVisible()) screen.onButtonPressed(0);
		::__tileFloats.later(2500, ::__tileFloats.start);
	},
	function start( _ )
	{
		local st = ::World.State;
		local p = st.getLocalCombatProperties(st.getPlayer().getPos());
		p.CombatID = "Event";
		p.Entities = [];
		::Const.World.Common.addUnitsToCombat(p.Entities, ::Const.World.Spawn.BanditDefenders, 100, ::Const.Faction.Enemy);
		st.startScriptedCombat(p, false, false, true);
		::__tileFloats.later(50, ::__tileFloats.wait);
	},
	// How far a float budget of AP goes on a path of 5 tiles at 2 AP each: Legends' skills cost
	// float AP, and vanilla's disengage takes them off the budget.
	function pathCosts()
	{
		local e = ::Tactical.TurnSequenceBar.getActiveEntity(), nav = ::Tactical.getNavigator();
		local settings = nav.createSettings();
		settings.ActionPointCosts = ::Const.SameMovementAPCost;
		settings.FatigueCosts = ::Const.PathfinderMovementFatigueCost;
		settings.FatigueCostFactor = 0.0;
		settings.ActionPointCostPerLevel = 0;
		settings.FatigueCostPerLevel = 0;
		settings.AllowZoneOfControlPassing = true;
		settings.ZoneOfControlCost = 0;
		settings.AlliedFactions = e.getAlliedFactions();
		settings.Faction = e.getFaction();
		local ring = [], found = false;
		::Tactical.queryTilesInRange(e.getTile(), 5, 5, true, [], @( _t, _r ) _r.push(_t), ring);
		foreach (tile in ring)
		{
			if (!nav.findPath(e.getTile(), tile, settings, 0)) continue;
			// Nobody stands on the way: a unit's tile is passed, not stopped on.
			local free = true;
			for (local n = 1; n <= 5; n++)
				free = free && nav.getCostForPath(e, settings, n * 2, 1000).Tiles == n;
			if (!free) continue;
			found = true;
			break;
		}
		p("path of 5 tiles", @() found);
		foreach (ap in [3, 4, 5, 6, 3.9, 4.0, 4.1, 4.5, 4.99, 5.99, 0.5, -0.5])
		{
			local ap = ap;
			p("getCostForPath(" + typeof ap + " " + ap + " AP)", function() {
				local c = nav.getCostForPath(e, settings, ap, 1000);
				return c.Tiles + " tiles, " + c.ActionPointsRequired + " AP, complete " + c.IsComplete;
			});
		}
	},
	function ids( _name, _map )
	{
		local size = _map.getMapSize(), seen = {}, same = 0, zeros = 0;
		for (local x = 0; x < size.X; x++)
			for (local y = 0; y < size.Y; y++)
			{
				local id = _map.getTileSquare(x, y).ID;
				if (id in seen) same++;
				if (id == 0) zeros++;
				seen[id] <- true;
			}
		p(_name + " tiles of an ID seen before, of 0", @() same + ", " + zeros);
	},
	function offMap()
	{
		local e = ::World.getPlayerRoster().create("scripts/entity/tactical/player");
		p("off the map: placed", @() e.isPlacedOnMap());
		p("off the map: getTile", @() typeof e.getTile());
		p("off the map: ID", @() e.getTile().ID);
		p("off the map: the corner's", @() e.getTile().isSameTileAs(::Tactical.getTileSquare(0, 0)));
		p("off the map: its own", @() e.getTile().isSameTileAs(e.getTile()));
	},
	function wait( _ )
	{
		local P = ::__tileFloats, up = ("State" in ::Tactical) && ::Tactical.State != null;
		if (up) ::Tactical.State.m.IsAIPaused = true;
		up = up && ::Tactical.TurnSequenceBar.getActiveEntity() != null;
		if (!up && ++P.Waited < 1200)
		{
			P.later(50, P.wait);
			return;
		}
		if (up)
		{
			local at = @( _t ) _t.SquareCoords.X + "," + _t.SquareCoords.Y;
			P.p("getTileSquare(10, 12)", @() at(::Tactical.getTileSquare(10, 12)));
			P.p("getTileSquare(10.0, 12.0)", @() at(::Tactical.getTileSquare(10.0, 12.0)));
			P.p("getTileSquare(10.7, 12.2)", @() at(::Tactical.getTileSquare(10.7, 12.2)));
			P.p("getTileSquare(10.5, 12.5)", @() at(::Tactical.getTileSquare(10.5, 12.5)));
			P.p("getTileSquare(10.99, 12.99)", @() at(::Tactical.getTileSquare(10.99, 12.99)));
			P.p("getTile(10, 12)", @() at(::Tactical.getTile(10, 12)));
			P.p("getTile(10.7, 12.2)", @() at(::Tactical.getTile(10.7, 12.2)));
			P.p("getTile(10.5, 12.99)", @() at(::Tactical.getTile(10.5, 12.99)));
			P.pathCosts();
			P.ids("battle", ::Tactical);
			P.ids("world", ::World);
			P.offMap();
		}
		else P.p("battle", @() "ERROR the battle never began");
		::BbProbe.done();
	}
};
::__tileFloats.later(2500, ::__tileFloats.answerIntro);
