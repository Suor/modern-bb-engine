// mode: menu
// Math.rand / seedRandom / seedRandomString sequences.
local function p( _k, _f )
{
	local v;
	try { v = _f(); } catch (e) { v = "ERROR " + e; }
	::logInfo("PROBE " + _k + " = " + typeof v + " " + v);
}
local function seq( _n, _f )
{
	local s = "";
	for (local i = 0; i < _n; i++) s += (i > 0 ? "," : "") + _f();
	return s;
}
::Math.seedRandom(42);
p("seed42 rand(0,1000)", @() seq(12, @() ::Math.rand(0, 1000)));
p("seed42 then rand(-5,5)", @() seq(12, @() ::Math.rand(-5, 5)));
p("rand(5,5)", @() ::Math.rand(5, 5));
p("rand(10,1)", @() ::Math.rand(10, 1));
p("rand(0.5,3.7)", @() seq(6, @() ::Math.rand(0.5, 3.7)));
::Math.seedRandom(0);
p("seed0 rand(1,100)", @() seq(8, @() ::Math.rand(1, 100)));
::Math.seedRandom(-7);
p("seed-7 rand(1,100)", @() seq(8, @() ::Math.rand(1, 100)));
::Math.seedRandom(4294967296 + 5);
p("seed2^32+5 rand(1,100)", @() seq(8, @() ::Math.rand(1, 100)));
::Math.seedRandomString("rust-engine-test");
p("seedString rand(0,99)", @() seq(12, @() ::Math.rand(0, 99)));
::Math.seedRandomString("");
p("seedString empty rand(0,99)", @() seq(8, @() ::Math.rand(0, 99)));
// The bounds as 32-bit integers: 99999999999 is 1215752191, 199999999999 is below 1.
::Math.seedRandom(42);
p("rand(1,99999999999)", @() seq(4, @() ::Math.rand(1, 99999999999)));
p("rand(1,199999999999)", @() seq(4, @() ::Math.rand(1, 199999999999)));
p("rand(4294967297,4294967305)", @() seq(4, @() ::Math.rand(4294967297, 4294967305)));
p("rand(0,2147483647)", @() seq(4, @() ::Math.rand(0, 2147483647)));
// A range of 2^31 numbers and up.
p("rand(-1,2147483647)", @() seq(4, @() ::Math.rand(-1, 2147483647)));
p("rand(-2000000000,2000000000)", @() seq(4, @() ::Math.rand(-2000000000, 2000000000)));
p("then rand(1,100)", @() seq(4, @() ::Math.rand(1, 100)));
p("rand(0,1e10)", @() seq(4, @() ::Math.rand(0, 1e10)));
p("then rand(1,100) again", @() seq(4, @() ::Math.rand(1, 100)));
