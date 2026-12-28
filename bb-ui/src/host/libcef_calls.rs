//! Calls of `libcef.so`'s into other libraries, taken over by functions of ours: only
//! its own calls, the same function called by the rest of the process (the GPU drivers)
//! stays as it is. Its import slots (`.got.plt`) are rewritten, all bound as it was loaded
//! (it's linked with `BIND_NOW`).

use std::ffi::{CStr, c_char, c_int, c_void};

const PT_DYNAMIC: u32 = 2;
const DT_PLTRELSZ: i64 = 2;
const DT_STRTAB: i64 = 5;
const DT_SYMTAB: i64 = 6;
const DT_JMPREL: i64 = 23;

#[repr(C)]
struct Dyn {
	tag: i64,
	value: u64,
}

#[repr(C)]
struct Rela {
	offset: u64,
	info: u64,
	addend: i64,
}

#[repr(C)]
struct Sym {
	name: u32,
	info: u8,
	other: u8,
	section: u16,
	value: u64,
	size: u64,
}

/// A function `libcef.so` imports and what it's to call instead.
pub(super) struct Call {
	pub name: &'static CStr,
	pub ours: *const c_void,
	/// Told the library's own function, before ours can be called.
	pub theirs: fn(*const c_void),
}

/// Take `calls` over; the names of those `libcef.so` doesn't import.
///
/// # Safety
/// `ours` have the signatures of the functions named, and no thread is in CEF yet.
pub(super) unsafe fn take_over(calls: &[Call]) -> Vec<&'static CStr> {
	let mut search = Search { calls, taken: vec![false; calls.len()] };
	unsafe { libc::dl_iterate_phdr(Some(visit), (&raw mut search).cast()) };
	calls.iter().zip(&search.taken).filter(|(_, taken)| !**taken).map(|(call, _)| call.name).collect()
}

struct Search<'a> {
	calls: &'a [Call],
	taken: Vec<bool>,
}

unsafe extern "C" fn visit(info: *mut libc::dl_phdr_info, _size: usize, search: *mut c_void) -> c_int {
	unsafe {
		let info = &*info;
		if info.dlpi_name.is_null() || !CStr::from_ptr(info.dlpi_name).to_bytes().ends_with(b"/libcef.so") {
			return 0;
		}
		let headers = std::slice::from_raw_parts(info.dlpi_phdr, info.dlpi_phnum.into());
		if let Some(dynamic) = headers.iter().find(|h| h.p_type == PT_DYNAMIC) {
			rewrite(info.dlpi_addr, (info.dlpi_addr + dynamic.p_vaddr) as *const Dyn, &mut *search.cast::<Search>());
		}
	}
	1
}

/// # Safety
/// `dynamic` is the dynamic section of the library loaded at `base`.
unsafe fn rewrite(base: u64, dynamic: *const Dyn, search: &mut Search) {
	let entry = |tag| unsafe {
		(0..).map(|i| &*dynamic.add(i)).take_while(|d| d.tag != 0).find(|d| d.tag == tag).map(|d| d.value)
	};
	let (Some(names), Some(symbols), Some(slots), Some(bytes)) =
		(entry(DT_STRTAB), entry(DT_SYMTAB), entry(DT_JMPREL), entry(DT_PLTRELSZ))
	else {
		return;
	};
	let slots = unsafe { std::slice::from_raw_parts(slots as *const Rela, bytes as usize / size_of::<Rela>()) };
	for slot in slots {
		let name = unsafe {
			let symbol = &*(symbols as *const Sym).add((slot.info >> 32) as usize);
			CStr::from_ptr((names + u64::from(symbol.name)) as *const c_char)
		};
		if let Some(i) = search.calls.iter().position(|call| call.name == name) {
			search.taken[i] = unsafe { redirect((base + slot.offset) as *mut *const c_void, &search.calls[i]) };
		}
	}
}

/// # Safety
/// `slot` is the import slot of the function `call` names.
unsafe fn redirect(slot: *mut *const c_void, call: &Call) -> bool {
	unsafe {
		// Read-only once the library was loaded (RELRO).
		let page = libc::sysconf(libc::_SC_PAGESIZE) as usize;
		let start = (slot as usize & !(page - 1)) as *mut c_void;
		if libc::mprotect(start, page, libc::PROT_READ | libc::PROT_WRITE) != 0 {
			return false;
		}
		(call.theirs)(*slot);
		*slot = call.ours;
		libc::mprotect(start, page, libc::PROT_READ);
	}
	true
}
