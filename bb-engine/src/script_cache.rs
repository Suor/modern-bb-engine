//! The on-disk script cache: scripts in our VM's bytecode format, so a warm start skips
//! decrypting and transcoding the game's `.cnut` files.
//!
//! - **Location:** a per-user cache directory, outside the game install (see
//!   [`ScriptCache::from_env`]). Under it, one subdirectory per engine fingerprint, so a
//!   new transcoder never reads an old one's output and stale generations can be
//!   deleted wholesale.
//! - **Entries:** one file per entry, named by a hash of its [`CacheKey`] and read only
//!   when that script loads. Scripts that never load cost nothing.
//! - **A start's entries** are kept in one more file, read at once ([`boot_pack`]), for a
//!   host that asks for it ([`ScriptCache::begin_boot`]).
//! - **Validation:** each file starts with a header carrying the full key and a payload
//!   checksum. A missing, corrupt, truncated or colliding file is a miss, and the caller
//!   takes the normal path. Writes go to a temporary file that is renamed into place, so
//!   a reader never sees a partial file.
//! - **Failures:** filesystem errors are never fatal. The cache is an optimisation.

mod boot_pack;

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;

use boot_pack::BootPack;

/// Bump to invalidate every cache generation (e.g. when the file format changes).
/// 2: compiled sources are named `<path>.nut`, as the original names them.
/// 3: the key has no archive.
const FORMAT_VERSION: u32 = 3;
const MAGIC: &[u8; 4] = b"BBSC";

/// What an entry was derived from. Two loads with equal keys must produce identical
/// bytes. The archive isn't part of it: a mod's new build, under a new name, finds the
/// scripts it didn't change.
pub struct CacheKey<'a> {
	/// What was done to the input: `"cnut"` (decrypt + transcode) or `"nut"` (compile).
	pub kind: &'a str,
	/// The entry's path inside its archive.
	pub entry: &'a str,
	/// The CRC32 and uncompressed size the archive's central directory records.
	pub crc32: u32,
	pub size: u64,
	/// Anything else the output depends on: for a compile, the VM's compile context
	/// (constant table and debug-info flag); `0` for a transcode.
	pub context: u64,
}

impl CacheKey<'_> {
	fn encode(&self) -> Vec<u8> {
		let mut out = Vec::new();
		for part in [self.kind.as_bytes(), self.entry.as_bytes()] {
			out.extend_from_slice(part);
			out.push(0);
		}
		out.extend_from_slice(&self.crc32.to_le_bytes());
		out.extend_from_slice(&self.size.to_le_bytes());
		out.extend_from_slice(&self.context.to_le_bytes());
		out
	}
}

/// FNV-1a, 64-bit.
fn fnv1a(bytes: &[u8]) -> u64 {
	bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
		(h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
	})
}

/// A fast payload checksum (8 bytes per step), to catch corrupt or partly written
/// files. Not cryptographic; the cache directory is the user's own.
fn checksum(bytes: &[u8]) -> u64 {
	const K: u64 = 0x9e37_79b9_7f4a_7c15;
	let mut words = bytes.chunks_exact(8);
	let mut h = (bytes.len() as u64).wrapping_mul(K);
	for word in &mut words {
		h = (h ^ u64::from_le_bytes(word.try_into().expect("8-byte chunk")))
			.wrapping_mul(K)
			.rotate_left(29);
	}
	for &b in words.remainder() {
		h = (h ^ u64::from(b)).wrapping_mul(K).rotate_left(29);
	}
	h
}

/// Identifies the code whose output the cache holds: the file format, the sources of the
/// decryption and the transcoder, and the VM (its bytecode format and compiler), so
/// changing any of them starts a new generation.
fn engine_fingerprint() -> u64 {
	let mut parts = FORMAT_VERSION.to_le_bytes().to_vec();
	parts.extend_from_slice(squirrel::VM_SOURCE_HASH.as_bytes());
	parts.extend_from_slice(include_str!("crypt.rs").as_bytes());
	parts.extend_from_slice(include_str!("transcode.rs").as_bytes());
	fnv1a(&parts)
}

/// An on-disk cache of script bytecode (see the module docs).
pub struct ScriptCache {
	dir: PathBuf,
	/// While a start goes on that asked for it ([`Self::begin_boot`]).
	boot: RefCell<Option<BootPack>>,
}

impl ScriptCache {
	/// A cache rooted at `root` (the engine-fingerprint subdirectory is added).
	pub fn at(root: impl AsRef<Path>) -> ScriptCache {
		ScriptCache {
			dir: root
				.as_ref()
				.join(format!("v{:016x}", engine_fingerprint())),
			boot: RefCell::new(None),
		}
	}

	/// The cache configured by the environment:
	/// - `BB_SCRIPT_CACHE=off` (or `0`) disables it;
	/// - `BB_SCRIPT_CACHE=<dir>` roots it at `dir`;
	/// - otherwise it goes in `scripts` in the engine's folder in the system's cache
	///   folder ([`bb_assets::cache_dir`]: `~/.cache` or `$XDG_CACHE_HOME`,
	///   `%LOCALAPPDATA%`, `~/Library/Caches`), beside the sheet cache.
	///
	/// `None` if disabled or no location can be determined.
	pub fn from_env() -> Option<ScriptCache> {
		root(std::env::var_os("BB_SCRIPT_CACHE"), bb_assets::cache_dir::engine_cache_dir()).map(ScriptCache::at)
	}

	/// The directory this cache generation lives in.
	pub fn dir(&self) -> &Path {
		&self.dir
	}

	/// A start begins: read the entries the last one used at once, and note this one's
	/// until [`end_boot`](Self::end_boot). For the game, whose mods seldom change between
	/// starts: hosts with a set of mods for each run would write the pack each time.
	pub fn begin_boot(&self) {
		*self.boot.borrow_mut() = Some(BootPack::open(self.dir.join("boot.pack")));
	}

	/// The start is over. The thread that writes its entries down, if it used any the last
	/// one didn't.
	pub fn end_boot(&self) -> Option<JoinHandle<()>> {
		let dir = self.dir.clone();
		self.boot.take()?.finish(move |name| entry_file(&dir, name))
	}

	/// The cached bytes for `key`, or `None` on a miss (including a corrupt file).
	pub fn get(&self, key: &CacheKey) -> Option<Vec<u8>> {
		let key = key.encode();
		let name = fnv1a(&key);
		let mut boot = self.boot.borrow_mut();
		if let Some(boot) = &mut *boot
			&& let Some(bytes) = boot.get(name).and_then(|data| Some(data[parse_header(data, &key)?..].to_vec()))
		{
			boot.note(name, true);
			return Some(bytes);
		}
		let mut data = fs::read(entry_file(&self.dir, name)).ok()?;
		let payload_start = parse_header(&data, &key)?;
		if let Some(boot) = &mut *boot {
			boot.note(name, false);
		}
		Some(data.split_off(payload_start))
	}

	/// Store `bytes` under `key`. Errors are ignored: the next load is just a miss.
	pub fn put(&self, key: &CacheKey, bytes: &[u8]) {
		let key = key.encode();
		let name = fnv1a(&key);
		if self.write(name, &key, bytes).is_ok()
			&& let Some(boot) = &mut *self.boot.borrow_mut()
		{
			boot.note(name, false);
		}
	}

	fn write(&self, name: u64, key: &[u8], bytes: &[u8]) -> std::io::Result<()> {
		fs::create_dir_all(&self.dir)?;
		write_whole(
			&entry_file(&self.dir, name),
			&[
				MAGIC,
				&FORMAT_VERSION.to_le_bytes(),
				&(key.len() as u32).to_le_bytes(),
				key,
				&(bytes.len() as u64).to_le_bytes(),
				&checksum(bytes).to_le_bytes(),
				bytes,
			],
		)
	}
}

/// The file of the entry `name` in the cache's `dir`.
fn entry_file(dir: &Path, name: u64) -> PathBuf {
	dir.join(format!("{name:016x}.bin"))
}

/// Write `file` of `parts` under a temporary name beside it, then rename it into place.
fn write_whole(file: &Path, parts: &[&[u8]]) -> std::io::Result<()> {
	// Unique per process and write, so concurrent writers never share a temp file.
	static WRITES: AtomicU64 = AtomicU64::new(0);
	let n = WRITES.fetch_add(1, Ordering::Relaxed);
	let tmp = file.with_file_name(format!(".tmp-{}-{n}", std::process::id()));
	let mut out = fs::File::create(&tmp)?;
	for part in parts {
		out.write_all(part)?;
	}
	drop(out);
	fs::rename(&tmp, file).inspect_err(|_| {
		let _ = fs::remove_file(&tmp);
	})
}

/// Where the cache is rooted: where `setting` (`BB_SCRIPT_CACHE`) says, else in the
/// engine's cache folder `cache_dir`. `None` if the setting turns it off, or there is
/// neither.
fn root(setting: Option<OsString>, cache_dir: Option<PathBuf>) -> Option<PathBuf> {
	match setting {
		Some(v) if v == "off" || v == "0" => None,
		Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
		_ => cache_dir.map(|dir| dir.join("scripts")),
	}
}

/// Check a file's header against `key` and its payload against the stored length and
/// checksum; the payload's offset if everything matches.
fn parse_header(data: &[u8], key: &[u8]) -> Option<usize> {
	let mut at = 0;
	let mut take = |n: usize| {
		let slice = data.get(at..at + n)?;
		at += n;
		Some(slice)
	};
	if take(4)? != MAGIC || take(4)? != FORMAT_VERSION.to_le_bytes() {
		return None;
	}
	let key_len = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
	if take(key_len)? != key {
		return None; // a different key whose hash collided
	}
	let len = u64::from_le_bytes(take(8)?.try_into().ok()?) as usize;
	let stored = u64::from_le_bytes(take(8)?.try_into().ok()?);
	let payload = data.get(at..)?;
	(payload.len() == len && checksum(payload) == stored).then_some(at)
}

#[cfg(test)]
mod tests {
	use super::{CacheKey, ScriptCache, root};
	use std::ffi::OsString;
	use std::path::PathBuf;

	fn key(entry: &str, crc32: u32) -> CacheKey<'_> {
		CacheKey {
			kind: "cnut",
			entry,
			crc32,
			size: 3,
			context: 0,
		}
	}

	fn temp_cache(name: &str) -> ScriptCache {
		let root = std::env::temp_dir().join(format!(
			"bb-script-cache-test-{name}-{}",
			std::process::id()
		));
		let _ = std::fs::remove_dir_all(&root);
		ScriptCache::at(root)
	}

	#[test]
	fn goes_in_the_engines_cache_folder_unless_the_setting_says_otherwise() {
		let cache_dir = || Some(PathBuf::from("/caches/bb-modern-engine"));
		let setting = |v: &str| Some(OsString::from(v));
		assert_eq!(root(None, cache_dir()), Some(PathBuf::from("/caches/bb-modern-engine/scripts")));
		assert_eq!(root(setting(""), cache_dir()), Some(PathBuf::from("/caches/bb-modern-engine/scripts")));
		assert_eq!(root(setting("/elsewhere"), cache_dir()), Some(PathBuf::from("/elsewhere")));
		assert_eq!(root(setting("/elsewhere"), None), Some(PathBuf::from("/elsewhere")));
		assert_eq!(root(setting("off"), cache_dir()), None);
		assert_eq!(root(setting("0"), cache_dir()), None);
		assert_eq!(root(None, None), None, "a system with no cache folder");
	}

	#[test]
	fn round_trips_and_misses_on_any_key_difference() {
		let cache = temp_cache("roundtrip");
		assert_eq!(cache.get(&key("a.cnut", 1)), None);
		cache.put(&key("a.cnut", 1), b"abc");
		assert_eq!(cache.get(&key("a.cnut", 1)).as_deref(), Some(&b"abc"[..]));
		assert_eq!(cache.get(&key("a.cnut", 2)), None); // changed entry
		assert_eq!(cache.get(&key("b.cnut", 1)), None);
		cache.put(&key("a.cnut", 1), b"xyz"); // overwrite
		assert_eq!(cache.get(&key("a.cnut", 1)).as_deref(), Some(&b"xyz"[..]));
		let _ = std::fs::remove_dir_all(cache.dir().parent().unwrap());
	}

	#[test]
	fn a_damaged_file_is_a_miss() {
		let cache = temp_cache("damaged");
		cache.put(&key("a.cnut", 1), b"payload");
		let file = std::fs::read_dir(cache.dir())
			.unwrap()
			.next()
			.unwrap()
			.unwrap()
			.path();
		let good = std::fs::read(&file).unwrap();
		let mut flipped = good.clone();
		*flipped.last_mut().unwrap() ^= 1; // payload byte
		for damaged in [
			flipped,
			good[..good.len() - 1].to_vec(),
			good[..10].to_vec(),
			Vec::new(),
		] {
			std::fs::write(&file, damaged).unwrap();
			assert_eq!(cache.get(&key("a.cnut", 1)), None);
		}
		let _ = std::fs::remove_dir_all(cache.dir().parent().unwrap());
	}

	/// A start that gets `entries`, and whether it wrote the pack.
	fn boot(cache: &ScriptCache, entries: &[(&str, u32, Option<&[u8]>)]) -> bool {
		cache.begin_boot();
		for (entry, crc32, expected) in entries {
			assert_eq!(cache.get(&key(entry, *crc32)).as_deref(), *expected);
		}
		let writing = cache.end_boot();
		let wrote = writing.is_some();
		writing.into_iter().for_each(|thread| thread.join().unwrap());
		wrote
	}

	#[test]
	fn a_start_finds_the_last_ones_entries_in_the_pack() {
		let cache = temp_cache("pack");
		cache.put(&key("a.cnut", 1), b"abc");
		cache.put(&key("b.cnut", 1), b"");
		let (a, b): (&[u8], &[u8]) = (b"abc", b"");
		assert!(boot(&cache, &[("a.cnut", 1, Some(a)), ("b.cnut", 1, Some(b)), ("c.cnut", 1, None)]));
		assert!(!boot(&cache, &[("a.cnut", 1, Some(a)), ("b.cnut", 1, Some(b))]));
		for entry in std::fs::read_dir(cache.dir()).unwrap().map(|f| f.unwrap().path()) {
			if entry.extension().unwrap() == "bin" {
				std::fs::remove_file(entry).unwrap();
			}
		}
		assert!(!boot(&cache, &[("a.cnut", 1, Some(a)), ("b.cnut", 1, Some(b)), ("a.cnut", 2, None)]));
		cache.put(&key("d.cnut", 1), b"new");
		assert!(boot(&cache, &[("a.cnut", 1, Some(a)), ("d.cnut", 1, Some(b"new"))]));
		assert!(!boot(&cache, &[("d.cnut", 1, Some(b"new")), ("a.cnut", 1, Some(a)), ("b.cnut", 1, None)]));
		let _ = std::fs::remove_dir_all(cache.dir().parent().unwrap());
	}

	#[test]
	fn a_damaged_pack_gives_way_to_the_entries_files() {
		let cache = temp_cache("damaged-pack");
		cache.put(&key("a.cnut", 1), b"abc");
		cache.put(&key("b.cnut", 1), b"xyz");
		let entries: [(&str, u32, Option<&[u8]>); 2] = [("a.cnut", 1, Some(b"abc")), ("b.cnut", 1, Some(b"xyz"))];
		assert!(boot(&cache, &entries));
		let pack = cache.dir().join("boot.pack");
		let good = std::fs::read(&pack).unwrap();
		let mut flipped = good.clone();
		*flipped.last_mut().unwrap() ^= 1;
		let mut long = good.clone();
		long[8..16].fill(0xff);
		for damaged in [flipped, long, good[..good.len() - 1].to_vec(), good[..20].to_vec(), Vec::new()] {
			std::fs::write(&pack, damaged).unwrap();
			assert!(boot(&cache, &entries));
			assert_eq!(std::fs::read(&pack).unwrap(), good, "written anew");
		}
		let _ = std::fs::remove_dir_all(cache.dir().parent().unwrap());
	}
}
