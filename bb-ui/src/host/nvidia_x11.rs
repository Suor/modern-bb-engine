//! The GPU for the page's buffers on an X server that names none: NVIDIA's X driver has
//! DRI3 since 595 only, older ones (580 is the last for the GTX 900 and 1000 series) don't.
//! Chromium on X11 takes the GPU from DRI3 or allocates no buffers at all, so no paint
//! came. Its two DRI3 requests are answered here then, with the NVIDIA GPU's render node.

use std::ffi::{c_int, c_uint, c_void};
use std::fs::File;
use std::mem::transmute;
use std::os::fd::IntoRawFd;
use std::sync::{Mutex, OnceLock};

use super::libcef_calls::{Call, take_over};

const QUERY_EXTENSION: u8 = 98;
const GET_INPUT_FOCUS: u8 = 43;
/// The major opcode Chromium is told DRI3 has: X servers give theirs out from 128 up.
const OUR_DRI3: u8 = 255;
const DRI3_QUERY_VERSION: u8 = 0;
const DRI3_OPEN: u8 = 1;
const REPLY_FDS: c_int = 1 << 2;
/// Every reply without data.
const REPLY_SIZE: usize = 32;

type Connection = *mut c_void;

#[repr(C)]
struct Protocol {
	count: usize,
	extension: *mut c_void,
	opcode: u8,
	is_void: u8,
}

type SendRequest = unsafe extern "C" fn(Connection, c_int, *mut libc::iovec, *const Protocol) -> c_uint;
type PollForReply = unsafe extern "C" fn(Connection, c_uint, *mut *mut u8, *mut *mut c_void) -> c_int;
type WaitForReply = unsafe extern "C" fn(Connection, c_uint, *mut *mut c_void) -> *mut u8;

static SEND_REQUEST: OnceLock<SendRequest> = OnceLock::new();
static POLL_FOR_REPLY: OnceLock<PollForReply> = OnceLock::new();
static WAIT_FOR_REPLY: OnceLock<WaitForReply> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
	IsThereDri3,
	Version,
	Open,
}

/// The requests whose replies are ours to change: the connection, the sequence number.
static ASKED: Mutex<Vec<(usize, c_uint, Asked)>> = Mutex::new(Vec::new());

/// Answer Chromium's DRI3 requests on an X server without it, where there is an NVIDIA GPU.
///
/// # Safety
/// No thread is in CEF yet.
pub(super) unsafe fn answer_dri3() -> Result<(), String> {
	if nvidia_node().is_none() {
		return Ok(());
	}
	// SAFETY: libxcb's own signatures (xcb.h, xcbext.h).
	let missing = unsafe {
		take_over(&[
			Call {
				name: c"xcb_send_request",
				ours: send_request as *const c_void,
				theirs: |f| _ = SEND_REQUEST.set(transmute::<*const c_void, SendRequest>(f)),
			},
			Call {
				name: c"xcb_poll_for_reply",
				ours: poll_for_reply as *const c_void,
				theirs: |f| _ = POLL_FOR_REPLY.set(transmute::<*const c_void, PollForReply>(f)),
			},
			Call {
				name: c"xcb_wait_for_reply",
				ours: wait_for_reply as *const c_void,
				theirs: |f| _ = WAIT_FOR_REPLY.set(transmute::<*const c_void, WaitForReply>(f)),
			},
		])
	};
	if missing.is_empty() { Ok(()) } else { Err(format!("libcef.so doesn't call {missing:?}")) }
}

/// The first NVIDIA GPU's render node.
fn nvidia_node() -> Option<String> {
	let nodes = std::fs::read_dir("/sys/class/drm").ok()?.flatten();
	nodes
		.filter(|node| node.file_name().to_string_lossy().starts_with("renderD"))
		.filter(|node| std::fs::read_link(node.path().join("device/driver")).is_ok_and(|d| d.ends_with("nvidia")))
		.map(|node| format!("/dev/dri/{}", node.file_name().to_string_lossy()))
		.min()
}

/// What the request starting with `bytes` asks, if its reply is ours to change.
fn asked(bytes: &[u8]) -> Option<Asked> {
	match *bytes {
		[QUERY_EXTENSION, _, _, _, 4, 0, _, _, b'D', b'R', b'I', b'3', ..] => Some(Asked::IsThereDri3),
		[OUR_DRI3, DRI3_QUERY_VERSION, ..] => Some(Asked::Version),
		[OUR_DRI3, DRI3_OPEN, ..] => Some(Asked::Open),
		_ => None,
	}
}

unsafe extern "C" fn send_request(x: Connection, flags: c_int, parts: *mut libc::iovec, protocol: *const Protocol) -> c_uint {
	let send = SEND_REQUEST.get().expect("set first");
	unsafe {
		let mut start = Vec::with_capacity(12);
		for part in std::slice::from_raw_parts(parts, (*protocol).count) {
			let bytes = std::slice::from_raw_parts(part.iov_base.cast::<u8>(), part.iov_len);
			start.extend(bytes.iter().take(12 - start.len()));
		}
		let Some(asked) = asked(&start) else { return send(x, flags, parts, protocol) };
		// Held until it's noted: another thread may read the reply at once.
		let mut noted = ASKED.lock().unwrap_or_else(|e| e.into_inner());
		let sequence = if asked == Asked::IsThereDri3 {
			send(x, flags, parts, protocol)
		} else {
			// A request every server answers takes the place of the one it doesn't know.
			let mut request = [GET_INPUT_FOCUS, 0, 1, 0];
			// xcb uses two parts before the first for itself.
			let mut parts = [libc::iovec { iov_base: std::ptr::null_mut(), iov_len: 0 }; 3];
			parts[2] = libc::iovec { iov_base: request.as_mut_ptr().cast(), iov_len: request.len() };
			let protocol = Protocol { count: 1, extension: std::ptr::null_mut(), opcode: 0, is_void: 0 };
			send(x, flags & !REPLY_FDS, parts.as_mut_ptr().add(2), &protocol)
		};
		noted.push((x as usize, sequence, asked));
		sequence
	}
}

unsafe extern "C" fn poll_for_reply(x: Connection, sequence: c_uint, reply: *mut *mut u8, error: *mut *mut c_void) -> c_int {
	unsafe {
		let come = POLL_FOR_REPLY.get().expect("set first")(x, sequence, reply, error);
		if come != 0 && !reply.is_null() {
			*reply = answered(x, sequence, *reply);
		}
		come
	}
}

unsafe extern "C" fn wait_for_reply(x: Connection, sequence: c_uint, error: *mut *mut c_void) -> *mut u8 {
	unsafe { answered(x, sequence, WAIT_FOR_REPLY.get().expect("set first")(x, sequence, error)) }
}

/// The server's `reply` with our answer in it, if that request is one of ours.
unsafe fn answered(x: Connection, sequence: c_uint, reply: *mut u8) -> *mut u8 {
	let asked = {
		let mut noted = ASKED.lock().unwrap_or_else(|e| e.into_inner());
		let Some(i) = noted.iter().position(|n| (n.0, n.1) == (x as usize, sequence)) else { return reply };
		noted.swap_remove(i).2
	};
	if reply.is_null() {
		return reply;
	}
	let gpu = if asked == Asked::Open { nvidia_node().and_then(|node| File::options().read(true).write(true).open(node).ok()) } else { None };
	unsafe {
		// The fd goes after the reply, as xcb puts it.
		let reply = libc::realloc(reply.cast(), REPLY_SIZE + size_of::<c_int>()).cast::<u8>();
		answer(&mut *reply.cast::<[u8; REPLY_SIZE]>(), asked);
		reply.add(REPLY_SIZE).cast::<c_int>().write(gpu.map_or(-1, IntoRawFd::into_raw_fd));
		reply
	}
}

fn answer(reply: &mut [u8; REPLY_SIZE], asked: Asked) {
	match asked {
		Asked::IsThereDri3 if reply[8] == 0 => (reply[8], reply[9]) = (1, OUR_DRI3),
		Asked::IsThereDri3 => {}
		// 1.0: only what is asked here.
		Asked::Version => {
			reply[8..12].copy_from_slice(&1u32.to_ne_bytes());
			reply[12..16].copy_from_slice(&0u32.to_ne_bytes());
		}
		// How many fds.
		Asked::Open => reply[1] = 1,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_dri3s_requests_are_answered() {
		assert_eq!(asked(b"\x62\0\x03\0\x04\0\0\0DRI3"), Some(Asked::IsThereDri3));
		assert_eq!(asked(b"\x62\0\x03\0\x04\0\0\0DRI2"), None);
		assert_eq!(asked(&[OUR_DRI3, 0, 3, 0]), Some(Asked::Version));
		assert_eq!(asked(&[OUR_DRI3, 1, 3, 0]), Some(Asked::Open));
		assert_eq!(asked(&[GET_INPUT_FOCUS, 0, 1, 0]), None);
	}

	#[test]
	fn a_server_with_dri3_keeps_its_own() {
		let (mut without, mut with) = ([0; REPLY_SIZE], [0; REPLY_SIZE]);
		(with[8], with[9]) = (1, 149);
		answer(&mut without, Asked::IsThereDri3);
		answer(&mut with, Asked::IsThereDri3);
		assert_eq!((without[8], without[9]), (1, OUR_DRI3));
		assert_eq!((with[8], with[9]), (1, 149));
	}
}
