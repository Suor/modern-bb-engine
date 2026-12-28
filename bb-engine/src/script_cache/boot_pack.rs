//! The cache's entries the last start read, in one file (`boot.pack`): a start with a
//! hundred mods reads some 7,000 of them, one by one, which a disk that holds none of them
//! in memory takes long over. The pack is read whole on a thread of its own, and an entry
//! it lacks comes from its own file; a start that needed one writes the pack anew.
//!
//! Its records are the entries' files as they are, header and checksum included, each
//! behind its name and length, so an entry is checked the same wherever it came from.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::thread::JoinHandle;

/// A pack's bytes and where each entry's are, by the entry's name.
#[derive(Default)]
struct Entries {
	data: Vec<u8>,
	at: HashMap<u64, Range<usize>>,
}

impl Entries {
	/// The records of `data` up to the first cut one.
	fn parse(data: Vec<u8>) -> Entries {
		let mut at = HashMap::new();
		let mut pos = 0;
		let number = |pos: usize| Some(u64::from_le_bytes(data.get(pos..pos.checked_add(8)?)?.try_into().ok()?));
		while let (Some(name), Some(len)) = (number(pos), number(pos + 8)) {
			let start = pos + 16;
			let Some(end) = usize::try_from(len).ok().and_then(|len| start.checked_add(len)).filter(|&end| end <= data.len()) else {
				break;
			};
			at.insert(name, start..end);
			pos = end;
		}
		Entries { data, at }
	}

	fn get(&self, name: u64) -> Option<&[u8]> {
		self.at.get(&name).map(|range| &self.data[range.clone()])
	}
}

enum Reading {
	Started(JoinHandle<Entries>),
	Done(Entries),
}

/// The pack during a start, and the entries that start used.
pub(super) struct BootPack {
	file: PathBuf,
	reading: Reading,
	/// Each with whether the pack gave it.
	used: Vec<(u64, bool)>,
	seen: HashSet<u64>,
}

impl BootPack {
	/// Begin to read the pack at `file`.
	pub(super) fn open(file: PathBuf) -> BootPack {
		let path = file.clone();
		let reading = Reading::Started(std::thread::spawn(move || Entries::parse(std::fs::read(path).unwrap_or_default())));
		BootPack { file, reading, used: Vec::new(), seen: HashSet::new() }
	}

	fn entries(&mut self) -> &Entries {
		if let Reading::Started(_) = self.reading
			&& let Reading::Started(thread) = std::mem::replace(&mut self.reading, Reading::Done(Entries::default()))
		{
			self.reading = Reading::Done(thread.join().unwrap_or_default());
		}
		match &self.reading {
			Reading::Done(entries) => entries,
			Reading::Started(_) => unreachable!("joined above"),
		}
	}

	/// The entry `name`'s file as the pack has it.
	pub(super) fn get(&mut self, name: u64) -> Option<&[u8]> {
		self.entries().get(name)
	}

	/// The start used the entry `name`, given by the pack or not.
	pub(super) fn note(&mut self, name: u64, from_pack: bool) {
		if self.seen.insert(name) {
			self.used.push((name, from_pack));
		}
	}

	/// The start is over: if the pack lacked an entry, write the used ones anew on a thread
	/// of its own, the lacking read from their files (`file_of`).
	pub(super) fn finish(mut self, file_of: impl Fn(u64) -> PathBuf + Send + 'static) -> Option<JoinHandle<()>> {
		if self.used.iter().all(|(_, from_pack)| *from_pack) {
			return None;
		}
		self.entries();
		Some(std::thread::spawn(move || {
			let Reading::Done(entries) = &self.reading else { return };
			let mut out = Vec::with_capacity(entries.data.len());
			for (name, from_pack) in &self.used {
				let read;
				let entry = if *from_pack {
					entries.get(*name)
				} else {
					read = std::fs::read(file_of(*name)).ok();
					read.as_deref()
				};
				let Some(entry) = entry else { continue };
				out.extend_from_slice(&name.to_le_bytes());
				out.extend_from_slice(&(entry.len() as u64).to_le_bytes());
				out.extend_from_slice(entry);
			}
			let _ = super::write_whole(&self.file, &[&out]);
		}))
	}
}
