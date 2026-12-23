//! What an atlas's fully transparent texels are coloured with, so that filtering at a
//! picture's edge mixes in no colour of the void around it (white around the terrain's).

use crate::Image;

const BLOCK: u32 = 16;
/// Texels more opaque than this make the colour.
const OPAQUE: u8 = 0x10;

/// Give the fully transparent texels of each 16×16 block of `image` the mean colour of the
/// block's visible ones, or of the blocks around it if it has none, or black; their alpha
/// stays 0. As the original does on loading an atlas (`0x534fea`).
pub fn bleed(image: &mut Image) {
	let (width, height) = (image.width, image.height);
	let at = |x: u32, y: u32| (y as usize * width as usize + x as usize) * 4;
	// The mean of the visible texels in `x` and `y`, and whether any there is transparent.
	let mean = |rgba: &[u8], x: std::ops::Range<u32>, y: std::ops::Range<u32>| {
		let (mut sum, mut count, mut clear) = ([0u32; 3], 0, false);
		for y in y {
			for texel in rgba[at(x.start, y)..at(x.end, y)].chunks_exact(4) {
				clear |= texel[3] == 0;
				if texel[3] > OPAQUE {
					count += 1;
					for (sum, c) in sum.iter_mut().zip(texel) {
						*sum += u32::from(*c);
					}
				}
			}
		}
		((count > 0).then(|| sum.map(|c| (c / count) as u8)), clear)
	};
	for x in (0..width / BLOCK).map(|i| i * BLOCK) {
		for y in (0..height / BLOCK).map(|i| i * BLOCK) {
			let (own, clear) = mean(&image.rgba, x..x + BLOCK, y..y + BLOCK);
			if !clear {
				continue;
			}
			let color = own.unwrap_or_else(|| {
				let around = |at: u32, size: u32| at.saturating_sub(BLOCK)..(at + 2 * BLOCK).min(size);
				mean(&image.rgba, around(x, width), around(y, height)).0.unwrap_or_default()
			});
			for y in y..y + BLOCK {
				for texel in image.rgba[at(x, y)..at(x + BLOCK, y)].chunks_exact_mut(4) {
					if texel[3] == 0 {
						texel[..3].copy_from_slice(&color);
					}
				}
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn transparent_texels_take_the_colour_of_what_is_visible_near() {
		// White void, four blocks in a row; the first has two visible texels and a faint one.
		let mut image = Image { width: 64, height: 16, rgba: [255, 255, 255, 0].repeat(64 * 16) };
		image.rgba[..12].copy_from_slice(&[10, 20, 30, 255, 20, 40, 60, 17, 200, 200, 200, 16]);
		bleed(&mut image);
		let texel = |x: usize| &image.rgba[x * 4..x * 4 + 4];
		assert_eq!(image.rgba[..12], [10, 20, 30, 255, 20, 40, 60, 17, 200, 200, 200, 16]);
		assert_eq!(texel(3), [15, 30, 45, 0], "its own block's mean");
		assert_eq!(texel(16), [15, 30, 45, 0], "the next block's");
		assert_eq!(texel(32), [0, 0, 0, 0], "none visible around");
	}
}
