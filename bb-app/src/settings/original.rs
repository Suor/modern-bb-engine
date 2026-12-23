//! The original's `config.cfg`, read as our own keys: what the player set there holds in
//! bb until bb keeps settings of its own. Only read, never written.
//!
//! Its layout (the writer at `0x500be0`, the reader at `0x500e70`), little-endian:
//! ```text
//! u16 version (14, 15), [u8; 57] video mode, u8 hardware sound (15 only),
//! f32 master volume, [f32; 32] the channels', [u8; 2] controls, [u8; 15] gameplay
//! ```

use squirrel_bb::GAMEPLAY_SETTINGS;

use super::file::SettingsText;
use super::{game, video};

/// Where the gameplay settings are in the original's struct, in [`GAMEPLAY_SETTINGS`]' order.
const GAMEPLAY_OFFSETS: [usize; 11] = [0, 1, 2, 4, 5, 6, 7, 8, 9, 10, 11];

/// The settings in the bytes of a `config.cfg`, or `None` if they aren't one.
pub fn parse(bytes: &[u8]) -> Option<SettingsText> {
	let version = u16::from_le_bytes(bytes.get(..2)?.try_into().ok()?);
	if !(14..=15).contains(&version) {
		return None;
	}
	let (mode, rest) = bytes[2..].split_at_checked(57)?;
	let (hardware_sound, rest) = rest.split_at_checked(usize::from(version == 15))?;
	let (volumes, rest) = rest.split_at_checked(33 * 4)?;
	let (controls, gameplay) = rest.split_at_checked(2)?;
	if gameplay.len() < 15 {
		return None;
	}
	let four = |from: &[u8], at: usize| <[u8; 4]>::try_from(&from[at..at + 4]).expect("four bytes");
	let float = |from: &[u8], at: usize| f32::from_le_bytes(four(from, at)).to_string();
	let int = |at: usize| i32::from_le_bytes(four(mode, at)).to_string();
	let flag = |byte: u8| (byte != 0).to_string();

	let mut text = SettingsText::default();
	let mut set = |key: &str, value: String| text.set(key, &value);
	// A fullscreen game's size and rate are the monitor's, which may be another by now.
	if mode[0x34] == 0 {
		set(video::WIDTH, int(0x8));
		set(video::HEIGHT, int(0xc));
	}
	set(video::GAMMA, float(mode, 0x18));
	set(video::BRIGHTNESS, float(mode, 0x1c));
	set(video::UI_SCALE, float(mode, 0x2c));
	set(video::SCENE_SCALE, float(mode, 0x30));
	set(video::FULLSCREEN, flag(mode[0x34]));
	set(video::BORDERLESS, flag(mode[0x35]));
	set(video::VSYNC, flag(mode[0x36]));
	set(video::DEPTH_OF_FIELD, flag(mode[0x38]));
	if let [on] = hardware_sound {
		set(game::HARDWARE_SOUND, flag(*on));
	}
	set(&game::volume_key("master"), float(volumes, 0));
	// The original keeps the music's halved.
	set(&game::volume_key("music"), (2.0 * f32::from_le_bytes(four(volumes, 4))).to_string());
	set(&game::volume_key("effects"), float(volumes, 8));
	set(&game::volume_key("ambience"), float(volumes, 12));
	set(game::HARDWARE_CURSOR, flag(controls[0]));
	set(game::DRAG_SCROLLING, flag(controls[1]));
	for (name, at) in GAMEPLAY_SETTINGS.iter().zip(GAMEPLAY_OFFSETS) {
		set(&game::gameplay_key(name), flag(gameplay[at]));
	}
	Some(text)
}

#[cfg(test)]
pub(super) mod tests {
	use squirrel_bb::{GameSettings, VideoMode};

	use super::*;

	/// A file the original wrote: fullscreen at 1920×1080, both scales 1.3.
	pub fn config() -> Vec<u8> {
		let mut bytes = vec![15, 0];
		bytes.extend([0; 8]);
		for v in [1920u32, 1080, 32, 0] {
			bytes.extend(v.to_le_bytes());
		}
		for v in [1.0f32, 1.0] {
			bytes.extend(v.to_le_bytes());
		}
		for v in [60u32, 0, 0] {
			bytes.extend(v.to_le_bytes());
		}
		for v in [1.3f32, 1.3] {
			bytes.extend(v.to_le_bytes());
		}
		bytes.extend([1, 0, 1, 0, 0, 1]);
		for v in [0.87f32, 0.14, 0.7, 0.43].into_iter().chain([1.0; 29]) {
			bytes.extend(v.to_le_bytes());
		}
		bytes.extend([0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]);
		bytes
	}

	#[test]
	fn a_config_of_the_originals_is_read() {
		let bytes = config();
		assert_eq!(bytes.len(), 209);
		let text = parse(&bytes).expect("a config");
		let start = VideoMode::first_start(1920, 1200, 32);
		let mode = VideoMode { ui_scale: 1.3, scene_scale: 1.3, ..start };
		assert_eq!(video::read(&text, start), mode, "the monitor's size, as fullscreen");
		let mut game = GameSettings::FRESH_INSTALL;
		game.volumes = [0.87, 0.28, 0.7, 0.43];
		for (name, on) in [("AlwaysFocusCamera", true), ("AdjustCameraLevel", false), ("AutoLoot", true), ("RestoreEquipment", true)] {
			game.set_gameplay(name, on);
		}
		assert_eq!(super::game::read(&text, GameSettings::FRESH_INSTALL), game);
	}

	#[test]
	fn a_windows_size_is_kept() {
		let mut bytes = config();
		bytes[2 + 0x34] = 0;
		let mode = video::read(&parse(&bytes).expect("a config"), VideoMode::first_start(1920, 1200, 32));
		assert_eq!((mode.width, mode.height, mode.fullscreen), (1920, 1080, false));
	}

	#[test]
	fn a_version_14_has_no_hardware_sound() {
		let mut bytes = config();
		bytes[0] = 14;
		bytes.remove(59);
		assert_eq!(parse(&bytes).expect("a config").get("audio.master_volume"), Some("0.87"));
	}

	#[test]
	fn other_bytes_are_none() {
		let bytes = config();
		assert!(parse(&bytes[..208]).is_none(), "cut short");
		assert!(parse(&[13, 0]).is_none() && parse(&[]).is_none());
	}
}
