// mode: menu
// The line a stack frame reports while it calls: the line after the call when the call ends
// one and the next line starts at the instruction after it, as the original's (3.0) search
// of the line table finds it. In a game script (event.setScreen calling the screen's
// start) and in a probe's own function. The table has the original's debug info, an
// `_OP_LINE` a line, which moves where that search lands.
local function p( _k, _f )
{
	local v;
	try { v = _f(); } catch (e) { v = "ERROR " + e; }
	::logInfo("PROBE " + _k + " = " + typeof v + " " + (v == null ? "null" : v));
}
local seen = [];
// Lines in this file count from here: where it sits in its group's script varies.
local first = ::getstackinfos(1).line;
local function look( ... )
{
	local s = ::getstackinfos(2);
	seen.push(s.func + " " + s.src + ":" + (s.src == "parity" ? "+" + (s.line - first) : "" + s.line));
}
local e = ::new("scripts/events/event");
try { e.setScreen({ ID = "A", Text = "", Options = [], start = look }); } catch (x) {}
p("event.setScreen calling start", @() seen.len() == 0 ? "not called" : seen[0]);
local function caller( _cb )
{
	_cb();
	local x = 1;
	_cb(); local y = 2;
	_cb(
	);
	return x + y;
}
seen.clear();
caller(look);
foreach (i, s in seen) p("a probe's function, call " + i, @() s);

// The same in a function of its own compiled source, where the search's path differs
// with and without the `_OP_LINE`s: each frame of the source, innermost first.
local frames = [];
local function record( _k )
{
	local out = [];
	for (local i = 2, s; s = ::getstackinfos(i); i++)
		if (s.src == "lines") out.push(s.func + ":" + s.line);
	frames.push(_k + " " + out.reduce(@(a, b) a + " " + b));
}
local function via( _f ) { _f(); }
local src = @"local via = vargv[0], record = vargv[1];
return function () {
local x = 1;
via(@() record(""lambda""));
x = 2;
via(function () { record(""fn""); });
x = 3;
local g = function () { record(""named""); };
via(g);
x = 4;
via(@() record(""lambda again""));
// a comment
via(@() record(""after a comment""));

via(@() record(""after a blank line""));
local y = [via(@() record(""in an array""))];
x = 5;
if (x == 5) via(@() record(""in an if""));
x = 6;
via(@() record(""multiline "" +
	""lambda""));
x = 7;
via(@(...) record(""vargs""));
x = 8;
return 1;
}";
::compilestring(src, "lines")(via, record)();
foreach (i, f in frames) p("frames " + i, @() f);
