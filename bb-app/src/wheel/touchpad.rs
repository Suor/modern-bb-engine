//! A touchpad's scrolling over the UI: the pixels of each frame, and the inertia after
//! the fingers leave.
//!
//! INTENTIONAL DIVERGENCE (docs/differences.md, "Touchpad over the UI"): the original
//! gets whole notches. Over the map and the battle they still make notches.
//!
//! The fingers' leaving is the end of winit's touch phase (Wayland's `axis_stop`). macOS
//! goes on with events of its own then, handed here as `momentum`, so nothing is added
//! there. X11's parts of a notch are told from a wheel's and made pixels ([`super::x11`]).
//! Windows gives parts of a notch too, and no end.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use winit::event::TouchPhase;

/// Fingers still for this long begin a new gesture (a system may not say it ended).
pub(super) const GAP: Duration = Duration::from_millis(200);

/// The last moves the inertia's speed is taken from.
const SPEED_OVER: Duration = Duration::from_millis(100);

/// Fingers that rested this long before leaving give no inertia.
const RESTED: Duration = Duration::from_millis(50);

/// The inertia's speed falls e times in this: it covers the starting speed times it.
const SLOWS_IN: f64 = 0.325;

/// Pixels a second the inertia starts from and stops at.
const SLOWEST: f64 = 30.0;

/// What the page's list moves by in a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scroll {
	/// Physical pixels, down if positive (the fingers' way).
	pub px: f64,
	/// A gesture's first.
	pub start: bool,
	/// Of the inertia, the fingers gone.
	pub inertia: bool,
}

/// A touchpad event.
#[derive(Debug, Clone, Copy)]
pub struct Touch {
	pub at: Instant,
	/// Physical pixels, down if positive.
	pub px: f64,
	pub phase: TouchPhase,
	/// The system's own inertia, not fingers.
	pub momentum: bool,
}

#[derive(Debug)]
struct Inertia {
	from: Instant,
	/// Pixels a second at the start.
	speed: f64,
	/// The pixels already handed out.
	done: f64,
}

/// The touchpad's gesture over the UI.
#[derive(Debug, Default)]
pub struct Touchpad {
	/// The gesture is the page's: it began there, and stays there though the screen
	/// under it closes.
	on_page: bool,
	last: Option<Instant>,
	start: bool,
	/// The pixels not yet handed out.
	moved: f64,
	/// They are of the inertia, ours or the system's.
	gliding: bool,
	/// The inertia was stopped: the system's goes on, for nobody.
	stopped: bool,
	recent: VecDeque<(Instant, f64)>,
	inertia: Option<Inertia>,
}

impl Touchpad {
	/// A touchpad event with the pointer `over_page` or not: whether the page takes it.
	/// `glides` if inertia is to be made here.
	pub fn touch(&mut self, touch: Touch, over_page: bool, glides: bool) -> bool {
		let Touch { at, px, phase, momentum } = touch;
		if momentum {
			// It goes on with what the fingers moved, and only that.
			if self.on_page && !self.stopped {
				self.moved += px;
				self.gliding = true;
			}
			return self.on_page;
		}
		if phase == TouchPhase::Started || self.last.is_none_or(|last| at.saturating_duration_since(last) > GAP) {
			self.on_page = false;
			self.recent.clear();
		}
		self.last = Some(at);
		self.inertia = None;
		self.stopped = false;
		if std::mem::take(&mut self.gliding) {
			self.moved = 0.0;
		}
		if !over_page && !self.on_page {
			return false;
		}
		if !self.on_page {
			self.on_page = true;
			self.start = true;
		}
		if px != 0.0 {
			self.moved += px;
			self.recent.push_back((at, px));
		}
		if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
			let speed = self.speed(at);
			if glides && phase == TouchPhase::Ended && speed.abs() > SLOWEST {
				self.inertia = Some(Inertia { from: at, speed, done: 0.0 });
			}
			self.last = None;
		}
		true
	}

	/// The fingers' speed as they leave `at`, in pixels a second.
	fn speed(&self, at: Instant) -> f64 {
		let ago = |t: Instant| at.saturating_duration_since(t);
		if self.recent.back().is_none_or(|&(t, _)| ago(t) > RESTED) {
			return 0.0;
		}
		let recent: Vec<_> = self.recent.iter().filter(|&&(t, _)| ago(t) <= SPEED_OVER).collect();
		// The first move covers the time before it, not after.
		let Some(((first, _), rest)) = recent.split_first() else { return 0.0 };
		let Some((last, _)) = rest.last() else { return 0.0 };
		let time = last.saturating_duration_since(*first).as_secs_f64();
		if time > 0.0 { rest.iter().map(|(_, px)| px).sum::<f64>() / time } else { 0.0 }
	}

	/// The inertia ends: a click, a turn of a wheel, or its list can't go on.
	pub fn stop(&mut self) {
		self.inertia = None;
		self.stopped = true;
	}

	/// What to move by in the frame at `now`, if anything.
	pub fn frame(&mut self, now: Instant) -> Option<Scroll> {
		if self.moved != 0.0 {
			let start = std::mem::take(&mut self.start);
			return Some(Scroll { px: std::mem::take(&mut self.moved), start, inertia: self.gliding });
		}
		let glide = self.inertia.as_mut()?;
		let time = now.saturating_duration_since(glide.from).as_secs_f64();
		let left = (-time / SLOWS_IN).exp();
		let done = glide.speed * SLOWS_IN * (1.0 - left);
		let px = done - glide.done;
		glide.done = done;
		if glide.speed.abs() * left < SLOWEST {
			self.inertia = None;
		}
		self.gliding = true;
		(px != 0.0).then_some(Scroll { px, start: false, inertia: true })
	}

	/// The page couldn't take `scroll` in its frame: it comes with the next.
	pub fn put_back(&mut self, scroll: Scroll) {
		self.moved += scroll.px;
		self.start |= scroll.start;
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use TouchPhase::{Ended, Moved, Started};

	struct Pad {
		pad: Touchpad,
		zero: Instant,
	}

	impl Pad {
		fn new() -> Pad {
			Pad { pad: Touchpad::default(), zero: Instant::now() }
		}
		fn at(&self, ms: u64) -> Instant {
			self.zero + Duration::from_millis(ms)
		}
		fn touch(&mut self, ms: u64, px: f64, phase: TouchPhase, over_page: bool) -> bool {
			self.pad.touch(Touch { at: self.at(ms), px, phase, momentum: false }, over_page, true)
		}
		fn momentum(&mut self, ms: u64, px: f64, over_page: bool) -> bool {
			self.pad.touch(Touch { at: self.at(ms), px, phase: Moved, momentum: true }, over_page, false)
		}
		fn frame(&mut self, ms: u64) -> Option<Scroll> {
			self.pad.frame(self.at(ms))
		}
		/// 10 px every 10 ms, 1000 px a second, the fingers off at 50 ms.
		fn flick(&mut self) {
			for (i, phase) in [Started, Moved, Moved, Moved, Moved].into_iter().enumerate() {
				assert!(self.touch(i as u64 * 10, 10.0, phase, true));
			}
			assert!(self.touch(50, 0.0, Ended, true));
			assert_eq!(self.frame(50), Some(Scroll { px: 50.0, start: true, inertia: false }));
		}
		/// The inertia's pixels in frames `every` ms from 50 ms on.
		fn glided(&mut self, every: usize) -> f64 {
			(50..5000).step_by(every).filter_map(|ms| self.frame(ms)).map(|s| s.px).sum()
		}
	}

	#[test]
	fn a_frame_takes_all_the_fingers_moved() {
		let mut p = Pad::new();
		assert!(p.touch(0, 1.5, Started, true));
		assert!(p.touch(4, 2.0, Moved, true));
		assert_eq!(p.frame(8), Some(Scroll { px: 3.5, start: true, inertia: false }));
		assert_eq!(p.frame(16), None);
		assert!(p.touch(20, -1.0, Moved, true));
		assert_eq!(p.frame(24), Some(Scroll { px: -1.0, start: false, inertia: false }));
	}

	#[test]
	fn a_flick_glides_on_as_far_at_any_frame_rate() {
		for every in [4, 16, 100] {
			let mut p = Pad::new();
			p.flick();
			let far = p.glided(every);
			// The speed times SLOWS_IN, less the crawl at the end.
			assert!((310.0..=325.0).contains(&far), "{far} px by frames of {every} ms");
			assert_eq!(p.frame(6000), None);
		}
	}

	#[test]
	fn the_glide_slows_down() {
		let mut p = Pad::new();
		p.flick();
		let steps: Vec<f64> = (1..=10).filter_map(|i| p.frame(50 + i * 16)).map(|s| s.px).collect();
		assert_eq!(steps.len(), 10);
		assert!(steps.windows(2).all(|w| w[0] > w[1] && w[1] > 0.0), "{steps:?}");
	}

	#[test]
	fn fingers_that_rest_first_dont_glide() {
		let mut p = Pad::new();
		p.touch(0, 10.0, Started, true);
		p.touch(10, 10.0, Moved, true);
		p.touch(100, 0.0, Ended, true);
		assert_eq!(p.frame(100), Some(Scroll { px: 20.0, start: true, inertia: false }));
		assert_eq!(p.frame(116), None);
	}

	#[test]
	fn a_click_or_a_new_touch_stops_the_glide() {
		let mut p = Pad::new();
		p.flick();
		assert!(p.frame(66).is_some_and(|s| s.inertia));
		p.pad.stop();
		assert_eq!(p.frame(82), None);

		let mut p = Pad::new();
		p.flick();
		assert!(p.touch(60, -1.0, Started, true));
		assert_eq!(p.frame(66), Some(Scroll { px: -1.0, start: true, inertia: false }));
		assert_eq!(p.frame(82), None);
	}

	#[test]
	fn the_map_gets_only_what_began_there() {
		let mut p = Pad::new();
		assert!(!p.touch(0, 10.0, Started, false), "over the map");
		assert_eq!(p.frame(1), None);
		assert!(p.touch(300, 10.0, Started, true));
		assert!(p.touch(310, 10.0, Moved, false), "the screen closed under the fingers");
		assert!(!p.touch(700, 10.0, Moved, false), "fingers rested, then moved: another gesture");
	}

	#[test]
	fn the_systems_own_inertia_stays_where_the_fingers_were() {
		let mut p = Pad::new();
		p.touch(0, 10.0, Started, false);
		assert!(!p.momentum(20, 10.0, true), "begun over the map");
		p.pad.touch(Touch { at: p.at(300), px: 10.0, phase: Started, momentum: false }, true, false);
		p.pad.touch(Touch { at: p.at(310), px: 0.0, phase: Ended, momentum: false }, true, false);
		assert_eq!(p.frame(310), Some(Scroll { px: 10.0, start: true, inertia: false }));
		assert!(p.momentum(320, 7.0, false), "begun over the page");
		assert_eq!(p.frame(326), Some(Scroll { px: 7.0, start: false, inertia: true }));
		assert_eq!(p.frame(342), None, "none added to it");
		p.pad.stop();
		assert!(p.momentum(350, 5.0, false), "stopped, it isn't the map's either");
		assert_eq!(p.frame(358), None);
	}

	#[test]
	fn a_busy_page_gets_it_all_later() {
		let mut p = Pad::new();
		p.touch(0, 5.0, Started, true);
		let scroll = p.frame(1).unwrap();
		p.pad.put_back(scroll);
		p.touch(5, 5.0, Moved, true);
		assert_eq!(p.frame(8), Some(Scroll { px: 10.0, start: true, inertia: false }));
	}
}
