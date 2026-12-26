// mode: campaign seed=rust-engine-test
// Where the battle camera is after Tactical.resizeScene, on maps whose middle rounds each way, big
// enough for no edge to push it, and after Tactical.clearScene. The battle before leaves it zoomed
// out: tactical_state.onBattleEnded calls zoomTo(2.0).

local camera = ::Tactical.getCamera();
local look = function (_key) {
	local pos = camera.getPos();
	::logInfo("PROBE battle_camera." + _key + " = string zoom " + camera.Zoom + " level " + camera.Level
		+ " pos " + pos.X + " " + pos.Y);
};
foreach (size in [[32, 32], [33, 33], [40, 28], [34, 35], [31, 29], [42, 33], [38, 41], [35, 30]]) {
	::Tactical.resizeScene(size[0], size[1]);
	camera.Zoom = 1.5;
	camera.Level = 1;
	camera.setPos(::createVec(1500, 1300));
	::Tactical.resizeScene(size[0], size[1]);
	look(size[0] + "x" + size[1]);
	::Tactical.clearScene();
}
look("cleared");
