// What a table and its cells make of `float` and `display`, set inline and by a style sheet.
// The game's pages have no doctype. ES5 only.
BbProbe.run = function () {
	var styles = {
		none: '', floatLeft: 'float: left', floatRight: 'float: right', block: 'display: block',
		inline: 'display: inline', inlineBlock: 'display: inline-block',
		floatBlock: 'float: left; display: block', hidden: 'display: none',
		absolute: 'position: absolute', absoluteFloat: 'position: absolute; float: left'
	};
	var parts = ['table', 'td', 'th'];
	var answers = {};
	var box = document.createElement('div');
	box.style.cssText = 'position: absolute; top: 0; left: 0; width: 400px; font: 20px/20px Cinzel';
	document.body.appendChild(box);
	function measure(name, part, rule, inline) {
		var attribute = function (tag) {
			return tag === part ? ' class="probed" style="' + inline + '"' : '';
		};
		box.innerHTML = '<style>.probed { ' + rule + ' }</style>' +
			'<table' + attribute('table') + '><tr><td' + attribute('td') + '><div style="width: 40px; height: 20px"></div></td>' +
			'<th' + attribute('th') + '><div style="width: 40px; height: 20px"></div></th>' +
			'<td><div style="width: 40px; height: 60px"></div></td></tr></table>';
		var e = box.querySelector('.probed'), style = getComputedStyle(e);
		answers[name] = 'display ' + style.display + '; float ' + style['float'] + '; ' +
			e.offsetWidth + 'x' + e.offsetHeight;
	}
	for (var i = 0; i < parts.length; i++) {
		for (var name in styles) {
			measure(parts[i] + ' ' + name, parts[i], styles[name], '');
			measure(parts[i] + ' inline ' + name, parts[i], '', styles[name]);
		}
	}
	document.body.removeChild(box);
	BbProbe.send('cells', JSON.stringify(answers));
	BbProbe.done();
};
