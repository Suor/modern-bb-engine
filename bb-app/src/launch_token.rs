//! The launcher's token (`XDG_ACTIVATION_TOKEN`), handed to the Wayland compositor with
//! the window's first frame: that ends its launch feedback (KDE's icon bouncing by the
//! mouse, up to 5 s otherwise) and gives the window the focus. winit hands it over as the
//! window is created, seconds before there is anything to see.

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod wayland;

use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

const VAR: &str = "XDG_ACTIVATION_TOKEN";

pub struct LaunchToken(String);

impl LaunchToken {
	/// The token bb was launched with, taken out of the environment: it's good for one
	/// window, not for the programs bb starts.
	///
	/// # Safety
	/// No other thread runs yet (the environment is changed).
	pub unsafe fn take() -> Option<LaunchToken> {
		let token = std::env::var(VAR).ok().filter(|t| !t.is_empty())?;
		unsafe { std::env::remove_var(VAR) };
		Some(LaunchToken(token))
	}

	/// `window`'s first frame is presented.
	pub fn window_shown(self, window: &Window, event_loop: &ActiveEventLoop) {
		#[cfg(any(target_os = "linux", target_os = "freebsd"))]
		wayland::activate(self.0, window, event_loop);
		#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
		let _ = (self.0, window, event_loop);
	}
}
