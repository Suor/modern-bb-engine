// mode: menu
// What the compiler makes of text source (a mod's `.nut`): the original's is Squirrel 3.0.4,
// where `in` and `instanceof` bind as loosely as `&&`, a `const` can't be a bool, an `if`'s
// or `else`'s block ends its line, and a `case` on a local takes the comparison's result.
local function p( _k, _f )
{
	local v;
	try { v = _f(); } catch (e) { v = "ERROR " + e; }
	::logInfo("PROBE " + _k + " = " + typeof v + " " + (v == null ? "null" : v));
}
local tb = { a = 1 };
p("\"a\" in tb == false", @() "a" in tb == false);
p("\"b\" in tb == false", @() "b" in tb == false);
p("\"a\" in tb && false", @() "a" in tb && false);
p("!(\"b\" in tb) == true", @() !("b" in tb) == true);
local C = class {};
local c = C();
p("c instanceof C == false", @() c instanceof C == false);
p("switch on a local", function() {
	local x = 2, r = "none";
	switch (x) { case 1: r = "one"; break; case 2: r = "two"; break; default: r = "default"; }
	return r + ", x after: " + x;
});
p("y += 1 || 0", function() { local y = 0; y += 1 || 0; return y; });

local function compiled( _src )
{
	return function () { return ::compilestring(_src)(); };
}
p("const C = true", compiled("const C = true; return C;"));
p("enum E { A = false }", compiled("enum E { A = false } return E.A;"));
p("} else { } on the same line as the next statement",
	compiled("local a = 1, r = 0; if (a) { r = 1; } else { r = 2; } r += 10; return r;"));
p("case on a local, matching", function() {
	local x = 2, two = 2, r = "none";
	switch (x) { case two: r = "two"; break; default: r = "default"; }
	return r + ", two after: " + two;
});
p("case on a local, not matching", function() {
	local x = 3, two = 2, r = "none";
	switch (x) { case two: r = "two"; break; default: r = "default"; }
	return r + ", two after: " + two;
});
p("\\u in a string", compiled("return \"\\u0041\";"));
p("rawcall is a name", compiled("local rawcall = 1; return rawcall;"));
p("__LINE__ is a name", compiled("local __LINE__ = 1; return __LINE__;"));
