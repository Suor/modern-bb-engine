// Percentages of height below boxes with no height of their own, flex boxes among them:
// what they are a part of. Blazing Deserts+ 0.12 builds its arena window on it.
BbProbe.run = function () {
	var style = document.createElement('style');
	style.textContent =
		'.probe-pct { position: absolute; top: 0; left: 0; width: 400px; height: 300px; ' +
		'visibility: hidden; }\n' +
		'.probe-pct div { box-sizing: border-box; }\n' +
		'.probe-pct .f { display: flex; }\n.probe-pct .c { flex-direction: column; }\n' +
		'.probe-pct .if { display: inline-flex; }\n' +
		'.probe-pct .p { height: 100%; }\n.probe-pct .h { height: 50%; }\n' +
		'.probe-pct .t { height: 20px; }\n.probe-pct .pad { padding: 10px 0; }\n' +
		'.probe-pct .d { height: 200px; }\n.probe-pct .m { min-height: 80px; }\n' +
		'.probe-pct .ns { flex-shrink: 0; }\n.probe-pct .g { flex-grow: 1; }\n' +
		'.probe-pct .r { position: relative; }\n.probe-pct .a { position: absolute; }\n' +
		'.probe-pct .s { align-items: flex-start; }\n.probe-pct .mg { margin-top: 10px; }\n' +
		'.probe-pct .minp { min-height: 50%; }\n.probe-pct .maxp { max-height: 10%; }\n' +
		'.probe-pct .tb { top: 50px; bottom: 50px; }\n' +
		'.probe-pct .cell { display: table-cell; height: 100px; }\n' +
		'.probe-pct .o { overflow: hidden; }\n';
	document.head.appendChild(style);
	// Every div's height, in document order
	var cases = {
		block: '<div><div class="p"></div></div>',
		flex: '<div class="f"><div class="p"></div></div>',
		flexHalf: '<div class="f"><div class="h"></div></div>',
		flexStart: '<div class="f s"><div class="h"></div></div>',
		flexTwo: '<div class="f"><div class="h"></div><div class="t"></div><div></div></div>',
		flexPadded: '<div class="f pad"><div class="p"></div></div>',
		itemPadded: '<div class="f"><div class="p pad"><div class="p"></div></div></div>',
		column: '<div class="f c"><div class="p"></div></div>',
		columnTwo: '<div class="f c"><div class="h"></div><div class="h"></div>' +
			'<div class="t"></div></div>',
		inlineFlex: '<div class="if"><div class="p"></div></div>',
		flexInFlex: '<div class="f"><div class="f"><div class="h"></div></div></div>',
		flexInBlock: '<div><div class="f"><div class="h"></div></div></div>',
		item: '<div class="f"><div><div class="p"></div></div></div>',
		itemHalf: '<div class="f"><div><div class="h"></div></div><div class="t"></div></div>',
		tallItem: '<div class="f d"><div><div class="p"></div></div></div>',
		tallItemHalf: '<div class="f d"><div><div class="h"></div></div></div>',
		tallItemPadded: '<div class="f d"><div class="pad"><div class="p"></div></div></div>',
		tallItemStart: '<div class="f d s"><div><div class="h"></div></div></div>',
		tallColumn: '<div class="f c d"><div class="t ns"></div><div class="mg">' +
			'<div class="p"></div></div></div>',
		tallColumnHalf: '<div class="f c d"><div class="t"></div><div><div class="h"></div></div></div>',
		tallColumnGrow: '<div class="f c d"><div class="t"></div><div class="g">' +
			'<div class="h"></div></div></div>',
		columnInRow: '<div class="f c d"><div class="f m ns"><div class="f c">' +
			'<div class="t ns"></div><div class="f c"><div class="p"></div></div></div>' +
			'</div><div><div class="p"></div></div></div>',
		minItem: '<div class="f"><div class="m"><div class="h"></div></div></div>',
		relativeItem: '<div class="f"><div class="r"><div class="h"></div></div></div>',
		absoluteItem: '<div class="f"><div class="a"><div class="h"></div></div></div>',
		absoluteInFlex: '<div class="f r d"><div><div class="a h"></div></div></div>',
		minPercent: '<div class="f"><div class="minp"></div></div>',
		maxPercent: '<div class="f"><div class="d maxp"></div></div>',
		maxPercentBlock: '<div><div class="d maxp"></div></div>',
		minPercentBlock: '<div><div class="minp"></div></div>',
		absoluteTopBottom: '<div class="a tb"><div class="f"><div class="h"></div></div></div>',
		absoluteAuto: '<div class="a"><div class="f"><div class="h"></div></div></div>',
		percentInAuto: '<div class="a"><div class="h"><div class="f"><div class="h">' +
			'</div></div></div></div>',
		nested: '<div class="f"><div class="h"><div class="f"><div><div class="h"></div>' +
			'</div></div></div></div>',
		cell: '<div class="cell"><div class="f"><div class="h"></div></div></div>',
		inlineStyle: '<div class="f"><div style="height: 50%"></div></div>',
		clipped: '<div class="f o"><div class="h"></div></div>'
	};
	var boxes = {};
	for (var name in cases) {
		var box = document.createElement('div');
		box.className = 'probe-pct';
		box.innerHTML = cases[name];
		document.body.appendChild(box);
		boxes[name] = box;
	}
	setTimeout(function () {
		var answers = { mode: document.compatMode };
		for (var name in boxes) {
			answers[name] = Array.prototype.map.call(boxes[name].querySelectorAll('div'), function (e) {
				return Math.round(e.getBoundingClientRect().height);
			}).join(' ');
			document.body.removeChild(boxes[name]);
		}
		document.head.removeChild(style);
		BbProbe.send('heights', JSON.stringify(answers));
		BbProbe.done();
	}, 1000);
};
