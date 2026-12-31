// mode: menu
// Floats natives return, to the bit: 32 of them, as every float of the original's.
local seed = 12345;
local next = function ()
{
	seed = (seed * 1103 + 12347) % 1048573;
	return seed;
}
local unit = @() next() / 1048576.0;
local function row( _k, _f )
{
	local s = "";
	for (local i = 0; i < 16; i++) s += format(" %.17g", _f());
	::logInfo("PROBE " + _k + " = string" + s);
}
local root = getroottable();
foreach (name in ["sin", "cos", "tan", "atan", "exp"])
{
	local f = root[name];
	row(name, @() f((unit() - 0.5) * 20));
}
foreach (name in ["asin", "acos"])
{
	local f = root[name];
	row(name, @() f(unit() * 2 - 1));
}
foreach (name in ["sqrt", "log", "log10"])
{
	local f = root[name];
	row(name, @() f(unit() * 1000 + 0.001));
}
row("atan2", @() ::atan2(unit() - 0.5, unit() - 0.5));
row("pow", @() ::pow(unit() * 200, unit() * 3));
row("Math.pow", @() ::Math.pow(unit() * 200, 1.9));
row("tofloat", @() ("0." + next()).tofloat());
local vec = @() ::createVec((unit() - 0.5) * 3000, (unit() - 0.5) * 3000);
row("getVecDistance", @() ::getVecDistance(vec(), vec()));
row("getVecDir X", @() ::getVecDir(vec(), vec()).X);
row("getVecDir Y", @() ::getVecDir(vec(), vec()).Y);
// An archer's weight for a target, 9164.99999 in 64 bits
row("floor(pow())", @() ::Math.floor(::Math.pow(10209931 / 8388608.0 * 100, 1.9)));
