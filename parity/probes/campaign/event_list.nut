// mode: campaign seed=eventlist
// What `Time.hasEventScheduled` answers while events run: one running is still on the list,
// one it schedules joins after the last due one. Asked of Virtual events (1): a paused world has
// none. A group of its own: it waits for the events (`BbProbe.DeferDone`).

::BbProbe.DeferDone = true;
local virtual = ::TimeUnit.Virtual;
local has = function (_what) {
	::logInfo("PROBE " + _what + " = bool " + ::Time.hasEventScheduled(1));
};
has("before any");
::Time.scheduleEvent(virtual, 0, function (_) {
	has("first, running");
	::Time.scheduleEvent(virtual, 0, function (_) {
		has("scheduled by the first, running");
		::Time.scheduleEvent(::TimeUnit.Real, 1, function (_) {
			has("in the end");
			::BbProbe.done();
		}, null);
	}, null);
	has("first, another scheduled");
}, null);
::Time.scheduleEvent(::TimeUnit.Real, 0, @(_) has("next event of the pass"), null);
