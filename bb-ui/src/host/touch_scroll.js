// Injected into the page after scroll_bars.js, before the page's own scripts.
//
// A touchpad's scrolling: the list under the fingers moves with them, pixel for pixel.
// INTENTIONAL DIVERGENCE (docs/differences.md, "Touchpad over the UI"): the original
// turns the pixels into notches, each a jump by the list's own wheel step.
// The list the gesture began on takes all of it and the inertia after it, whatever comes
// under the pointer. The page's own listeners get turns of the wheel still, as many as
// the notches the fingers made: all of them where no list moves or a listener takes the
// wheel before the list, else one, by which that is told.
(function () {
	'use strict';

	var NOTCH = 3600;
	// The gesture: where it began, its list and that list's position (whole and not), or
	// that a listener took it, and the pixels short of a notch.
	var gesture = null;

	function begin(x, y) {
		gesture = { x: x, y: y, list: null, at: 0, set: 0, taken: false, rest: 0 };
	}

	function end(list) {
		return list.scrollHeight - list.clientHeight;
	}

	function scrolls(element) {
		if (element.classList.contains('aciSb_cnt')) {
			return true;
		}
		var overflow = getComputedStyle(element).overflowY;
		return overflow === 'auto' || overflow === 'scroll';
	}

	// The innermost list over `element` with room to move by `dy` (up if positive).
	function listOver(element, dy) {
		for (; element && element !== document.body; element = element.parentElement) {
			// Off the content, over the plugin's own bar, its list moves too.
			var list = element.classList.contains('aciScrollBar') ? element.querySelector('.aciSb_cnt') : element;
			if (list && (dy > 0 ? list.scrollTop > 0 : list.scrollTop < end(list) - 0.5) && scrolls(list)) {
				return list;
			}
		}
		return null;
	}

	// A notch of the wheel for the page's listeners; whether one took it.
	function turn(element, up) {
		var delta = up ? NOTCH : -NOTCH;
		var event = new WheelEvent('mousewheel', {
			bubbles: true, cancelable: true, view: window, clientX: gesture.x, clientY: gesture.y, deltaY: -delta
		});
		Object.defineProperties(event, {
			wheelDelta: { value: delta }, wheelDeltaX: { value: 0 }, wheelDeltaY: { value: delta }
		});
		// Asked for by a listener on the window, which Chromium makes passive, too.
		var took = false;
		event.preventDefault = function () { took = true; };
		element.dispatchEvent(event);
		return took;
	}

	function take(list, element, up) {
		var before = list.scrollTop;
		var took = turn(element, up);
		// The list's own listener prevents the default too, but moves the list.
		gesture.taken = took && list.scrollTop === before;
		list.scrollTop = before;
		if (!gesture.taken) {
			gesture.list = list;
			gesture.at = gesture.set = list.scrollTop;
		}
	}

	// Whether the list has room to go on.
	function move(dy) {
		var list = gesture.list;
		if (Math.abs(list.scrollTop - gesture.set) >= 1) {
			gesture.at = list.scrollTop;
		}
		var wanted = gesture.at - dy;
		gesture.at = Math.max(0, Math.min(wanted, end(list)));
		list.scrollTop = gesture.at;
		gesture.set = list.scrollTop;
		return wanted === gesture.at;
	}

	function shown(list) {
		var element = document.elementFromPoint(gesture.x, gesture.y);
		return !!element && (list.closest('.aciScrollBar') || list).contains(element);
	}

	// The content under `(x, y)` moves by `dy` (down if positive), `notch` pixels being a
	// notch. False when it's no use going on: no inertia is wanted anymore.
	window.__bbTouchScroll = function (x, y, dy, notch, start, inertia) {
		if (inertia) {
			return !!gesture && !!gesture.list && shown(gesture.list) && move(dy);
		}
		if (start || !gesture || (gesture.list && !shown(gesture.list))) {
			begin(x, y);
		}
		var element = document.elementFromPoint(x, y);
		if (!element) {
			return false;
		}
		if (!gesture.list && !gesture.taken) {
			var list = listOver(element, dy);
			if (list) {
				take(list, element, dy > 0);
			}
			if (gesture.taken) {
				return true;
			}
		}
		if (gesture.list) {
			move(dy);
			return true;
		}
		gesture.rest = (gesture.rest * dy < 0 ? 0 : gesture.rest) + dy;
		// Each may take the list away or bring one.
		while (Math.abs(gesture.rest) >= notch) {
			gesture.rest -= dy > 0 ? notch : -notch;
			turn(element, dy > 0);
		}
		return true;
	};
})();
