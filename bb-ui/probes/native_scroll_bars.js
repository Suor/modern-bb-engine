// How wide the browser's own scroll bars are, and a text area's built-in padding. ES5 only.
BbProbe.run = function () {
	var style = document.createElement('style');
	style.textContent =
		'.probe-bar { position: absolute; top: 0; left: 0; visibility: hidden; }\n' +
		'.probe-bar > * { box-sizing: border-box; width: 200px; height: 100px; border: 0; }\n' +
		'.probe-bar .s { overflow: scroll; }\n.probe-bar .a { overflow: auto; }\n' +
		'.probe-bar .y { overflow-x: hidden; overflow-y: scroll; }\n' +
		'.probe-bar .own::-webkit-scrollbar { width: 12px; height: 5px; }\n' +
		'.probe-bar .big { width: 400px; height: 300px; }\n.probe-bar .tall { height: 300px; }\n';
	document.head.appendChild(style);
	var cases = {
		scroll: '<div class="s"></div>',
		scrollFull: '<div class="s"><div class="big"></div></div>',
		autoEmpty: '<div class="a"></div>',
		autoTall: '<div class="a"><div class="tall"></div></div>',
		autoFull: '<div class="a"><div class="big"></div></div>',
		vertical: '<div class="y"><div class="tall"></div></div>',
		own: '<div class="s own"><div class="big"></div></div>',
		textArea: '<textarea></textarea>',
		textAreaScroll: '<textarea class="s"></textarea>',
		textAreaFull: '<textarea>1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16</textarea>'
	};
	var boxes = {};
	for (var name in cases) {
		var box = document.createElement('div');
		box.className = 'probe-bar';
		box.innerHTML = cases[name];
		document.body.appendChild(box);
		boxes[name] = box;
	}
	setTimeout(function () {
		var answers = {};
		for (var name in boxes) {
			var e = boxes[name].firstChild, s = getComputedStyle(e);
			answers[name] = (e.offsetWidth - e.clientWidth) + 'x' + (e.offsetHeight - e.clientHeight) +
				(e.tagName === 'TEXTAREA' ? ' padding ' + [s.paddingTop, s.paddingRight,
					s.paddingBottom, s.paddingLeft].join(' ') +
				' font ' + s.fontSize + '/' + s.lineHeight + ' ' + s.fontFamily : '');
			document.body.removeChild(boxes[name]);
		}
		document.head.removeChild(style);
		BbProbe.send('bars', JSON.stringify(answers));
		BbProbe.done();
	}, 1000);
};
