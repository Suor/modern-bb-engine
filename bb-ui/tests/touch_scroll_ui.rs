//! A touchpad moves the page's lists with the fingers, pixel for pixel whatever the
//! list's own wheel step, on by inertia, and no other list than the one it began on.
//! Mods' own wheel listeners still get notches, as many as from a wheel. Skips without a
//! Steam install.
//!
//! Run: `cargo test -p bb-ui --features cef --test touch_scroll_ui`
//!
//! A plain `main` (`harness = false`): Chromium re-runs this binary for its child
//! processes, and CEF can only start once per process.

use std::path::Path;
use std::process::ExitCode;

use bb_engine::harness::STEAM_DATA_DIR;
use bb_ui::host::{Echo, HostConfig, TouchScroll, UiSession, goldens};

#[path = "support/gpu_page.rs"]
mod gpu_page;

const NAME: &str = "a_touchpad_moves_lists_with_the_fingers";

/// Two lists of vanilla's side by side, the first at a taxidermist's step of the wheel; a
/// box scrolled by the browser; and one whose mod moves it by the wheel's direction only.
const PAGE: &str = r#"(function () {
	var root = $('<div id="touch" style="position:absolute;left:0;top:0;width:100%;height:100%;z-index:99999"/>');
	$('body').append(root);
	function place(id, left) {
		return $('<div id="' + id + '" style="position:absolute;z-index:0;top:0;width:200px;height:300px;left:' + left + 'px"/>')
			.appendTo(root);
	}
	function list(id, left, step) {
		var made = place(id, left).createList(step);
		made.css({ width: 200, height: 300 });
		made.findListScrollContainer().append('<div style="height:2000px"/>');
	}
	list('first', 0, 8.85);
	list('second', 300, 1.77);
	place('native', 600).css('overflow', 'auto').append('<div style="height:2000px"/>');
	window.__turns = [];
	place('own', 900).append('<div id="owned" style="height:300px;overflow:hidden"><div style="height:2000px"/></div>')
		.on('mousewheel', function (e) {
			window.__turns.push(e.originalEvent.wheelDelta);
			return false;
		});
	return true;
})()"#;

fn ensure(ok: bool, error: String) -> Result<(), String> {
	if ok { Ok(()) } else { Err(error) }
}

/// The fingers (or the inertia) moved the content by `px`, ten to a notch.
fn turn(px: f64, start: bool, inertia: bool) -> TouchScroll {
	TouchScroll { px, notch: 10.0, start, inertia }
}

fn check(data_dir: &Path) -> Result<(), String> {
	let config = HostConfig { width: 1280, height: 720, sink: Some(gpu_page::sink()?), ..HostConfig::default() };
	let session = UiSession::start(data_dir, config, Echo::Off)?;
	session.boot_menu()?;
	session.eval(PAGE)?;
	session.run_frames(0.3)?;
	let scroll = |x: i64, turn: TouchScroll| session.touch_scroll(x, 150, &turn);
	let is = |what: &str, code: &str, expected: &str| {
		let got = session.eval(code)?.to_text();
		ensure(got == expected, format!("{what}: {got}, not {expected}"))
	};
	let first = "$('#first .aciSb_cnt')[0].scrollTop";
	let second = "$('#second .aciSb_cnt')[0].scrollTop";
	let native = "$('#native')[0].scrollTop";

	scroll(100, turn(-3.0, true, false))?;
	is("the first pixels", first, "3")?;
	scroll(100, turn(-40.0, false, false))?;
	is("the content follows the fingers", first, "43")?;
	for _ in 0..10 {
		scroll(100, turn(-0.25, false, false))?;
	}
	scroll(100, turn(-0.5, false, false))?;
	is("parts of a pixel add up", first, "46")?;
	scroll(100, turn(6.0, false, false))?;
	is("and back", first, "40")?;

	// The pointer is over the other list as the inertia goes on.
	ensure(scroll(400, turn(-20.0, false, true))?, "the inertia stopped off its list".into())?;
	is("the inertia moves its list", first, "60")?;
	is("and not the one under the pointer", second, "0")?;
	ensure(!scroll(100, turn(-9000.0, false, true))?, "the inertia went on past the end".into())?;
	is("to the end", "(function (e) { return e.scrollHeight - e.clientHeight - e.scrollTop; })($('#first .aciSb_cnt')[0])", "0")?;

	// Another screen opened over the list.
	scroll(400, turn(-10.0, true, false))?;
	session.eval("$('<div id=\"over\" style=\"position:absolute;left:0;top:0;width:100%;height:100%;z-index:99\"/>').appendTo('#touch'); 0")?;
	ensure(!scroll(400, turn(-10.0, false, true))?, "the inertia went on under another screen".into())?;
	is("a covered list stays", second, "10")?;
	session.eval("$('#over').remove(); 0")?;

	scroll(700, turn(-25.0, true, false))?;
	is("a box the browser scrolls", native, "25")?;

	// Four pixels an event, 40 in all, are four notches.
	for i in 0..10 {
		scroll(1000, turn(-4.0, i == 0, false))?;
	}
	is("a mod's own listener", "window.__turns.join()", "\"-3600,-3600,-3600,-3600\"")?;
	ensure(!scroll(1000, turn(-30.0, false, true))?, "inertia for a mod's own listener".into())?;
	is("no turns by inertia", "window.__turns.length", "4")?;

	// One that takes the wheel before the list under it: a tooltip that scrolls.
	session.eval(
		"window.__turns = []; $('#second .aciSb_cnt')[0].scrollTop = 0; \
		 window.__take = function (e) { window.__turns.push(e.wheelDelta); e.preventDefault(); e.stopImmediatePropagation(); }; \
		 window.addEventListener('mousewheel', window.__take, true); 0",
	)?;
	for i in 0..10 {
		scroll(400, turn(-4.0, i == 0, false))?;
	}
	is("the list under a tooltip that took the wheel", second, "0")?;
	is("the tooltip's turns", "window.__turns.length", "4")?;
	session.eval("window.removeEventListener('mousewheel', window.__take, true); 0")?;

	// On the screen the content moves as far as the fingers at any UI scale.
	goldens::set_ui_scale(&session, 2.0)?;
	session.run_frames(0.5)?;
	session.eval("$('#first .aciSb_cnt')[0].scrollTop = 0; 0")?;
	scroll(200, turn(-40.0, true, false))?;
	is("at a UI scale of 2", first, "20")
}

fn main() -> ExitCode {
	if let Some(code) = bb_ui::host::run_subprocess() {
		return ExitCode::from(code.clamp(0, 255) as u8);
	}
	// A runner's `--list` (cargo-nextest's), answered before a display starts.
	if let Some(code) = bb_engine::harness::list_case(NAME) {
		return code;
	}
	// Chromium paints the page through a display connection: a headless gamescope's.
	bb_ui::host::with_display(run_main)
}

fn run_main() -> ExitCode {
	let data_dir = Path::new(STEAM_DATA_DIR);
	if !data_dir.exists() {
		return bb_engine::harness::skip_case(NAME, format!("{STEAM_DATA_DIR} not present"));
	}
	match check(data_dir) {
		Ok(()) => {
			println!("test {NAME} ... ok");
			ExitCode::SUCCESS
		}
		Err(error) => {
			println!("test {NAME} ... FAILED\n{error}");
			ExitCode::FAILURE
		}
	}
}
