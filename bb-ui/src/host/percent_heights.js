// Injected into the page before compat.js, which rewrites the percentages this reads.
//
// Percentage heights below flex boxes. The game's page is in quirks mode, where a
// percentage height below parents of no height of their own is a part of the nearest
// ancestor that has one. Old WebKit looks for it through flex boxes and their items as
// through any other box (probed, `bb-ui/probes/percent_heights.js`); Chromium stops at
// them, the percentage counts for `auto`, and a window built so collapses.
//
// How: each style-sheet rule with a percentage height gets a nested twin for marked boxes
// only, which wins where the rule would:
//
//     .a { height: 50%; &:where([data-bb-part]) { height: calc(var(--bb-whole) * 0.5); } }
//
// A box is marked when Chromium's search would stop at a flex box; the ancestor the
// search should have reached carries its content height, `data-bb-whole`, kept up to date
// as it changes size.
//
// Cheaply: nothing is done until a style sheet has a flex box, and only boxes with a
// percentage height, by the rules' selectors, are looked at.
//
// Not emulated: a percentage height a script reads in the very call that built the box.
(function () {
	'use strict';

	var PART = 'data-bb-part';
	var WHOLE = 'data-bb-whole';
	var PROPERTIES = ['height', 'min-height', 'max-height'];
	var PERCENTAGE = /^[\d.]+%$/;
	var FLEX = /^(-webkit-)?(inline-)?(flex|box)$/;

	// ---- Style sheets: the twins, and which boxes to look at. ----

	var percentages = ['[style*="height"]'];
	var flexes = ['[style*="flex"]'];
	var sheets = false;

	// `share` of the whole, cut to whole pixels at UI scale 1, as compat.js's percentages.
	function partOf(percentage) {
		var part = 'var(--bb-whole) * ' + parseFloat(percentage) / 100;
		return 'calc(' + part + ' + (round(to-zero, ' + part + ', 1px) - ' + part + ') * ' +
			'max(0, 1 - abs(var(--bb-zoom, 1) - 1) * 1000))';
	}

	function twin(style) {
		return PROPERTIES.filter(function (property) {
			return PERCENTAGE.test(style.getPropertyValue(property));
		}).map(function (property) {
			var priority = style.getPropertyPriority(property);
			return property + ': ' + partOf(style.getPropertyValue(property)) +
				(priority ? ' !' + priority : '');
		}).join('; ');
	}

	function usable(selector) {
		return !/::|:(before|after|first-line|first-letter)\b/i.test(selector);
	}

	function readRules(rules) {
		for (var i = 0; i < rules.length; i++) {
			var rule = rules[i];
			if (rule.type === CSSRule.MEDIA_RULE || rule.type === CSSRule.SUPPORTS_RULE) {
				readRules(rule.cssRules);
			} else if (rule.type === CSSRule.STYLE_RULE && usable(rule.selectorText)) {
				if (FLEX.test(rule.style.display)) {
					flexes.push(rule.selectorText);
					sheets = true;
				}
				var parts = twin(rule.style);
				if (parts !== '') {
					rule.insertRule('&:where([' + PART + ']) { ' + parts + ' }', 0);
					percentages.push(rule.selectorText);
				}
			}
		}
	}

	var ownStyle = document.createElement('style');
	ownStyle.setAttribute('data-bb-compat', 'heights');

	var seenSheets = new WeakSet();
	function readSheets() {
		var before = percentages.length + flexes.length;
		for (var i = 0; i < document.styleSheets.length; i++) {
			var sheet = document.styleSheets[i];
			if (seenSheets.has(sheet)) {
				continue;
			}
			var rules;
			try {
				rules = sheet.cssRules;
			} catch (e) {
				continue; // not loaded yet
			}
			seenSheets.add(sheet);
			readRules(rules);
		}
		return percentages.length + flexes.length !== before;
	}

	// ---- The marks. ----

	function computed(element, property) {
		var value = element.computedStyleMap().get(property);
		return value === null || value === undefined ? 'auto' : value.toString();
	}

	// The ancestor `element`'s percentage height is a part of, and whether the way to it
	// leads through a flex box or an item of one. Null: there is none to be a part of.
	function whole(element) {
		var through = false;
		for (var box = element.parentElement; box !== null; box = box.parentElement) {
			var style = getComputedStyle(box);
			if (box === document.body) {
				return { box: box, through: through };
			}
			if (style.display === 'table-cell') {
				return null;
			}
			var height = computed(box, 'height');
			var placed = style.position === 'absolute' || style.position === 'fixed';
			if (height !== 'auto') {
				var known = height.indexOf('%') === -1 || placed || whole(box) !== null;
				return known ? { box: box, through: through } : null;
			}
			if (placed) {
				var stretched = computed(box, 'top') !== 'auto' && computed(box, 'bottom') !== 'auto';
				return stretched ? { box: box, through: through } : null;
			}
			through = through || FLEX.test(style.display) ||
				FLEX.test(getComputedStyle(box.parentElement).display);
		}
		return null;
	}

	function contentHeight(box) {
		var style = getComputedStyle(box);
		return box.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom);
	}

	function measure(box) {
		// A hidden box has no height, and its content none to be drawn at.
		if (box.getClientRects().length === 0) {
			return;
		}
		var height = String(Math.max(0, contentHeight(box)));
		if (box.getAttribute(WHOLE) !== height) {
			box.setAttribute(WHOLE, height);
		}
	}

	var resizes = new ResizeObserver(function (entries) {
		entries.forEach(function (entry) {
			if (entry.target.isConnected) {
				measure(entry.target);
			} else {
				resizes.unobserve(entry.target);
			}
		});
	});

	// A percentage in the box's own `style` has no rule to put a twin in: one for all the
	// boxes with that percentage, by the mark's value.
	var ownParts = new Set();
	function ownPart(height) {
		if (!PERCENTAGE.test(height)) {
			return '';
		}
		if (!ownParts.has(height)) {
			ownParts.add(height);
			ownStyle.sheet.insertRule('[' + PART + '="' + height + '"] ' +
				'{ height: ' + partOf(height) + ' !important; }');
		}
		return height;
	}

	function mark(elements) {
		var wholes = new Map();
		elements.forEach(function (element) {
			var position = getComputedStyle(element).position;
			var found = position === 'absolute' || position === 'fixed' ? null : whole(element);
			wholes.set(element, found !== null && found.through ? found.box : null);
		});
		var boxes = new Set();
		wholes.forEach(function (box, element) {
			if (box === null) {
				element.removeAttribute(PART);
				return;
			}
			element.setAttribute(PART, ownPart(element.style.height));
			boxes.add(box);
		});
		// Outer ones first: the height of one inside may be a part of theirs.
		Array.from(boxes).sort(function (a, b) {
			return a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1;
		}).forEach(function (box) {
			measure(box);
			resizes.observe(box);
		});
	}

	// The boxes with a percentage height below a flex box, in and at each root. The flex
	// boxes are looked for first: they are few, and the rules with percentages many.
	function markIn(roots) {
		if (!sheets) {
			return;
		}
		var flex = flexes.join(', '), percentage = percentages.join(', ');
		var elements = new Set();
		function add(element) {
			elements.add(element);
		}
		roots.forEach(function (root) {
			if (!root.isConnected) {
				return;
			}
			var below = root.closest(flex) !== null;
			if ((below || root.hasAttribute(PART)) && root.matches(percentage)) {
				add(root);
			}
			// Marked ones too: what was a flex box may be none now.
			root.querySelectorAll('[' + PART + ']').forEach(add);
			var last = null;
			(below ? [root] : root.querySelectorAll(flex)).forEach(function (box) {
				if (last === null || !last.contains(box)) {
					last = box;
					box.querySelectorAll(percentage).forEach(add);
				}
			});
		});
		mark(elements);
	}

	// ---- Following the page. ----

	// What of a `style` changes where a percentage's search goes.
	var OWN = /(?:^|;)\s*(height|display|position|top|bottom)\s*:\s*([^;]*)/gi;
	function own(style) {
		var found = [], match;
		OWN.lastIndex = 0;
		while ((match = OWN.exec(style || '')) !== null) {
			// Only whether it has a height matters, not which: animations change that.
			var kind = /^(display|position)$/i.test(match[1]) || /%|auto/.test(match[2]) ? match[2] : 'set';
			found.push(match[1] + ':' + kind.trim());
		}
		return found.join(';');
	}

	var changes = new MutationObserver(function (records) {
		var roots = new Set();
		records.forEach(function (record) {
			if (record.type === 'childList') {
				record.addedNodes.forEach(function (node) {
					if (node.nodeType === Node.ELEMENT_NODE) {
						roots.add(node);
					}
				});
			} else if (record.attributeName === 'class' ||
				own(record.oldValue) !== own(record.target.getAttribute('style'))) {
				roots.add(record.target);
			}
		});
		markIn(roots);
	});

	function refresh() {
		if (readSheets() && document.body !== null) {
			markIn(new Set([document.body]));
		}
	}
	document.addEventListener('load', function (e) {
		if (e.target && (e.target.tagName === 'LINK' || e.target.tagName === 'STYLE')) {
			refresh();
		}
	}, true);
	document.addEventListener('DOMContentLoaded', function () {
		// Set on the children: the box's own height may be a part of another one's.
		ownStyle.textContent = '[' + WHOLE + '] { --bb-inside: attr(' + WHOLE + ' px); }\n' +
			'[' + WHOLE + '] > * { --bb-whole: var(--bb-inside); }';
		document.head.insertBefore(ownStyle, document.head.firstChild);
		refresh();
		changes.observe(document.documentElement, {
			childList: true, subtree: true, attributes: true, attributeOldValue: true,
			attributeFilter: ['class', 'style']
		});
	});
})();
