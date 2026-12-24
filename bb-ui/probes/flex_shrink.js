// How far flex items shrink below their content. ES5 only.
BbProbe.run = function () {
	var style = document.createElement('style');
	style.textContent =
		'.probe-shr { position: absolute; top: 0; left: 0; width: 400px; height: 300px; ' +
		'visibility: hidden; }\n' +
		'.probe-shr div { box-sizing: border-box; }\n.probe-shr .f { display: flex; }\n' +
		'.probe-shr .c { flex-direction: column; height: 200px; }\n.probe-shr .t { height: 150px; }\n' +
		'.probe-shr .tt { height: 300px; }\n.probe-shr .w { width: 300px; }\n' +
		'.probe-shr .ww { width: 600px; }\n' +
		'.probe-shr .ns { flex-shrink: 0; }\n.probe-shr .f1 { flex: 1; }\n' +
		'.probe-shr .o { overflow: hidden; }\n' +
		'.probe-shr .m { min-height: 40px; min-width: 50px; }\n' +
		'.probe-shr img { width: 300px; height: 150px; }\n';
	document.head.appendChild(style);
	var cases = {
		column: '<div class="f c"><div><div class="tt"></div></div></div>',
		columnTwo: '<div class="f c"><div class="t ns"></div><div><div class="t"></div></div></div>',
		columnSized: '<div class="f c"><div class="t"></div><div class="tt"></div></div>',
		columnMin: '<div class="f c"><div class="t ns"></div><div class="m">' +
			'<div class="tt"></div></div></div>',
		columnMinFull: '<div class="f c"><div class="ns tt"></div><div class="m">' +
			'<div class="tt"></div></div></div>',
		columnGrow: '<div class="f c"><div class="t"></div><div class="f1">' +
			'<div class="tt"></div></div></div>',
		columnClipped: '<div class="f c"><div class="t ns"></div><div class="o">' +
			'<div class="tt"></div></div></div>',
		columnImage: '<div class="f c"><img/><img/></div>',
		row: '<div class="f"><div><div class="ww t"></div></div></div>',
		rowTwo: '<div class="f"><div class="w ns t"></div><div><div class="w t"></div></div></div>',
		rowSized: '<div class="f"><div class="w t"><div class="w"></div></div>' +
			'<div class="w t"></div></div>',
		rowMin: '<div class="f"><div class="w ns t"></div><div class="m">' +
			'<div class="w t"></div></div></div>',
		rowGrow: '<div class="f"><div class="w ns t"></div><div class="f1">' +
			'<div class="w t"></div></div></div>',
		rowText: '<div class="f"><div class="w ns t"></div>' +
			'<div>unbreakableunbreakableunbreakable</div></div>',
		rowImage: '<div class="f"><img/><img/></div>'
	};
	var boxes = {};
	for (var name in cases) {
		var box = document.createElement('div');
		box.className = 'probe-shr';
		box.innerHTML = cases[name];
		document.body.appendChild(box);
		boxes[name] = box;
	}
	setTimeout(function () {
		var answers = {};
		for (var name in boxes) {
			answers[name] = Array.prototype.map.call(boxes[name].querySelectorAll('div, img'), function (e) {
				var r = e.getBoundingClientRect();
				return Math.round(r.width) + 'x' + Math.round(r.height);
			}).join(' ');
			document.body.removeChild(boxes[name]);
		}
		document.head.removeChild(style);
		BbProbe.send('sizes', JSON.stringify(answers));
		BbProbe.done();
	}, 1000);
};
