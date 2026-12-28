//! bbtales's page natives in the windowed game (`bbtales.py --env ui --show`), as its headless
//! `bbtales_ui` has them, when `BB_TALES_SHOTS=<dir>` is set: `::__Tales.js(code)` (the page's
//! value of `code` as `{v = value}`; a JS exception raises) and `::__Tales.shot(name)` (a PNG of
//! the last frame's map, the page as it is now and the cursor, `<dir>/<name>.png`).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use bb_assets::Image;
use bb_render::{Gpu, RenderTarget, UiLayer};
use bb_ui::host::{FrameBuffer, UiSession};
use bb_ui::json::Json;
use squirrel::{SQVM, SqArray, SqRef, SqStrongRef, SqTable};

/// What the last frame had under and over the page, kept for `shot`.
#[derive(Default)]
pub struct Kept {
	map: Option<wgpu::Texture>,
	cursor: Option<Rc<RenderTarget>>,
}

/// [`Kept`], if the natives are there.
#[derive(Clone, Default)]
pub struct LastFrame(Option<Rc<RefCell<Kept>>>);

impl LastFrame {
	/// A transparent layer of `target`'s size for the frame's cursor.
	pub fn cursor_layer(&self, gpu: &Gpu, target: &RenderTarget) -> Option<Rc<RenderTarget>> {
		let mut kept = self.0.as_ref()?.borrow_mut();
		let size = (target.width, target.height);
		let layer = match kept.cursor.take().filter(|c| (c.width, c.height) == size) {
			Some(layer) => layer,
			None => Rc::new(RenderTarget::new(gpu, size.0, size.1)),
		};
		layer.fill(gpu, wgpu::Color::TRANSPARENT);
		kept.cursor = Some(layer.clone());
		Some(layer)
	}

	/// Keep `target`, the page not drawn on it yet.
	pub fn keep_map(&self, gpu: &Gpu, target: &RenderTarget) {
		let Some(kept) = &self.0 else { return };
		let kept = &mut kept.borrow_mut().map;
		let size = target.texture.size();
		let copy = match kept.take().filter(|t| t.size() == size) {
			Some(copy) => copy,
			None => gpu.device.create_texture(&wgpu::TextureDescriptor {
				label: Some("tales: last map"),
				size,
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: target.texture.format(),
				usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
				view_formats: &[],
			}),
		};
		let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
		encoder.copy_texture_to_texture(target.texture.as_image_copy(), copy.as_image_copy(), size);
		gpu.submit("tales: last map", encoder.finish());
		*kept = Some(copy);
	}
}

/// How long the page may take to paint for a shot.
const PAINT_TIMEOUT: Duration = Duration::from_secs(10);

/// The mark's colour, as painted (BGRA).
const MARK: [u8; 4] = [0xfd, 0x01, 0xfe, 0xff];

const SHOW_MARK: &str = "(function () { var m = document.createElement('div'); m.id = 'bb-shot-mark'; \
	m.style.cssText = 'position: fixed; left: 0; top: 0; width: 4px; height: 4px; z-index: 2147483647; \
	background: rgb(254, 1, 253); pointer-events: none'; document.documentElement.appendChild(m); return 1 })()";
const HIDE_MARK: &str = "(function () { var m = document.getElementById('bb-shot-mark'); \
	m.parentNode.removeChild(m); return 1 })()";

/// The page painted as it is now, BGRA premultiplied. Its paints land some ms after a change,
/// many of the uncapped frames later, and nothing says what a paint shows: so a mark is put
/// in its corner and taken away, and the paint without it again is the page's now.
fn page_now(session: &UiSession) -> Result<FrameBuffer, String> {
	for (code, marked) in [(SHOW_MARK, true), (HIDE_MARK, false)] {
		session.eval(code)?;
		let seen = Cell::new(session.host().paints());
		let painted = session.pump_until(PAINT_TIMEOUT, |s| {
			s.host().begin_frame();
			let paints = s.host().paints();
			seen.replace(paints) != paints && s.host().frame().is_some_and(|f| (f.bgra[..4] == MARK) == marked)
		});
		if !painted {
			return Err(format!("the page didn't paint within {} s", PAINT_TIMEOUT.as_secs()));
		}
	}
	session.host().frame().ok_or_else(|| "the page never painted".into())
}

/// Blend a premultiplied `layer`, `width` pixels wide, its colours at `channels`, over
/// `image` from the top-left, as `UiLayer` does the page.
fn draw_over(image: &mut Image, layer: &[u8], width: u32, channels: [usize; 4]) {
	let (columns, rows) = (width as usize, layer.len() / (width as usize * 4));
	let across = (image.width as usize).min(columns + UiLayer::SHORT as usize);
	for y in 0..(image.height as usize).min(rows + UiLayer::SHORT as usize) {
		let under = &mut image.rgba[y * image.width as usize * 4..][..across * 4];
		let over = &layer[y.min(rows - 1) * columns * 4..][..columns * 4];
		for (x, u) in under.chunks_exact_mut(4).enumerate() {
			let o = &over[x.min(columns - 1) * 4..][..4];
			for (c, from) in channels.into_iter().enumerate() {
				let kept = u32::from(u[c]) * (255 - u32::from(o[3]));
				u[c] = (u32::from(o[from]) + (kept + 127) / 255).min(255) as u8;
			}
		}
	}
}

/// The natives, and what `shot` needs of each frame (nothing without them).
pub fn register(session: &mut Box<UiSession>, gpu: &Gpu) -> LastFrame {
	let Some(shots) = std::env::var_os("BB_TALES_SHOTS").map(PathBuf::from) else { return LastFrame::default() };
	let kept = Rc::new(RefCell::new(Kept::default()));
	let last = LastFrame(Some(kept.clone()));
	let at: *const UiSession = &**session;
	// SAFETY: the session is boxed and owns the VM: the natives can't outlive it, and run on
	// this thread, inside its scripts.
	let session_ref = move || unsafe { &*at };
	let vm = session.engine_mut().vm_mut();
	let js = vm.make_closure(move |vm: &SQVM, code: String| -> Result<SqStrongRef, String> {
		let value = session_ref().eval(&code)?;
		let mut result = SqTable::new(vm);
		result.set("v", to_sq(vm, &value));
		Ok(result.to_strong())
	});
	let (device, queue) = (gpu.device.clone(), gpu.queue.clone());
	let shot = vm.make_closure(move |name: String| -> Result<String, String> {
		let page = page_now(session_ref())?;
		let kept = kept.borrow();
		let map = kept.map.as_ref().ok_or("no frame drawn yet")?;
		let mut image = bb_render::read_level_on(&device, &queue, map, 0)?;
		draw_over(&mut image, &page.bgra, page.width, [2, 1, 0, 3]);
		if let Some(cursor) = &kept.cursor {
			let cursor = bb_render::read_level_on(&device, &queue, &cursor.texture, 0)?;
			draw_over(&mut image, &cursor.rgba, cursor.width, [0, 1, 2, 3]);
		}
		let path = shots.join(format!("{name}.png"));
		bb_render::save_png(&path, &image).map_err(|e| format!("{}: {e}", path.display()))?;
		Ok(path.to_string_lossy().into_owned())
	});
	let mut tales = tales_table(vm);
	tales.set("js", js);
	tales.set("shot", shot);
	last
}

/// bbtales' internals, `::__Tales`: made here when the natives come first, its scripts fill in the rest.
fn tales_table(vm: &SQVM) -> SqTable<'_> {
	let mut root = SqTable::root(vm);
	if let Some(t) = root.get::<SqTable>("__Tales") {
		return t;
	}
	root.set("__Tales", SqTable::new(vm));
	root.get::<SqTable>("__Tales").expect("just set")
}

/// A JS value as Squirrel's: numbers keep their fractions (unlike the bridge's `from_json`).
fn to_sq<'vm>(vm: &'vm SQVM, json: &Json) -> SqRef<'vm> {
	match json {
		Json::Null => SqRef::Null,
		Json::Bool(b) => SqRef::Bool(*b),
		Json::Int(n) => SqRef::Integer(*n),
		Json::Float(f) if f.fract() == 0.0 && f.abs() < 9e15 => SqRef::Integer(*f as i64),
		Json::Float(f) => SqRef::Float(*f),
		Json::Str(s) => SqRef::String(s.clone()),
		Json::Array(items) => {
			let mut array = SqArray::new(vm);
			for item in items {
				array.push(to_sq(vm, item));
			}
			SqRef::Array(array)
		}
		Json::Object(entries) => {
			let mut table = SqTable::new(vm);
			for (key, value) in entries {
				table.set(key.as_str(), to_sq(vm, value));
			}
			SqRef::Table(table)
		}
	}
}
