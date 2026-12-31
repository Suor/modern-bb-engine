//! What a frame leaves for the scripts' background task, the AI's thinking. The original
//! runs it on a worker thread while the frame draws and waits for the display, till the
//! next frame starts. Here it runs within the step, so it gets what recent frames had
//! left of the display's refresh after their own work.

use std::time::Duration;

/// Left unused of each refresh, for a frame that takes longer than the last ones.
const SPARE: Duration = Duration::from_millis(2);

#[derive(Default)]
pub struct FreeTime {
	/// A frame's own work: rises at once, falls slowly.
	work: Duration,
}

impl FreeTime {
	/// A frame took `work`, without the background task and waiting for the display.
	pub fn frame(&mut self, work: Duration) {
		self.work = work.max((self.work * 9 + work) / 10);
	}

	/// What the next frame can give, frames being `interval` apart.
	pub fn next(&self, interval: Duration) -> Duration {
		interval.saturating_sub(self.work + SPARE)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const MS: Duration = Duration::from_millis(1);

	#[test]
	fn a_frame_gives_what_its_work_leaves() {
		let mut free = FreeTime::default();
		free.frame(4 * MS);
		assert_eq!(free.next(16 * MS), 10 * MS);
	}

	#[test]
	fn a_long_frame_counts_at_once_and_is_forgotten_slowly() {
		let mut free = FreeTime::default();
		free.frame(4 * MS);
		free.frame(14 * MS);
		assert_eq!(free.next(16 * MS), Duration::ZERO);
		free.frame(4 * MS);
		assert_eq!(free.next(16 * MS), MS);
	}

	#[test]
	fn work_longer_than_a_refresh_leaves_nothing() {
		let mut free = FreeTime::default();
		free.frame(20 * MS);
		assert_eq!(free.next(16 * MS), Duration::ZERO);
	}
}
