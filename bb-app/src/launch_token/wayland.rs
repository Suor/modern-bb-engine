//! `xdg_activation_v1` on winit's own connection, as the icon's protocol is spoken
//! (`icon::wayland`).

use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, delegate_noop};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use winit::window::Window;

struct State;

/// Activate `window` by `token`; `None` if it isn't a Wayland window or the compositor
/// takes no tokens.
pub(super) fn activate(token: String, window: &Window, event_loop: &ActiveEventLoop) -> Option<()> {
	let RawDisplayHandle::Wayland(display) = event_loop.display_handle().ok()?.as_raw() else { return None };
	let RawWindowHandle::Wayland(handle) = window.window_handle().ok()?.as_raw() else { return None };
	// SAFETY: winit's `wl_display`, connected while its event loop runs, longer than this call.
	let connection = Connection::from_backend(unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) });
	let (globals, queue) = registry_queue_init::<State>(&connection).ok()?;
	let activation: XdgActivationV1 = globals.bind(&queue.handle(), 1..=1, ()).ok()?;
	// SAFETY: the live window's `wl_surface`, on the same display; its class is checked.
	let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()) }.ok()?;
	activation.activate(token, &WlSurface::from_id(&connection, id).ok()?);
	activation.destroy();
	connection.flush().ok()
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
	fn event(_: &mut State, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<State>) {}
}

delegate_noop!(State: XdgActivationV1);
