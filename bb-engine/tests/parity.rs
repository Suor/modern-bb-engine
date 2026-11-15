//! The ground-truth parity suite. Runs every probe in `parity/probes/` in our
//! engine, exactly as `parity/capture.py` runs them in the original game through bb-test
//! (grouped by mode and seed, concatenated in name order, each in its own function behind
//! a `PROBE_SECTION` marker: `bb_test_core`'s test files and groups), and compares each
//! `PROBE key = value` line with the golden captured from the original
//! (`parity/goldens/`), as bb-test compares (`bb_test_core::compare`): by key, a key
//! logged more than once value by value in order.
//!
//! A probe with a `// compare: subset` line is a coverage check: only the original's
//! lines must appear in ours.
//!
//! A probe compares what gets logged with a log window: after a `PROBE_LOG <key>` line,
//! every row logged up to the next `PROBE` line (by the scripts or the engine, any tag
//! or level) must match the original's, in count and order (`bb_test_core::output`).
//!
//! A known, accepted difference is listed in `parity/divergences.txt` as
//! `probe | key | reason`; one that starts matching again fails the test, so the list
//! stays honest. A probe without a golden is reported (capture it) but does not fail.
//! `PARITY_DUMP=<dir>` also writes our engine's output per probe there, for review.
//! Skips if the Steam install is missing, and skips the campaign probes if it lacks a
//! DLC: the campaign goldens were captured with every DLC, and each changes a new
//! campaign (Fangshire's helmet in the starting stash shifts every later draw).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use bb_engine::{harness, tactical_player};
use bb_test_core::group;
use bb_test_core::log_html::Row;
use bb_test_core::output::RunOutput;
use bb_test_core::test_file::{self, Mode, TestFile};
use squirrel_bb::html_log;

#[path = "support/parity.rs"]
mod common;

use common::{Parity, parity_dir};

/// Runs one group's script (bb-test's `Group::source`, as the original's runs build it)
/// in our engine, each probe's own files (the dir beside it, named as it) mounted as the
/// mod `parity_<group>_<name>`, as `capture.py` mounts them; the rows logged, as
/// `log.html` would have them.
fn run_group(mode: &Mode, source: &str, probes: &[&TestFile]) -> Vec<Row> {
	let data = Path::new(harness::STEAM_DATA_DIR);
	let mut archives = harness::data_archives(data).expect("the install's archives");
	archives.extend(probes.iter().filter_map(|p| {
		let files = p.path.with_extension("");
		files.is_dir().then(|| zip_mod(&format!("parity_{}", p.name.replace('/', "_")), &files))
	}));
	// Moves paced over virtual time, as the original's.
	let mut engine = harness::open_mounted(data, archives, |c| c.battle_motion = squirrel_bb::BattleMotion::Timed).expect("open install");
	// As the original: a script error is reported and the game goes on.
	engine.set_script_errors(squirrel_bb::ScriptErrors::GoOn);
	// The rows come through the tap; the terminal stays quiet.
	engine.set_log_handler(|_, _| {});
	// Every row log.html would get (the original's runner reads the same rows).
	let rows = Arc::new(Mutex::new(Vec::new()));
	let sink = rows.clone();
	html_log::set_tap(Some(Box::new(move |class: html_log::Class, tag: &str, text: &[u8]| {
		let row = Row {
			level: class.name().to_string(),
			time: String::new(),
			tag: tag.to_string(),
			text: String::from_utf8_lossy(text).into_owned(),
			stack: false,
		};
		sink.lock().unwrap().push(row);
	})));
	harness::boot_menu(&engine).expect("boot the menu");
	if let Mode::Campaign(seed) = mode {
		harness::prepare_new_campaign(&engine, seed).expect("prepare the campaign");
		// The probe harness starts campaigns with the first player banner.
		engine
			.run_script("::__bootWorldState.m.CampaignSettings.Banner = ::Const.PlayerBanners[0];", "banner")
			.expect("set the banner");
		harness::start_new_campaign(&engine).expect("startNewCampaign");
	}
	// As the probe harness: a probe that observes the game over time (the group's last)
	// sets `BbProbe.DeferDone` and calls `BbProbe.done()` from a scheduled event. The
	// table has both of the harness's names (`::BbTest`, and `::BbProbe` for earlier probes).
	engine
		.run_script(
			"::BbTest <- { DeferDone = false, Done = false, function done() { this.Done = true; } };\n::BbProbe <- ::BbTest;",
			"probe harness",
		)
		.expect("the probe harness");
	// Probes are game-style code: single-precision floats, like the original.
	let vm = engine.vm();
	let closure = vm.compile(source, "parity").expect("the probes compile");
	closure.set_f32_math(vm, true);
	closure.call(vm, ()).expect("each probe catches its own errors");
	let deferred = "(::BbProbe.DeferDone && !::BbProbe.Done) ? 1 : 0";
	let mut frames = 0;
	while tactical_player::eval_i64(&engine, deferred).expect("the probe harness") == Some(1) {
		// The original's runner gives a probe 360 s.
		assert!(frames < 360 * 60, "a deferred probe never called BbProbe.done()");
		harness::run_frame(&engine, 1000.0 / 60.0).expect("a frame");
		frames += 1;
	}
	html_log::set_tap(None);
	std::mem::take(&mut *rows.lock().unwrap())
}

/// A probe's files as the mod archive `name`, as the original mounts a mod's zip.
fn zip_mod(name: &str, files: &Path) -> PathBuf {
	let dir = std::env::temp_dir().join(format!("parity-mods-{}", std::process::id()));
	std::fs::create_dir_all(&dir).unwrap();
	let out = dir.join(format!("{name}.zip"));
	let mut zip = zip::ZipWriter::new(std::fs::File::create(&out).unwrap());
	let mut paths = Vec::new();
	collect_all(files, &mut paths);
	paths.sort();
	for path in paths {
		let inner = path.strip_prefix(files).unwrap().to_string_lossy().replace('\\', "/");
		zip.start_file(inner, zip::write::SimpleFileOptions::default()).unwrap();
		std::io::Write::write_all(&mut zip, &std::fs::read(&path).unwrap()).unwrap();
	}
	zip.finish().unwrap();
	out
}

fn collect_all(dir: &Path, out: &mut Vec<PathBuf>) {
	for entry in std::fs::read_dir(dir).unwrap().flatten() {
		let path = entry.path();
		if path.is_dir() { collect_all(&path, out) } else { out.push(path) }
	}
}

#[test]
fn probes_match_the_original() {
	if !Path::new(harness::STEAM_DATA_DIR).exists() {
		bb_engine::harness::skip(format!("no install at {}", harness::STEAM_DATA_DIR));
		return;
	}
	// The probes, their groups and each group's script are bb-test's (the runner that
	// captures the goldens from the original), so both engines run the same text.
	let probes = test_file::find(&[parity_dir().join("probes")]).expect("the probes");
	let missing = missing_dlc();
	let mut skipped = Vec::new();
	let mut parity = Parity::new();
	for group in group::groups(&probes) {
		if matches!(group.mode, Mode::Campaign(_)) && !missing.is_empty() {
			skipped.extend(group.tests.iter().map(|probe| probe.name.clone()));
			continue;
		}
		let output = RunOutput::read(&run_group(&group.mode, &group.source(), &group.tests), &[]);
		if let Some(dump) = std::env::var_os("PARITY_DUMP") {
			for section in output.sections.iter().filter(|s| !s.name.is_empty()) {
				let path = Path::new(&dump).join(format!("{}.txt", section.name));
				std::fs::create_dir_all(path.parent().unwrap()).unwrap();
				std::fs::write(path, section.lines.join("\n") + "\n").unwrap();
			}
		}
		for probe in &group.tests {
			let section = output.sections.iter().find(|s| s.name == probe.name);
			parity.compare(&probe.name, section.map(|s| s.lines.as_slice()).unwrap_or_default(), probe.compare);
			parity.failures(&probe.name, section.map(|s| s.failures.as_slice()).unwrap_or_default());
		}
	}
	parity.finish();
	if !skipped.is_empty() {
		harness::skip(format!(
			"{} campaign probes: their goldens were captured with every DLC, and this install lacks {}",
			skipped.len(),
			missing.join(", ")
		));
	}
}

/// The DLCs the install lacks, by their init scripts' names.
fn missing_dlc() -> Vec<String> {
	let engine = harness::open_install(Path::new(harness::STEAM_DATA_DIR)).expect("open install");
	squirrel_bb::DLC_SCRIPTS
		.iter()
		.filter(|(_, id)| tactical_player::eval_i64(&engine, &format!("::hasDLC({id}) ? 1 : 0")).expect("hasDLC") != Some(1))
		.map(|(script, _)| script.trim_start_matches("scripts/dlc/").to_string())
		.collect()
}
