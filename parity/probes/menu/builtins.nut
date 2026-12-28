// mode: menu
// Squirrel 3.0's own functions: their parameters, what they return, and those only later
// versions have.
local p = function (_k, _f) {
	local v;
	try { v = _f(); } catch (e) { v = "ERROR " + e; }
	local t = typeof v;
	::logInfo("PROBE " + _k + " = " + t + (t == "array" || t == "table" ? " of " + v.len() : " " + v));
}
local has = function (_o, _names) {
	local found = "";
	foreach (n in _names) {
		local f = null;
		try { f = _o[n]; } catch (e) {}
		if (f != null) found += " " + n;
	}
	return found;
}
p("assert", @() assert(true));
p("assert with a message", @() assert(true, "message"));
p("tointeger with a base", @() "ff".tointeger(16));
p("tolower of a range", @() "ABCD".tolower(0, 2));
p("toupper of a range", @() "abcd".toupper(0, 2));
p("reduce", @() [1, 2].reduce(@(a, b) a + b));
p("reduce with a start", @() [1, 2].reduce(@(a, b) a + b, 10));
p("reduce nothing", @() [].reduce(@(a, b) a + b));
p("map", @() [5, 6].map(@(v) v + 1)[1]);
p("map with an index", @() [5, 6].map(@(v, i) i)[1]);
p("map with a default", @() [5, 6].map(@(v, i = 7) i)[1]);
p("map by a native", @() [5, 6].map(typeof 1 == "integer" ? ::type : null)[1]);
p("apply", @() [5, 6].apply(@(v) v + 1));
p("apply with an index", @() [5, 6].apply(@(v, i) i));
p("append", @() [].append(1));
p("push", @() [].push(1));
p("extend", @() [].extend([1]));
p("insert", @() [2, 1].insert(0, 1));
p("remove", @() [2, 1].remove(0));
p("resize", @() [2, 1].resize(1));
p("reverse", @() [2, 1].reverse());
p("sort", @() [2, 1].sort());
p("sort one", @() [2].sort());
p("sort by a bool", @() [3, 1, 2].sort(@(a, b) a > b));
p("clear an array", @() [2].clear());
p("clear a table", @() {a = 1}.clear());
p("rawset", @() {}.rawset("a", 1));
p("rawdelete", @() {a = 1}.rawdelete("a"));
p("setdelegate", @() {}.setdelegate({}));
p("a changed array", function () {
	local a = [3, 1];
	a.push(2); a.extend([5]); a.insert(0, 9); a.sort(); a.reverse(); a.resize(4); a.apply(@(v) v * 2);
	return a[0] + " " + a[1] + " " + a[2] + " " + a[3];
});
p("a table's", @() has({}, ["len", "rawget", "filter", "keys", "map", "values"]));
p("a function's", @() has(function () {}, ["call", "bindenv", "getinfos", "getroot", "setroot"]));
p("a thread's", @() has(::newthread(function () {}), ["call", "wakeup", "wakeupthrow"]));
p("root's", @() has(::getroottable(), ["format", "split", "strip", "endswith", "escape", "printf",
	"startswith"]));
