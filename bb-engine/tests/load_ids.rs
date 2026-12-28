//! Someone a script makes while a save's entities are read gets the id 0, as in the
//! original, not one that a brother read later has: MSU's dummy player, made as a loaded
//! brother takes his weapon, was drawn as the portrait of the next one.
//!
//! Skips without the Steam install.

use std::path::Path;

use bb_engine::{harness, tactical_player as player};

/// The company's last three have the highest ids; each brother's first skill makes a
/// stranger while `::__probe.on`.
const SETUP: &str = r#"
	for (local i = 0; i < 3; i++)
		::World.getPlayerRoster().create("scripts/entity/tactical/player").setStartValuesEx(["farmhand_background"]);
	::__probe <- {on = false, made = [], new = ::new};
	::new = function (path) {
		local p = ::__probe;
		if (p.on && path == "scripts/skills/special/double_grip") {
			p.on = false;
			p.made.push(::World.createRoster(77000 + p.made.len()).create("scripts/entity/tactical/player"));
			p.on = true;
		}
		return p.new(path);
	}
"#;

const STRANGERS: &str = r#"(function() {
	local made = ::__probe.made, wrong = "";
	if (made.len() < 3) wrong += "made only " + made.len() + "; ";
	foreach (m in made) if (m.getID() != 0) wrong += "id " + m.getID() + "; ";
	local after = ::World.createRoster(78000).create("scripts/entity/tactical/player").getID();
	foreach (b in ::World.getPlayerRoster().getAll()) if (b.getID() >= after) wrong += "a new id " + after + " after " + b.getID() + "; ";
	return wrong;
})()"#;

#[test]
fn those_made_during_a_load_take_no_saved_ids() {
	let dir = Path::new(harness::STEAM_DATA_DIR);
	if !dir.exists() {
		bb_engine::harness::skip(format!("{} not present", dir.display()));
		return;
	}
	let engine = harness::open_install(dir).expect("open install");
	harness::boot_menu(&engine).expect("boot the menu");
	harness::prepare_new_campaign(&engine, "rust-engine-test").expect("prepare the campaign");
	harness::start_new_campaign(&engine).expect("startNewCampaign");
	engine.run_script(SETUP, "setup").expect("setup");
	engine.run_script("::World.State.saveCampaign(\"bb_probe_load_ids\");", "save").expect("save");
	// The world state loads nothing within 4 s of its start.
	for _ in 0..300 {
		harness::run_frame(&engine, 1000.0 / 60.0).expect("frame");
	}
	let load = "::__probe.on = true; ::World.State.loadCampaign(\"bb_probe_load_ids\"); ::__probe.on = false;";
	engine.run_script(load, "load").expect("load");
	let wrong = player::eval_string(&engine, STRANGERS).expect("strangers").expect("a string");
	assert_eq!(wrong, "");
}
