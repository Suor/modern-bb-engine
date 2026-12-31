//! The `vec2f` / `vec2i` native classes and the `createVec` / `getVecDistance` /
//! `getVecDir` root functions.
//!
//! `vec2f` is the workhorse 2D float vector (sprite offsets, world positions,
//! particle coordinates, directions); scripts read and mutate `.X`/`.Y` and pass
//! instances to native engine methods. `vec2i` is the integer vector of tile
//! coordinates: a tile's `Coords`/`SquareCoords`, `getMapSize()`, `worldToTile()`
//! (probed 2026-11-01). Instances come from the engine; a native given the other kind
//! reads its bits, as the original's does (see [`TileCoords`], [`Position`]).

use squirrel::{ClassBuilder, FromArg, Native, Number, SQVM, SqClass, SqStrongRef};

/// A 2D float vector — the payload behind a `vec2f` instance.
#[derive(Clone, Copy)]
pub struct Vec2f {
	pub x: f64,
	pub y: f64,
}

/// A 2D integer vector — the payload behind a `vec2i` instance.
#[derive(Clone, Copy)]
pub struct Vec2i {
	pub x: i64,
	pub y: i64,
}

/// The `vec2f` class, for natives that hand back a vector (as `createVec` makes one).
pub(crate) type VecClass = SqClass<Vec2f>;

/// The `vec2i` class, for natives that hand back tile coordinates.
pub(crate) type Vec2iClass = SqClass<Vec2i>;

/// The tile coordinates a native was handed: a `vec2i`'s, or the tile a `vec2f`'s float
/// bits spell, as in the original, which reads any instance's payload as two i32s
/// (probed, `campaign/vec_bits`). `createVec(0, 0)` so is the tile 0, 0: Blazing Deserts+
/// spawns a party there. Any other instance is a script error; the original reads
/// whatever is in it, a table crashes it.
fn read_tile_coords(vm: &SQVM, v: &SqStrongRef) -> Result<(i64, i64), String> {
	if let Some(xy) = v.with_native(vm, |p: &mut Vec2i| (p.x, p.y)) {
		return Ok(xy);
	}
	if let Some((x, y)) = v.with_native(vm, |p: &mut Vec2f| (p.x, p.y)) {
		let bits = |f: f64| i64::from((f as f32).to_bits() as i32);
		let (q, r) = (bits(x), bits(y));
		let given = format!("a vec2f ({x:e}, {y:e}) given for tile coordinates");
		let hint = "World.worldToTile makes them of a position";
		warn(vm, &format!("{given} is the tile {q}, {r}, as in the original; {hint}"));
		return Ok((q, r));
	}
	Err("expected tile coordinates, a vec2i like tile.Coords".to_string())
}

/// Log `message` as the scripts' `logWarning` does.
fn warn(vm: &SQVM, message: &str) {
	if let Some(log) = super::booted::native(vm, "logWarning") {
		let _ = log.call(vm, (message.to_string(),));
	}
}

/// A tile coordinates parameter (see [`tile_coords`]): mask `x`, then either vector.
pub(crate) struct TileCoords(pub i64, pub i64);

impl FromArg for TileCoords {
	const MASK: &'static str = "x";
	fn from_arg(vm: &SQVM, value: SqStrongRef) -> Result<Self, String> {
		read_tile_coords(vm, &value).map(|(x, y)| TileCoords(x, y))
	}
}

/// The position (or offset, or direction) a native was handed: a `vec2f`'s, or the floats
/// a `vec2i`'s integers' bits spell, as in the original (see [`read_tile_coords`]): a
/// tile's coordinates are next to 0, 0. Any other instance is a script error.
pub(crate) fn position(vm: &SQVM, v: &SqStrongRef, native: &str) -> Result<(f64, f64), String> {
	read_position(vm, v).map_err(|error| format!("{native}: {error}"))
}

fn read_position(vm: &SQVM, v: &SqStrongRef) -> Result<(f64, f64), String> {
	if let Some(xy) = v.with_native(vm, |p: &mut Vec2f| (p.x, p.y)) {
		return Ok(xy);
	}
	if let Some((q, r)) = v.with_native(vm, |p: &mut Vec2i| (p.x, p.y)) {
		let float = |n: i64| f64::from(f32::from_bits(n as i32 as u32));
		let (x, y) = (float(q), float(r));
		let given = format!("tile coordinates (a vec2i, {q}, {r}) given for a position");
		let hint = "World.tileToWorld makes one of them";
		warn(vm, &format!("{given} are {x:e}, {y:e}, as in the original; {hint}"));
		return Ok((x, y));
	}
	Err("expected a vector, a vec2f like createVec makes".to_string())
}

/// A position (or offset, or direction) parameter (see [`position`]): mask `x`, then either
/// vector.
pub(crate) struct Position(pub f64, pub f64);

impl Position {
	/// In f32, as most of the engine keeps positions.
	pub(crate) fn f32(&self) -> (f32, f32) {
		(self.0 as f32, self.1 as f32)
	}
}

impl FromArg for Position {
	const MASK: &'static str = "x";
	fn from_arg(vm: &SQVM, value: SqStrongRef) -> Result<Self, String> {
		read_position(vm, &value).map(|(x, y)| Position(x, y))
	}
}

/// [`position`] in f32, as most of the engine keeps positions.
pub(crate) fn position_f32(vm: &SQVM, v: &SqStrongRef, native: &str) -> Result<(f32, f32), String> {
	position(vm, v, native).map(|(x, y)| (x as f32, y as f32))
}

/// The way from `a` to `b` and its length, in f32 as the original computes them.
fn between(a: &Vec2f, b: &Vec2f) -> (f32, f32, f32) {
	let (dx, dy) = (b.x as f32 - a.x as f32, b.y as f32 - a.y as f32);
	(dx, dy, (dx * dx + dy * dy).sqrt())
}

/// Register `vec2f`/`vec2i` and the vector root functions; their classes.
pub(crate) fn install(vm: &mut SQVM) -> (VecClass, Vec2iClass) {
	let vec2f = ClassBuilder::<Vec2f>::new("vec2f")
		.property("X", |v| v.x, |v, x| v.x = x)
		.property("Y", |v| v.y, |v, y| v.y = y)
		.build(vm);

	// Tile coordinates; no script constructs one directly. Its fields take integers (the
	// original truncated a float: `c.X = 1.7` stored 1).
	let vec2i = ClassBuilder::<Vec2i>::new("vec2i")
		.property("X", |v| v.x, |v, x| v.x = x)
		.property("Y", |v| v.y, |v, y| v.y = y)
		.build(vm);

	// createVec(x, y) -> vec2f. Always float; integer args are coerced.
	let factory = vec2f.clone();
	vm.register("createVec", move |x: Number, y: Number| factory.new_instance(Vec2f { x: x.0, y: y.0 }));

	// getVecDistance(a, b) -> Euclidean distance.
	vm.register("getVecDistance", |a: Native<Vec2f>, b: Native<Vec2f>| {
		f64::from(between(&a.0, &b.0).2)
	});

	// getVecDir(a, b) -> unit vector pointing from a toward b (zero vector if the
	// points coincide).
	let dir_factory = vec2f.clone();
	vm.register(
		"getVecDir",
		move |a: Native<Vec2f>, b: Native<Vec2f>| {
			let (dx, dy, len) = between(&a.0, &b.0);
			let dir = if len == 0.0 {
				Vec2f { x: 0.0, y: 0.0 }
			} else {
				let inv = 1.0 / len;
				Vec2f { x: f64::from(dx * inv), y: f64::from(dy * inv) }
			};
			dir_factory.new_instance(dir)
		},
	);
	(vec2f, vec2i)
}
