//! Every archive's files in one sorted list, so a lookup or a listing doesn't go through
//! each of an install's hundred archives. The names stay in the archives' own indexes.

use crate::vfs::DatArchive;

pub(super) struct Merged {
	/// The files by name, each as its archive and its place in [`DatArchive::name_at`]; of
	/// the archives that have a name, the last.
	files: Vec<(u32, u32)>,
}

impl Merged {
	pub(super) fn new(archives: &[DatArchive]) -> Merged {
		let name = |&(a, i): &(u32, u32)| archives[a as usize].name_at(i as usize);
		let mut files: Vec<(u32, u32)> =
			archives.iter().enumerate().rev().flat_map(|(a, archive)| (0..archive.len()).map(move |i| (a as u32, i as u32))).collect();
		// Stable: of equal names the last archive's comes first, and is the one kept.
		files.sort_by(|a, b| name(a).cmp(name(b)));
		files.dedup_by(|a, b| name(a) == name(b));
		files.shrink_to_fit();
		Merged { files }
	}

	/// The last archive that has the file `name`.
	pub(super) fn archive_of(&self, archives: &[DatArchive], name: &str) -> Option<usize> {
		let at = self.files.binary_search_by(|&(a, i)| archives[a as usize].name_at(i as usize).cmp(name)).ok()?;
		Some(self.files[at].0 as usize)
	}

	/// The names starting with `prefix`, sorted.
	pub(super) fn under<'a>(&'a self, archives: &'a [DatArchive], prefix: &'a str) -> impl Iterator<Item = &'a str> {
		let name = |&(a, i): &(u32, u32)| archives[a as usize].name_at(i as usize);
		let from = self.files.partition_point(|f| name(f) < prefix);
		self.files[from..].iter().map(name).take_while(move |n| n.starts_with(prefix))
	}
}
