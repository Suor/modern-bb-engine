// mode: campaign seed=loadview
// What a load from the running campaign leaves of the fog setting and of the player's view
// (`World.setPlayerPos`, `setPlayerVisionRadius`), which decides who is hidden from the player,
// up to the next update of the player's party. A group of its own: it loads a campaign.

::BbProbe.DeferDone = true;
::__loadView <- {
	Clear = ::Time.clearEvents,
	Load = ::World.load,
	At = ::createVec(::World.State.getPlayer().getPos().X + 30, ::World.State.getPlayer().getPos().Y),
	function report( _k )
	{
		local V = ::__loadView, pos = ::World.getPlayerPos();
		local at = pos.X == V.At.X && pos.Y == V.At.Y ? "as set" : pos.X + "," + pos.Y;
		::logInfo("PROBE " + _k + " = string pos " + at + ", radius "
			+ ::World.getPlayerVisionRadius() + ", fog " + ::World.isUsingFogOfWar());
	},
	// Another party on the player's tile, with its own visibility as it was spawned.
	function near( _k )
	{
		foreach (e in ::World.getAllEntitiesAtPos(::World.State.getPlayer().getPos(), 100.0))
			if (e.getName() == "Probe Brigands")
				return ::logInfo("PROBE " + _k + " = bool " + e.isHiddenToPlayer());
		::logInfo("PROBE " + _k + " = string none there");
	},
	function poll() { ::Time.scheduleEvent(::TimeUnit.Real, 100, ::__loadView.loaded, null); },
	function loaded( _ )
	{
		local V = ::__loadView;
		if (::World.State.m.CampaignToLoadFileName != null || ::LoadingScreen.isVisible()
			|| ::LoadingScreen.isAnimating()) return V.poll();
		::Time.clearEvents = V.Clear;
		::World.load = V.Load;
		V.report("loaded, paused");
		V.near("loaded, a party on the player's tile is hidden");
		::BbProbe.done();
	}
};
::World.FactionManager.getFactionOfType(::Const.FactionType.Bandits).spawnEntity(
	::World.State.getPlayer().getTile(), "Probe Brigands", false,
	::Const.World.Spawn.BanditRaiders, 100).setVisibleInFogOfWar(false);
::World.State.saveCampaign("bb_probe_load_player_view");
::World.setPlayerPos(::__loadView.At);
::World.setPlayerVisionRadius(500.0);
::World.setFogOfWar(false);
::__loadView.report("set");
::__loadView.near("set, a party on the player's tile is hidden");
::World.load = function( _name )
{
	::__loadView.report("before World.load");
	::__loadView.Load.call(::World, _name);
	::__loadView.report("after World.load");
};
// The load clears the events, so the poll is scheduled again.
::Time.clearEvents = function()
{
	::__loadView.Clear.call(::Time);
	::__loadView.poll();
};
::World.State.m.CampaignLoadTime = -100.0;
::World.State.campaign_menu_module_onLoadPressed("bb_probe_load_player_view");
::__loadView.poll();
