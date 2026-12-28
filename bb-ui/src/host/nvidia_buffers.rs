//! The page's buffers on NVIDIA's driver. CEF 154 asks GBM for linear ones, which a CPU
//! could read; NVIDIA's OpenGL can't draw into a linear buffer, so no paint came and the
//! game refused to start. There Chromium gets a buffer in the GPU's own layout, as it asks
//! for itself where nothing reads the pixels (its `BufferUsage::SCANOUT`; CEF from 156 on
//! asks so on every Linux GPU, and won't need this).

use std::ffi::{CStr, c_char, c_void};
use std::mem::transmute;
use std::sync::OnceLock;

use super::libcef_calls::{Call, take_over};

const USE_SCANOUT: u32 = 1 << 0;
const USE_RENDERING: u32 = 1 << 2;
const USE_LINEAR: u32 = 1 << 4;
const MOD_LINEAR: u64 = 0;

type Device = *mut c_void;
type Buffer = *mut c_void;
type Create = unsafe extern "C" fn(Device, u32, u32, u32, u32) -> Buffer;
type CreateWithModifiers = unsafe extern "C" fn(Device, u32, u32, u32, *const u64, u32) -> Buffer;
type Import = unsafe extern "C" fn(Device, u32, *mut c_void, u32) -> Buffer;
type BackendName = unsafe extern "C" fn(Device) -> *const c_char;

static CREATE: OnceLock<Create> = OnceLock::new();
static CREATE_WITH_MODIFIERS: OnceLock<CreateWithModifiers> = OnceLock::new();
static IMPORT: OnceLock<Import> = OnceLock::new();
static BACKEND_NAME: OnceLock<BackendName> = OnceLock::new();

/// Give Chromium buffers it can draw into on NVIDIA's driver.
///
/// # Safety
/// No thread is in CEF yet.
pub(super) unsafe fn drawable() -> Result<(), String> {
	// SAFETY: libgbm's own signatures (gbm.h).
	unsafe {
		let name = libc::dlsym(libc::RTLD_DEFAULT, c"gbm_device_get_backend_name".as_ptr());
		if name.is_null() {
			return Err("libgbm has no gbm_device_get_backend_name".into());
		}
		let _ = BACKEND_NAME.set(transmute::<*mut c_void, BackendName>(name));
		let missing = take_over(&[
			Call {
				name: c"gbm_bo_create",
				ours: create as *const c_void,
				theirs: |f| _ = CREATE.set(transmute::<*const c_void, Create>(f)),
			},
			Call {
				name: c"gbm_bo_create_with_modifiers",
				ours: create_with_modifiers as *const c_void,
				theirs: |f| _ = CREATE_WITH_MODIFIERS.set(transmute::<*const c_void, CreateWithModifiers>(f)),
			},
			Call {
				name: c"gbm_bo_import",
				ours: import as *const c_void,
				theirs: |f| _ = IMPORT.set(transmute::<*const c_void, Import>(f)),
			},
		]);
		if missing.is_empty() { Ok(()) } else { Err(format!("libcef.so doesn't call {missing:?}")) }
	}
}

fn nvidia(device: Device) -> bool {
	// SAFETY: a live device of Chromium's; the name is static.
	unsafe { CStr::from_ptr(BACKEND_NAME.get().expect("set first")(device)) }.to_bytes().starts_with(b"nvidia")
}

/// `flags` without linear, for a buffer to show (one the CPU maps stays linear).
fn drawn(flags: u32) -> u32 {
	if flags & (USE_LINEAR | USE_SCANOUT) == USE_LINEAR | USE_SCANOUT { flags & !USE_LINEAR | USE_RENDERING } else { flags }
}

unsafe extern "C" fn create(device: Device, width: u32, height: u32, format: u32, flags: u32) -> Buffer {
	let flags = if nvidia(device) { drawn(flags) } else { flags };
	unsafe { CREATE.get().expect("set first")(device, width, height, format, flags) }
}

unsafe extern "C" fn create_with_modifiers(
	device: Device,
	width: u32,
	height: u32,
	format: u32,
	modifiers: *const u64,
	count: u32,
) -> Buffer {
	unsafe {
		if count == 1 && *modifiers == MOD_LINEAR && nvidia(device) {
			return CREATE.get().expect("set first")(device, width, height, format, USE_SCANOUT | USE_RENDERING);
		}
		CREATE_WITH_MODIFIERS.get().expect("set first")(device, width, height, format, modifiers, count)
	}
}

/// Chromium imports the first buffer it made back, to check its layout, with the flags it
/// asked for: refused, it would ask for another one forever.
unsafe extern "C" fn import(device: Device, kind: u32, buffer: *mut c_void, flags: u32) -> Buffer {
	let flags = if nvidia(device) { drawn(flags) } else { flags };
	unsafe { IMPORT.get().expect("set first")(device, kind, buffer, flags) }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_a_linear_buffer_to_show_changes() {
		assert_eq!(drawn(USE_LINEAR | USE_SCANOUT), USE_SCANOUT | USE_RENDERING);
		assert_eq!(drawn(USE_LINEAR), USE_LINEAR);
		assert_eq!(drawn(USE_SCANOUT | USE_RENDERING), USE_SCANOUT | USE_RENDERING);
	}
}
