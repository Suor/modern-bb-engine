// mode: campaign seed=statevis
// When a state's show() and hide() run its onShow and onHide, and what isVisible() says in them
// and after: on a state of the probe's own, the root, the main menu, the world (a load from the
// running campaign shows it) and a battle.
// A group of its own: it loads a campaign, fights, and waits (`BbProbe.DeferDone`).

::BbProbe.DeferDone = true;
::__stateVis <- {
	Trail = [],
	Inside = {},
	Own = null,
	Polls = 0,
	Frame = 0,
	// A hook ran: note it, then do once what the step wants done inside it.
	function hook( _name, _state )
	{
		local V = ::__stateVis;
		if (_name == "onInit") V.Frame = ::Time.getFrame();
		local late = _name == "onShow" && ::Time.getFrame() != V.Frame && V.Starts.len() > 0;
		V.Trail.push((late ? "a frame later " : "") + _name + "(" + _state.isVisible());
		if (_name in V.Inside) (delete V.Inside[_name])(_state);
		V.Trail.push(_name + ")" + _state.isVisible());
	},
	function report( _k, _state )
	{
		local V = ::__stateVis, trail = V.Trail.len() ? V.Trail.reduce(@(a, b) a + " " + b) : "none";
		V.Trail = [];
		::logInfo("PROBE " + _k + " = string " + trail + ", visible " + _state.isVisible());
	},
	function step( _k, _state, _f )
	{
		try { _f(_state); } catch (e) { ::__stateVis.Trail.push("ERROR " + e); }
		::__stateVis.report(_k, _state);
	},
	// show() and hide(), each twice, from where the state is and back.
	function twice( _k, _state )
	{
		local V = ::__stateVis, calls = ["show", "hide"];
		if (_state.isVisible()) calls.reverse();
		V.step(_k + " " + calls[1] + " at first", _state, @(s) s[calls[1]]());
		foreach (call in calls)
		{
			V.step(_k + " " + call, _state, @(s) s[call]());
			V.step(_k + " " + call + " again", _state, @(s) s[call]());
		}
		V.step(_k + " back", _state, @(s) s[calls[0]]());
		if (_state.isVisible() == (calls[0] == "show")) _state[calls[1]]();
		V.Trail = [];
	},
	// The hooks set on a state later may not run: a call its own script makes tells of them.
	function tell( _table, _name, _what )
	{
		local orig = _table[_name];
		_table[_name] = function( ... )
		{
			local what = _what(vargv);
			if (what != null) ::__stateVis.Trail.push(what);
			vargv.insert(0, this);
			return orig.acall(vargv);
		};
	},
	function later( _ms, _f ) { ::Time.scheduleEvent(::TimeUnit.Real, _ms, _f, null); },
	// A new state: what is done with it before its onInit and in it.
	Starts = [
		["nothing", null, null],
		["show before onInit", @(s) s.show(), null],
		["hide before onInit", @(s) s.hide(), null],
		["show, hide before onInit", function (s) { s.show(); s.hide(); }, null],
		["show before onInit, hide in it", @(s) s.show(), @(s) s.hide()],
		["hide before onInit, show in it", @(s) s.hide(), @(s) s.show()],
		["hide in onInit", null, @(s) s.hide()],
		["show, hide in onInit", null, function (s) { s.show(); s.hide(); }],
		["show twice in onInit", null, function (s) { s.show(); s.show(); }]
	],
	function start( _ )
	{
		local V = ::__stateVis;
		if (V.Own != null)
		{
			V.report("new, " + V.Starts.remove(0)[0], V.Own);
			if (V.Starts.len() == 0) return V.inited();
			V.Own.finish();
		}
		V.Own = ::RootState.add("BbProbeState" + V.Starts.len(), "bb_probe/visibility_state");
		if (V.Starts[0][2] != null) V.Inside.onInit <- V.Starts[0][2];
		if (V.Starts[0][1] != null)
			V.step("new, right after " + V.Starts[0][0], V.Own, V.Starts[0][1]);
		V.later(500, V.started);
	},
	function started( _ )
	{
		// The finished one's onFinish is no part of the next one's trail.
		::__stateVis.Trail = ::__stateVis.Trail.filter(@(_, e) e.find("onFinish") != 0);
		::__stateVis.start(null);
	},
	function inited()
	{
		local V = ::__stateVis, own = V.Own;
		own.hide();
		V.Trail = [];
		V.twice("own", own);
		V.Inside.onShow <- @(s) s.show();
		V.step("own show, onShow shows", own, @(s) s.show());
		V.Inside.onHide <- @(s) s.hide();
		V.step("own hide, onHide hides", own, @(s) s.hide());
		V.Inside.onShow <- @(s) s.hide();
		V.step("own show, onShow hides", own, @(s) s.show());
		if (!own.isVisible()) own.show();
		V.Trail = [];
		V.Inside.onHide <- @(s) s.show();
		V.step("own hide, onHide shows", own, @(s) s.hide());
		if (own.isVisible()) own.hide();
		V.Trail = [];
		foreach (name in ["onShow", "onHide", "onFinish"])
			own[name] = @() ::__stateVis.Trail.push("a hook set later");
		V.step("own show, hooks set later", own, @(s) s.show());
		V.step("own hide, hooks set later", own, @(s) s.hide());
		own.show();
		V.Trail = [];
		V.Inside.onFinish <- @(s) ::__stateVis.Trail.push("named '" + s.getName() + "', "
			+ (::RootState.get("BbProbeState1") != null ? "found" : "not found"));
		V.step("own finish", own, @(s) s.finish());
		V.later(500, V.finished);
	},
	function finished( _ )
	{
		local V = ::__stateVis;
		V.report("own finished", ::RootState);
		V.tell(::getroottable(), "logDebug", function (a) {
			if (typeof a[0] == "string" && a[0].find("RootState::") == 0) return a[0];
		});
		V.twice("root", ::RootState);
		local menu = ::RootState.get("MainMenuState");
		V.tell(menu.m.MainMenuScreen, "hide", @(a) "MainMenuScreen.hide");
		V.step("menu hide", menu, @(s) s.hide());
		V.step("menu hide again", menu, @(s) s.hide());
		V.tell(::World, "setVisible", @(a) "World.setVisible(" + a[0] + ")");
		V.tell(::Tactical, "setVisible", @(a) "Tactical.setVisible(" + a[0] + ")");
		V.twice("world", ::World.State);
		::World.State.saveCampaign("bb_probe_state_visibility");
		V.load();
	},
	// The load clears the events, so the poll is scheduled again.
	function load()
	{
		local V = ::__stateVis, clear = ::Time.clearEvents;
		V.poll <- @() V.later(100, V.loaded.bindenv(V));
		V.unwrap <- @() ::Time.clearEvents = clear;
		::Time.clearEvents = function ()
		{
			clear.call(::Time);
			V.poll();
		};
		::World.State.m.CampaignLoadTime = -100.0;
		::World.State.campaign_menu_module_onLoadPressed("bb_probe_state_visibility");
		V.report("world load pressed", ::World.State);
		V.poll();
	},
	function loaded( _ )
	{
		local V = ::__stateVis;
		if (::World.State.m.CampaignToLoadFileName != null || ::LoadingScreen.isVisible()
			|| ::LoadingScreen.isAnimating()) return V.poll();
		V.unwrap();
		V.report("world loaded", ::World.State);
		V.later(1000, V.fight);
	},
	function fight( _ )
	{
		local V = ::__stateVis, st = ::World.State;
		V.report("world a second later", st);
		local p = st.getLocalCombatProperties(st.getPlayer().getPos());
		p.CombatID = "Event";
		p.IsAutoAssigningBases = false;
		p.Entities = [];
		::Const.World.Common.addUnitsToCombat(p.Entities, ::Const.World.Spawn.BanditDefenders, 100,
			::Const.Faction.Enemy);
		st.startScriptedCombat(p, false, false, true);
		V.later(50, V.wait);
	},
	function wait( _ )
	{
		local V = ::__stateVis;
		local up = ("State" in ::Tactical) && ::Tactical.State != null
			&& ::Tactical.TurnSequenceBar.getActiveEntity() != null;
		if (!up && ++V.Polls < 1200) return V.later(50, V.wait);
		if (!up)
		{
			::logInfo("PROBE battle = string ERROR never began");
			return ::BbProbe.done();
		}
		::Tactical.State.m.IsAIPaused = true;
		V.report("world in a battle", ::World.State);
		V.twice("battle", ::Tactical.State);
		::BbProbe.done();
	}
};
::__stateVis.start(null);
