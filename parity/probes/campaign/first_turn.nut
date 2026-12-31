// mode: campaign seed=firstturn
// What the scripts put off by 1 ms as they place a battle's units has run before the first turn
// starts: the turn order bar starts it, some frames later. A group of its own: it fights, and
// waits for the battle (`BbProbe.DeferDone`).

::BbProbe.DeferDone = true;
::__firstTurn <- {
	Placed = 0,
	Ran = 0,
	Turns = 0,
	Waited = 0,
	spawnEntity = ::Tactical.spawnEntity,
	addEntityToMap = ::Tactical.addEntityToMap,
	function log( _k, _v ) { ::logInfo("PROBE " + _k + " = " + typeof _v + " " + _v); },
	function later( _ms, _f ) { ::Time.scheduleEvent(::TimeUnit.Real, _ms, _f, null); },
	function placed( _e )
	{
		if (!::isKindOf(_e, "actor")) return;
		local p = ::__firstTurn;
		p.Placed++;
		::Time.scheduleEvent(::TimeUnit.Virtual, 1, function( _ ) { ::__firstTurn.Ran++; }, null);
		local start = _e.onTurnStart;
		_e.onTurnStart <- function()
		{
			local p = ::__firstTurn;
			if (p.Turns++ == 0)
			{
				p.log("units placed", p.Placed > 0);
				p.log("not run by the first turn", p.Placed - p.Ran);
			}
			return start.call(this);
		};
	},
	function answerIntro( _ )
	{
		local screen = ::World.State.getEventScreen();
		if (screen != null && screen.isVisible()) screen.onButtonPressed(0);
		::__firstTurn.later(2500, ::__firstTurn.start);
	},
	function start( _ )
	{
		::Tactical.spawnEntity = function( ... )
		{
			vargv.insert(0, this);
			local e = ::__firstTurn.spawnEntity.acall(vargv);
			::__firstTurn.placed(e);
			return e;
		};
		::Tactical.addEntityToMap = function( _e, _x, _y )
		{
			::__firstTurn.addEntityToMap.call(this, _e, _x, _y);
			::__firstTurn.placed(_e);
		};
		local st = ::World.State;
		local p = st.getLocalCombatProperties(st.getPlayer().getPos());
		p.CombatID = "Event";
		p.IsAutoAssigningBases = false;
		p.Entities = [];
		::Const.World.Common.addUnitsToCombat(p.Entities, ::Const.World.Spawn.BanditDefenders, 100, ::Const.Faction.Enemy);
		st.startScriptedCombat(p, false, false, true);
		::__firstTurn.later(50, ::__firstTurn.wait);
	},
	function wait( _ )
	{
		local p = ::__firstTurn;
		if (p.Turns == 0 && ++p.Waited < 1200)
		{
			p.later(50, p.wait);
			return;
		}
		if (p.Turns == 0) p.log("battle", "ERROR no turn started");
		::Tactical.spawnEntity = p.spawnEntity;
		::Tactical.addEntityToMap = p.addEntityToMap;
		::BbProbe.done();
	}
};
::__firstTurn.later(2500, ::__firstTurn.answerIntro);
