// mode: campaign seed=numbertypes
// The save stream's number writes given what is no number or string, and what a load reads back; getEntityByID given the same. Vanilla's contracts do both with a party where its ID belongs (UnitsSpawned.push(party)).
local function p( _k, _f )
{
	local v;
	try { v = _f(); } catch (e) { v = "ERROR " + e; }
	::logInfo("PROBE " + _k + " = " + typeof v + (typeof v == "table" ? "" : " " + v));
}
local writers = ["U8", "I8", "U16", "I16", "U32", "I32", "F32"];
local party = ::World.State.getPlayer();
local kinds = ["null", "true", "false", "table", "party", "array", "function", "instance"];
local values = [null, true, false, {}, party, [1], function () {}, ::createVec(1, 2)];
foreach (i, k in kinds)
{
	local v = values[i];
	p("World.getEntityByID(" + k + ")", @() ::World.getEntityByID(v));
	p("Tactical.getEntityByID(" + k + ")", @() ::Tactical.getEntityByID(v));
}
local id = party.getID();
p("World.getEntityByID(string)", @() ::World.getEntityByID(id + ""));
p("Tactical.getEntityByID(string)", @() ::Tactical.getEntityByID(id + ""));
p("World.getEntityByID(its ID) is it", @() ::World.getEntityByID(id).getID() == id);
p("World.getEntityByID(its ID, a float) is it", @() ::World.getEntityByID(id + 0.5).getID() == id);
local flags = ::World.Flags;
local onSerialize = flags.onSerialize, onDeserialize = flags.onDeserialize;
flags.onSerialize = function ( _out )
{
	foreach (w in writers)
		foreach (i, k in kinds)
		{
			local v = values[i];
			p("write" + w + "(" + k + ")", @() _out["write" + w](v));
		}
	_out.writeU8(42);
	return onSerialize(_out);
};
flags.onDeserialize = function ( _in )
{
	foreach (w in writers)
		foreach (k in kinds)
			p("read" + w + " of " + k, @() _in["read" + w]());
	p("readU8 after", @() _in.readU8());
	return onDeserialize(_in);
};
::World.State.m.IsAutosaving = false;
p("save", @() ::World.State.saveCampaign("bb_probe_numbertypes"));
flags.onSerialize = onSerialize;

::BbProbe.DeferDone = true;
local clear = ::Time.clearEvents, poll, check;
poll = @() ::Time.scheduleEvent(::TimeUnit.Real, 100, check, null);
check = function( _ )
{
	if (::World.State.m.CampaignToLoadFileName != null || ::LoadingScreen.isVisible()) return poll();
	::Time.clearEvents = clear;
	::World.Flags.onDeserialize = onDeserialize;
	::PersistenceManager.deleteStorage("bb_probe_numbertypes");
	::BbProbe.done();
};
::Time.clearEvents = function()
{
	clear.call(::Time);
	poll();
};
::World.State.m.CampaignLoadTime = -100.0;
::World.State.campaign_menu_module_onLoadPressed("bb_probe_numbertypes");
poll();
