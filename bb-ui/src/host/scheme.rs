//! The `coui://` scheme handler, on CEF's IO thread.
//!
//! - Files: served from [`UiFiles`] without involving the game thread. `coui` is
//!   registered as a standard (hierarchical, so relative URLs resolve), secure, CORS-
//!   and fetch-enabled scheme. Each first path segment is its own origin (`coui://ui`
//!   loads fonts from `coui://gfx`), so every response allows any origin, as the
//!   original's single file system did. A missing file is a network error, as in the
//!   original.
//! - The bridge isn't here: the page's blocking calls into the game travel on a socket
//!   of their own ([`bridge_wire`](super::bridge_wire)), not as requests.
//! - Procedural images (`coui://procedural/tacticalentity(...)`, `worldentity(...)`):
//!   the engine composes portraits from entity sprites. Each becomes an
//!   [`Event::Procedural`] for the game thread, which answers with a PNG (the
//!   original's fallback image where `tacticalentity` finds nothing to draw), or
//!   fails the load as a missing file fails (a handler the original doesn't have, a
//!   `worldentity` id that names no world entity). Unanswered, a transparent
//!   placeholder.
//! - A PNG asked for with `?bb-upside-down` comes upside down ([`upside_down`]): the
//!   picture of a background Coherent tiles (`tiles.js`).
//! - A `Range` gets its part of a file (206), e.g. the tail of a growing log.
//! - Fonts on macOS come as their [`whole_pixel`] variants: glyphs advance by whole
//!   pixels there, as in Coherent.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use cef::*;

use super::client::{Event, Shared};
use super::responder::{Body, Responder, blank};
use crate::coui::{UiFiles, mime_type, url_to_path};
use crate::{upside_down, whole_pixel};

/// Where procedural images live.
const PROCEDURAL_PREFIX: &str = "procedural/";

/// The scheme's registration flags.
pub(super) fn scheme_options() -> i32 {
	[
		SchemeOptions::STANDARD,
		SchemeOptions::SECURE,
		SchemeOptions::CORS_ENABLED,
		SchemeOptions::FETCH_ENABLED,
	]
	.iter()
	.map(|o| o.get_raw() as i32)
	.fold(0, |all, o| all | o)
}

/// The first and the last byte a `Range` header (`bytes=N-` or `bytes=N-M`) asks for of
/// a file of `len` bytes.
fn byte_range(header: &str, len: usize) -> Option<(usize, usize)> {
	let (from, to) = header.strip_prefix("bytes=")?.split_once('-')?;
	let from = from.parse().ok()?;
	let to = if to.is_empty() { usize::MAX } else { to.parse().ok()? }.min(len.checked_sub(1)?);
	(from <= to).then_some((from, to))
}

wrap_resource_handler! {
	struct CouiResource {
		files: Arc<UiFiles>,
		shared: Arc<Shared>,
		body: Arc<Mutex<Option<Body>>>,
	}

	impl ResourceHandler {
		fn open(
			&self,
			request: Option<&mut Request>,
			handle_request: Option<&mut ::std::os::raw::c_int>,
			callback: Option<&mut Callback>,
		) -> ::std::os::raw::c_int {
			let Some(request) = request else { return 0 };
			let url = CefString::from(&request.url()).to_string();
			let path = url_to_path(&url).unwrap_or_default();

			if let (Some(rest), Some(callback)) = (path.strip_prefix(PROCEDURAL_PREFIX), callback) {
				let (slot, callback, shared) = (self.body.clone(), callback.clone(), self.shared.clone());
				let responder = Responder::new(blank, move |body| match body {
					Some(body) => {
						*slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(body);
						callback.cont();
					}
					// A failed load, as for a missing file.
					None => {
						shared.loads_finished.fetch_add(1, Ordering::Relaxed);
						callback.cancel();
					}
				});
				self.shared.send(Event::Procedural { path: rest.to_string(), responder });
				// Answered later, by the game thread.
				if let Some(handle) = handle_request {
					*handle = 0;
				}
				return 1;
			}

			if let Some(handle) = handle_request {
				*handle = 1;
			}
			let body = self.files.read(&path).map(|data| {
				let mime = mime_type(&path);
				// A tiled background's picture, which Coherent draws upside down.
				let mut data = if mime == "image/png" && upside_down::asked_for(&url) {
					upside_down::upside_down(&data).unwrap_or(data)
				} else if whole_pixel::WANTED && mime.starts_with("font/") {
					// Glyphs advance by whole pixels, as Coherent's do (macOS).
					whole_pixel::variant(&data).unwrap_or(data)
				} else {
					data
				};
				let range = CefString::from(&request.header_by_name(Some(&"Range".into()))).to_string();
				let len = data.len();
				let range = byte_range(&range, len).map(|(from, to)| {
					data.truncate(to + 1);
					format!("bytes {from}-{to}/{len}")
				});
				Body { range, ..Body::new(mime, data) }
			});
			match body {
				Some(body) => {
					if body.mime.starts_with("image/") {
						self.shared.images_served.fetch_add(1, Ordering::Relaxed);
					}
					*self.body.lock().unwrap_or_else(|e| e.into_inner()) = Some(body);
					1
				}
				// A failed load (the original's "Unable to open file").
				None => {
					self.shared.loads_finished.fetch_add(1, Ordering::Relaxed);
					0
				}
			}
		}

		fn response_headers(
			&self,
			response: Option<&mut Response>,
			response_length: Option<&mut i64>,
			_redirect_url: Option<&mut CefString>,
		) {
			let body = self.body.lock().unwrap_or_else(|e| e.into_inner());
			let Some(body) = body.as_ref() else { return };
			if let Some(response) = response {
				response.set_status(200);
				response.set_status_text(Some(&"OK".into()));
				response.set_mime_type(Some(&body.mime.into()));
				response.set_header_by_name(
					Some(&"Access-Control-Allow-Origin".into()),
					Some(&"*".into()),
					1,
				);
				if let Some(range) = &body.range {
					response.set_status(206);
					response.set_status_text(Some(&"Partial Content".into()));
					response.set_header_by_name(Some(&"Content-Range".into()), Some(&range.as_str().into()), 1);
					response.set_header_by_name(
						Some(&"Access-Control-Expose-Headers".into()),
						Some(&"Content-Range".into()),
						1,
					);
				}
			}
			if let Some(length) = response_length {
				*length = body.data.len() as i64;
			}
		}

		/// CEF takes the bytes before a `Range` off through this.
		fn skip(
			&self,
			bytes_to_skip: i64,
			bytes_skipped: Option<&mut i64>,
			_callback: Option<&mut ResourceSkipCallback>,
		) -> ::std::os::raw::c_int {
			let mut body = self.body.lock().unwrap_or_else(|e| e.into_inner());
			let Some(body) = body.as_mut() else { return 0 };
			let n = (body.data.len() - body.offset).min(bytes_to_skip.max(0) as usize);
			body.offset += n;
			if let Some(skipped) = bytes_skipped {
				*skipped = n as i64;
			}
			1
		}

		fn read(
			&self,
			data_out: *mut u8,
			bytes_to_read: ::std::os::raw::c_int,
			bytes_read: Option<&mut ::std::os::raw::c_int>,
			_callback: Option<&mut ResourceReadCallback>,
		) -> ::std::os::raw::c_int {
			let mut body = self.body.lock().unwrap_or_else(|e| e.into_inner());
			let Some(body) = body.as_mut() else { return 0 };
			let n = (body.data.len() - body.offset).min(bytes_to_read.max(0) as usize);
			if n > 0 && !data_out.is_null() {
				// SAFETY: CEF hands us a writable buffer of `bytes_to_read` bytes.
				unsafe { std::ptr::copy_nonoverlapping(body.data[body.offset..].as_ptr(), data_out, n) };
				body.offset += n;
			}
			if let Some(read) = bytes_read {
				*read = n as i32;
			}
			// 0 with 0 bytes read means the response is complete.
			if n == 0 {
				self.shared.loads_finished.fetch_add(1, Ordering::Relaxed);
			}
			(n > 0) as i32
		}

		fn cancel(&self) {}
	}
}

wrap_scheme_handler_factory! {
	pub(super) struct CouiFactory {
		files: Arc<UiFiles>,
		shared: Arc<Shared>,
	}

	impl SchemeHandlerFactory {
		fn create(
			&self,
			_browser: Option<&mut Browser>,
			_frame: Option<&mut Frame>,
			_scheme_name: Option<&CefString>,
			_request: Option<&mut Request>,
		) -> Option<ResourceHandler> {
			Some(CouiResource::new(self.files.clone(), self.shared.clone(), Arc::new(Mutex::new(None))))
		}
	}
}

#[cfg(test)]
mod tests {
	use super::byte_range;

	#[test]
	fn a_range_is_inside_the_file() {
		assert_eq!(byte_range("bytes=0-", 10), Some((0, 9)));
		assert_eq!(byte_range("bytes=9-", 10), Some((9, 9)));
		assert_eq!(byte_range("bytes=2-5", 10), Some((2, 5)));
		assert_eq!(byte_range("bytes=2-50", 10), Some((2, 9)));
		for header in ["", "bytes=10-", "bytes=5-2", "bytes=-5", "bytes=1-,4-", "rows=1-"] {
			assert_eq!(byte_range(header, 10), None, "{header}");
		}
		assert_eq!(byte_range("bytes=0-", 0), None);
	}
}
