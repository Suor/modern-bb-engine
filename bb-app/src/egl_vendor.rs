//! Which EGL library Chromium draws the page with, on a Linux machine with an NVIDIA GPU
//! beside another (most gaming laptops). Chromium allocates the page's buffers on the
//! other GPU (it takes NVIDIA's only where there is no other), but libglvnd gives
//! it NVIDIA's EGL on Wayland, which can't draw into them: no paint came, and the game
//! refused to start. The page is drawn with the other GPU's EGL then; the game itself is
//! drawn on the NVIDIA one all the same, through Vulkan.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// libglvnd's: the vendor files to use, or the folders to look for them in.
const FILES: &str = "__EGL_VENDOR_LIBRARY_FILENAMES";
const DIRS: &str = "__EGL_VENDOR_LIBRARY_DIRS";
/// Where libglvnd looks by default, in its order.
const VENDOR_DIRS: [&str; 2] = ["/etc/glvnd/egl_vendor.d", "/usr/share/glvnd/egl_vendor.d"];

/// Leave NVIDIA's EGL out where Chromium won't use its GPU, unless the player's own
/// environment chooses. On X11 libglvnd picks the X server's vendor by itself.
///
/// # Safety
/// No other thread runs yet (the environment is changed).
pub unsafe fn choose() {
	let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
	if !set("WAYLAND_DISPLAY") || set(FILES) || set(DIRS) {
		return;
	}
	if !nvidia_beside_another(&render_drivers(Path::new("/sys/class/drm"))) {
		return;
	}
	if let Some(files) = other_vendors(&VENDOR_DIRS.map(Path::new)) {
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

fn nvidia_beside_another(drivers: &[OsString]) -> bool {
	let nvidia = drivers.iter().filter(|d| *d == "nvidia").count();
	nvidia > 0 && nvidia < drivers.len()
}

/// The vendor files in `dirs` but NVIDIA's, as [`FILES`] takes them; `None` without any.
fn other_vendors(dirs: &[&Path]) -> Option<OsString> {
	let mut files: Vec<PathBuf> = Vec::new();
	for dir in dirs {
		let mut here: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
		here.retain(|f| {
			f.extension() == Some(OsStr::new("json")) && std::fs::read_to_string(f).is_ok_and(|text| !text.contains("nvidia"))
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
	fn every_vendor_but_nvidias_is_kept_in_libglvnds_order() {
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
		let kept = other_vendors(&[&etc, &usr]);
		let none = other_vendors(&[&dir.join("absent")]);
		std::fs::remove_dir_all(&dir).unwrap();
		assert_eq!(kept, Some(std::env::join_paths([etc.join("60_other.json"), usr.join("50_mesa.json")]).unwrap()));
		assert_eq!(none, None);
	}
}
