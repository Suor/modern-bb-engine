// Percentage widths and heights of table parts, declared in a style sheet: of the columns
// (`<col>`) and cells of a fixed and an automatic table, and of elements displayed as
// cells. ES5 only.
//
// Measured a moment after they are placed (our host rewrites style sheets as they
// arrive). The original's answers are `tests/goldens/column_widths.json`; the `ui_parity`
// test runs this file in our page, with a stand-in `BbProbe`, and compares.
BbProbe.run = function ()
{
	var css = '.probe-cols table { width: 1000px; border-collapse: collapse; }\n' +
		'.probe-cols td, .probe-cols th { padding: 0; }\n' +
		'.probe-cols .fixed { table-layout: fixed; }\n' +
		'.probe-cols .a { width: 4.5%; }\n.probe-cols .b { width: 62.5%; }\n' +
		'.probe-cols .c { width: 62.55%; }\n' +
		'.probe-cols .row { display: table; width: 1000px; }\n' +
		'.probe-cols .row div { display: table-cell; }\n' +
		'.probe-cols .tall { height: 101px; }\n.probe-cols .tall .h { height: 25%; }\n';
	var row = '<tr><td>x</td><td>y</td><td>z</td></tr>';
	var cases = [
		['fixedCols', '<table class="fixed">' +
			'<colgroup><col class="a"/><col class="b"/><col/></colgroup>' + row + '</table>', 'td'],
		['autoCols', '<table><colgroup><col class="a"/><col class="b"/><col/></colgroup>' + row + '</table>', 'td'],
		['fixedCells', '<table class="fixed"><tr><td class="a">x</td><td class="b">y</td><td>z</td></tr></table>', 'td'],
		['autoCells', '<table><tr><td class="a">x</td><td class="b">y</td><td>z</td></tr></table>', 'td'],
		['fractionCells', '<table><tr><td class="a">x</td><td class="c">y</td><td>z</td></tr></table>', 'td'],
		['headCells', '<table><tr><th class="a">x</th><th class="b">y</th><th>z</th></tr></table>', 'th'],
		['divCells', '<div class="row"><div class="a">x</div><div class="b">y</div><div>z</div></div>', '.row div'],
		['rowHeights', '<table class="tall"><tr class="h"><td>x</td></tr><tr><td>y</td></tr></table>', 'tr'],
		['cellHeights', '<table class="tall"><tr><td class="h">x</td></tr><tr><td>y</td></tr></table>', 'tr']];
	var sheet = document.createElement('style');
	sheet.textContent = css;
	document.head.appendChild(sheet);
	var host = document.createElement('div');
	host.className = 'probe-cols';
	host.setAttribute('style', 'position: absolute; left: 0; top: 0; width: 1000px');
	document.body.appendChild(host);
	for (var i = 0; i < cases.length; i++)
	{
		var box = document.createElement('div');
		box.innerHTML = cases[i][1];
		host.appendChild(box);
	}
	setTimeout(function ()
	{
		var columns = {};
		for (var c = 0; c < cases.length; c++)
		{
			var parts = host.children[c].querySelectorAll(cases[c][2]);
			var side = /Heights$/.test(cases[c][0]) ? 'offsetHeight' : 'offsetWidth';
			var sizes = [];
			for (var p = 0; p < parts.length; p++)
			{
				sizes.push(parts[p][side]);
			}
			columns[cases[c][0]] = sizes.join(' ');
		}
		document.body.removeChild(host);
		document.head.removeChild(sheet);
		BbProbe.send('columns', JSON.stringify(columns));
		BbProbe.done();
	}, 1000);
};
