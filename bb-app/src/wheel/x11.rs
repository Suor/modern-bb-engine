//! Which of X11's scrolls are a touchpad's. winit hands every one on as parts of a notch,
//! with no word of the device or of the fingers leaving:
//!
//! - A wheel turns by whole 120ths of a notch (libinput's `v120`), a plain one by 120.
//!   Fingers move by any part, 15 of libinput's pixels a notch (xf86-input-libinput).
//! - The fingers leaving is a scroll by zero, sent for each axis they moved along. GTK
//!   takes it so too (`is_stop`).

use std::time::Instant;

use winit::event::TouchPhase;

use super::touchpad::GAP;

/// Logical pixels in a notch of the fingers' scroll.
const PIXELS_PER_NOTCH: f64 = 15.0;

/// How far from a whole 120th a wheel's turn may come out of the server's arithmetic.
const ROUNDING: f64 = 1e-3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Turn {
	Wheel,
	/// Logical pixels.
	Touch { px: f64, phase: TouchPhase },
	/// Nothing for a list that goes up and down.
	Nothing,
}

#[derive(Debug, Default)]
pub struct Turns {
	/// The last move of the fingers now on the touchpad.
	touched: Option<Instant>,
}

impl Turns {
	/// What a scroll by `x` and `y` notches is.
	pub fn tell(&mut self, x: f32, y: f32, at: Instant) -> Turn {
		let touching = self.touched.is_some_and(|last| at.saturating_duration_since(last) <= GAP);
		if x == 0.0 && y == 0.0 {
			self.touched = None;
			return if touching { Turn::Touch { px: 0.0, phase: TouchPhase::Ended } } else { Turn::Nothing };
		}
		let notches = f64::from(if y == 0.0 { x } else { y });
		let parts = notches * 120.0;
		if !touching && (parts - parts.round()).abs() < ROUNDING {
			return Turn::Wheel;
		}
		self.touched = Some(at);
		if y == 0.0 {
			return Turn::Nothing;
		}
		Turn::Touch { px: notches * PIXELS_PER_NOTCH, phase: TouchPhase::Moved }
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::time::Duration;

	/// What scrolls of `(ms, x, y)` are.
	fn tell(scrolls: &[(u64, f32, f32)]) -> Vec<Turn> {
		let (mut turns, zero) = (Turns::default(), Instant::now());
		scrolls.iter().map(|&(ms, x, y)| turns.tell(x, y, zero + Duration::from_millis(ms))).collect()
	}
	fn moved(notches: f32) -> Turn {
		Turn::Touch { px: f64::from(notches) * 15.0, phase: TouchPhase::Moved }
	}
	const ENDED: Turn = Turn::Touch { px: 0.0, phase: TouchPhase::Ended };

	#[test]
	fn a_wheel_stays_a_wheel() {
		assert_eq!(tell(&[(0, 0.0, 1.0), (10, 0.0, -1.0), (20, 0.0, 3.0), (30, 1.0, 0.0)]), [Turn::Wheel; 4]);
		// High-resolution ones.
		assert_eq!(tell(&[(0, 0.0, 0.125), (5, 0.0, 15.0 / 120.0), (10, 0.0, -7.0 / 120.0)]), [Turn::Wheel; 3]);
	}

	#[test]
	fn fingers_move_by_pixels_till_a_zero() {
		assert_eq!(
			tell(&[(0, 0.0, 0.14648), (10, 0.0, 1.0), (20, 0.0, -0.0), (30, 0.0, 1.0)]),
			[moved(0.14648), moved(1.0), ENDED, Turn::Wheel]
		);
	}

	#[test]
	fn fingers_moving_aslant_leave_once() {
		assert_eq!(
			tell(&[(0, 0.14648, 0.0), (0, 0.0, 0.18311), (10, -0.0, 0.0), (10, 0.0, -0.0)]),
			[Turn::Nothing, moved(0.18311), ENDED, Turn::Nothing]
		);
	}

	#[test]
	fn a_wheel_turned_after_lost_fingers_is_a_wheel() {
		assert_eq!(tell(&[(0, 0.0, 0.14648), (500, 0.0, 1.0)]), [moved(0.14648), Turn::Wheel]);
	}
}
