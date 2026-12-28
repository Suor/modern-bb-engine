//! Which EGL library Chromium draws the page with, on a Linux machine with an NVIDIA GPU
//! beside another (most gaming laptops): the one of the GPU Chromium allocates the page's
//! buffers on. That is the other GPU on Wayland (Chromium takes NVIDIA's only where there
//! is no other) and the X server's on X11, while libglvnd may give it the other library,
//! which can't draw into them: no paint came and the game refused to start, or it crashed
//! once the driver ran out of memory for them. The game itself is drawn on the NVIDIA one
//! all the same, through Vulkan.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::dri3::{self, ConnectionExt};

/// libglvnd's: the vendor files to use, or the folders to look for them in.
const FILES: &str = "__EGL_VENDOR_LIBRARY_FILENAMES";
const DIRS: &str = "__EGL_VENDOR_LIBRARY_DIRS";
/// Where libglvnd looks by default, in its order.
const VENDOR_DIRS: [&str; 2] = ["/etc/glvnd/egl_vendor.d", "/usr/share/glvnd/egl_vendor.d"];

/// Leave Chromium only the EGL of the GPU it allocates on, NVIDIA's or the other's, unless
/// the player's own environment chooses.
///
/// # Safety
/// No other thread runs yet (the environment is changed).
pub unsafe fn choose() {
	let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
	if set(FILES) || set(DIRS) {
		return;
	}
	if !nvidia_beside_another(&render_drivers(Path::new("/sys/class/drm"))) {
		return;
	}
	// An X server that names no GPU is an older NVIDIA driver's: Chromium is given its GPU.
	let on_nvidia = !set("WAYLAND_DISPLAY") && x_server_driver().is_none_or(|driver| driver == "nvidia");
	if let Some(files) = vendors(&VENDOR_DIRS.map(Path::new), on_nvidia) {
		unsafe { std::env::set_var(FILES, files) };
	}
}

/// The kernel drivers of the GPUs' render nodes.
fn render_drivers(drm: &Path) -> Vec<OsString> {
	let nodes = std::fs::read_dir(drm).into_iter().flatten().flatten();
	nodes
		.filter(|node| node.file_name().to_string_lossy().starts_with("renderD"))
		.filter_map(|node| Some(std::fs::read_link(node.path().join("device/driver")).ok()?.file_name()?.to_owned()))
		.collect()
}

/// The kernel driver of the GPU the X server gives its clients (DRI3), Chromium among them.
fn x_server_driver() -> Option<OsString> {
	let (x, screen) = x11rb::connect(None).ok()?;
	x.extension_information(dri3::X11_EXTENSION_NAME).ok()??;
	let root = x.setup().roots.get(screen)?.root;
	let gpu = File::from(x.dri3_open(root, 0).ok()?.reply().ok()?.device_fd);
	let device = gpu.metadata().ok()?.rdev();
	let driver = format!("/sys/dev/char/{}:{}/device/driver", libc::major(device), libc::minor(device));
	Some(std::fs::read_link(driver).ok()?.file_name()?.to_owned())
}

fn nvidia_beside_another(drivers: &[OsString]) -> bool {
	let nvidia = drivers.iter().filter(|d| *d == "nvidia").count();
	nvidia > 0 && nvidia < drivers.len()
}

/// The vendor files in `dirs`, NVIDIA's or all the others, as [`FILES`] takes them; `None`
/// without any.
fn vendors(dirs: &[&Path], nvidia: bool) -> Option<OsString> {
	let mut files: Vec<PathBuf> = Vec::new();
	for dir in dirs {
		let mut here: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
		here.retain(|f| {
			f.extension() == Some(OsStr::new("json")) && std::fs::read_to_string(f).is_ok_and(|text| text.contains("nvidia") == nvidia)
		});
		here.sort();
		files.extend(here);
	}
	if files.is_empty() { None } else { std::env::join_paths(files).ok() }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_an_nvidia_gpu_beside_another_counts() {
		let beside = |drivers: &[&str]| nvidia_beside_another(&drivers.iter().map(OsString::from).collect::<Vec<_>>());
		assert!(beside(&["i915", "nvidia"]));
		assert!(beside(&["nvidia", "amdgpu"]));
		assert!(!beside(&["nvidia"]));
		assert!(!beside(&["nvidia", "nvidia"]));
		assert!(!beside(&["i915", "nouveau"]));
		assert!(!beside(&[]));
	}

	#[test]
	fn the_vendors_of_one_side_are_kept_in_libglvnds_order() {
		let dir = std::env::temp_dir().join(format!("bb-egl-vendor-{}", std::process::id()));
		let (etc, usr) = (dir.join("etc"), dir.join("usr"));
		for (file, library) in [
			(usr.join("10_nvidia.json"), "libEGL_nvidia.so.0"),
			(usr.join("50_mesa.json"), "libEGL_mesa.so.0"),
			(etc.join("60_other.json"), "libEGL_other.so.0"),
		] {
			std::fs::create_dir_all(file.parent().unwrap()).unwrap();
			std::fs::write(file, format!("{{\"ICD\": {{\"library_path\": \"{library}\"}}}}")).unwrap();
		}
		let others = vendors(&[&etc, &usr], false);
		let nvidias = vendors(&[&etc, &usr], true);
		let none = vendors(&[&dir.join("absent")], false);
		std::fs::remove_dir_all(&dir).unwrap();
		assert_eq!(nvidias, Some(usr.join("10_nvidia.json").into_os_string()));
		assert_eq!(others, Some(std::env::join_paths([etc.join("60_other.json"), usr.join("50_mesa.json")]).unwrap()));
		assert_eq!(none, None);
	}
}
