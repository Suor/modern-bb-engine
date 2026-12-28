//! A crash in native code on Linux (a graphics driver or Chromium aborting or reading bad
//! memory) in log.html and in the message box, as a panic is
//! ([`failure::show_panics`](crate::failure::show_panics)): the window vanished without a
//! word otherwise.
//!
//! The crashed process can't be trusted to write or show anything (its heap may be broken
//! or locked), so the signal's handler only starts `bb` anew, by system calls alone, and
//! lets the process die as it would have. The new one ([`tell`]) waits until the game is
//! gone, its window with it, then writes the log's line and shows the box.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use squirrel_bb::html_log::{self, Class, format};

/// The first argument of the `bb` that tells of a crash: then the signal, the crashed
/// process, its thread's name and the log's folder.
const TELL: &CStr = c"--tell-of-crash";

const SIGNALS: [(c_int, &str); 6] = [
	(libc::SIGABRT, "SIGABRT, the program stopped itself"),
	(libc::SIGSEGV, "SIGSEGV, a bad memory access"),
	(libc::SIGBUS, "SIGBUS, a bad memory access"),
	(libc::SIGTRAP, "SIGTRAP, the program stopped itself"),
	(libc::SIGILL, "SIGILL, an illegal instruction"),
	(libc::SIGFPE, "SIGFPE, an arithmetic error"),
];

/// How long the crashed process may take to die (the system writes its memory out).
const DYING: Duration = Duration::from_secs(60);

/// What the handler needs, made ahead: it can't allocate.
struct Prepared {
	pid: libc::pid_t,
	pid_text: CString,
	logs: CString,
}

static PREPARED: OnceLock<Prepared> = OnceLock::new();

/// Tell of the process's crashes from now on (`logs`: the log's folder). Call once, in the
/// game's own process.
pub fn report_crashes(logs: Option<&Path>) {
	let pid = std::process::id();
	let logs = logs.map(|l| l.as_os_str().as_bytes()).unwrap_or_default();
	let prepared = Prepared {
		pid: pid as libc::pid_t,
		pid_text: CString::new(pid.to_string()).expect("digits"),
		logs: CString::new(logs).unwrap_or_default(),
	};
	if PREPARED.set(prepared).is_ok() {
		listen();
	}
}

/// Take the crashes' signals, again after Chromium has started: it gives them back to the
/// system as it does.
pub fn listen() {
	if PREPARED.get().is_none() {
		return;
	}
	for (signal, _) in SIGNALS {
		// SAFETY: `on_crash` makes only async-signal-safe calls; the action is zeroed but
		// for the fields set.
		unsafe {
			let mut action: libc::sigaction = std::mem::zeroed();
			action.sa_sigaction = on_crash as extern "C" fn(c_int) as libc::sighandler_t;
			action.sa_flags = libc::SA_ONSTACK;
			libc::sigemptyset(&mut action.sa_mask);
			libc::sigaction(signal, &action, std::ptr::null_mut());
		}
	}
}

extern "C" fn on_crash(signal: c_int) {
	static TOLD: AtomicBool = AtomicBool::new(false);
	// SAFETY: system calls and thin wrappers of them only, on memory made ahead or on this
	// stack; the new process does nothing but become another program or end.
	unsafe {
		if let Some(prepared) = PREPARED.get()
			&& libc::getpid() == prepared.pid
			&& !crate::failure::crash_shown()
			&& !TOLD.swap(true, Ordering::Relaxed)
		{
			let number = [b'0' + (signal / 10) as u8, b'0' + (signal % 10) as u8, 0];
			let mut thread = [0u8; 17];
			libc::prctl(libc::PR_GET_NAME, thread.as_mut_ptr());
			let arguments: [*const c_char; 7] = [
				c"bb".as_ptr(),
				TELL.as_ptr(),
				number.as_ptr().cast(),
				prepared.pid_text.as_ptr(),
				thread.as_ptr().cast(),
				prepared.logs.as_ptr(),
				std::ptr::null(),
			];
			// Not `fork`: it takes the heap's locks, which the crash may have left held.
			if libc::syscall(libc::SYS_clone, libc::SIGCHLD, 0usize, 0usize, 0usize, 0usize) == 0 {
				let mut none: libc::sigset_t = std::mem::zeroed();
				libc::sigemptyset(&mut none);
				libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
				libc::execve(c"/proc/self/exe".as_ptr(), arguments.as_ptr(), environ.cast());
				libc::_exit(127);
			}
		}
		// Raised again, the signal ends the process once this handler returns.
		libc::signal(signal, libc::SIG_DFL);
		libc::raise(signal);
	}
}

unsafe extern "C" {
	static environ: *const *const c_void;
}

/// If this is the process that tells of a crash: tell, and the code to end with. Call
/// first thing in `main`.
pub fn tell() -> Option<ExitCode> {
	let mut arguments = std::env::args_os().skip(1);
	if arguments.next().is_none_or(|a| a.as_bytes() != TELL.to_bytes()) {
		return None;
	}
	let mut number = || arguments.next()?.to_str()?.parse::<i32>().ok();
	let (signal, pid) = (number()?, number()?);
	let thread = arguments.next().unwrap_or_default();
	let logs = arguments.next().filter(|l| !l.is_empty()).map(PathBuf::from);
	let started = Instant::now();
	// SAFETY: only asks whose child this process is.
	while unsafe { libc::getppid() } == pid && started.elapsed() < DYING {
		std::thread::sleep(Duration::from_millis(50));
	}
	let what = describe(signal, &thread.to_string_lossy());
	eprintln!("bb crashed: {what}");
	if let Some(logs) = &logs {
		let row = format::row(Class::Critical, &html_log::now(), "", format!("A critical error occured: {what}").as_bytes());
		let log = std::fs::OpenOptions::new().append(true).open(logs.join("log.html"));
		if let Err(e) = log.and_then(|mut log| log.write_all(&row)) {
			eprintln!("log: {e}");
		}
	}
	crate::failure::show_crash(&what, logs.as_deref());
	Some(ExitCode::SUCCESS)
}

fn describe(signal: c_int, thread: &str) -> String {
	let what = SIGNALS.iter().find(|(s, _)| *s == signal).map_or("an unknown signal", |(_, what)| what);
	format!(
		"a failure in native code ({what}), on the thread '{thread}'. Start the game again to \
		 go on from your last save. If it happens again, update the graphics driver and restart the computer."
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_crash_names_its_signal_and_thread() {
		let text = describe(libc::SIGABRT, "CrGpuMain");
		let start = "a failure in native code (SIGABRT, the program stopped itself), on the thread 'CrGpuMain'. ";
		assert_eq!(&text[..start.len()], start);
	}
}
