// What a table and its cells make of `float` and `display`, set inline and by a style sheet.
// The game's pages have no doctype. Ours fixes a style sheet once it's loaded, so the rules come
// first and are measured later. ES5 only.
BbProbe.run = function () {
	var styles = {
		none: '', floatLeft: 'float: left', floatRight: 'float: right', block: 'display: block',
		inline: 'display: inline', inlineBlock: 'display: inline-block',
		flex: 'display: flex',
		floatBlock: 'float: left; display: block', hidden: 'display: none',
		absolute: 'position: absolute', absoluteFloat: 'position: absolute; float: left'
	};
	var parts = ['table', 'td', 'th'];
	var answers = {};
	var box = document.createElement('div');
	box.style.cssText = 'position: absolute; top: 0; left: 0; width: 400px; font: 20px/20px Cinzel';
	document.body.appendChild(box);
	var sheet = document.createElement('style'), rules = '';
	for (var rule in styles) {
		rules += '.probed-' + rule + ' { ' + styles[rule] + ' }\n';
	}
	sheet.appendChild(document.createTextNode(rules));
	document.head.appendChild(sheet);
	function measure(name, part, rule, inline) {
		var attribute = function (tag) {
			return tag === part ? ' class="probed ' + rule + '" style="' + inline + '"' : '';
		};
		box.innerHTML = '<table' + attribute('table') + '><tr><td' + attribute('td') + '><div style="width: 40px; height: 20px"></div></td>' +
			'<th' + attribute('th') + '><div style="width: 40px; height: 20px"></div></th>' +
			'<td><div style="width: 40px; height: 60px"></div></td></tr></table>';
		var e = box.querySelector('.probed'), style = getComputedStyle(e);
		answers[name] = 'display ' + style.display + '; float ' + style['float'] + '; ' +
			e.offsetWidth + 'x' + e.offsetHeight;
	}
	setTimeout(function () {
		for (var i = 0; i < parts.length; i++) {
			for (var name in styles) {
				measure(parts[i] + ' ' + name, parts[i], 'probed-' + name, '');
				measure(parts[i] + ' inline ' + name, parts[i], '', styles[name]);
			}
		}
		document.body.removeChild(box);
		document.head.removeChild(sheet);
		BbProbe.send('cells', JSON.stringify(answers));
		BbProbe.done();
	}, 500);
};
