// mode: menu
// What UI.connect and JSHandle.connectToModule take for the script's side: a table, or a class
// instance (mod_live_console's connection), and what comes back. The world's screen is unused in the
// menu; on a screen the page has none of, disconnecting crashes the original.
local function p( _k, _f )
{
	local v;
	try { v = _f(); } catch (e) { v = "ERROR " + e; }
	::logInfo("PROBE " + _k + " = " + typeof v + " " + v);
}
local Side = class { function onX() {} };
local function connect( _obj )
{
	local h = ::UI.connect("WorldScreen", _obj);
	local kind = typeof h;
	::UI.disconnect(h);
	return kind;
}
local function connectModule( _obj )
{
	local h = ::UI.connect("WorldScreen", {});
	local m = h.connectToModule("ActiveContractPanelModule", _obj);
	local kind = typeof m;
	m.disconnect();
	h.disconnect();
	return kind;
}
p("connect a table", @() connect({ function onX() {} }));
p("connect an instance", @() connect(Side()));
p("connect a module to a table", @() connectModule({ function onX() {} }));
p("connect a module to an instance", @() connectModule(Side()));
