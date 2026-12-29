// A form control's built-in style by its kind, in a plain box and in one with a font of its
// own, what is inherited follows. ES5 only.
BbProbe.run = function () {
	var cases = {
		input: '<input value="57">', text: '<input type="text" value="57">',
		password: '<input type="password" value="57">', number: '<input type="number" value="57">',
		search: '<input type="search" value="57">',
		inputButton: '<input type="button" value="57">', submit: '<input type="submit" value="57">',
		button: '<button>57</button>', select: '<select><option>57</option></select>',
		selectList: '<select size="3"><option>57</option></select>',
		textArea: '<textarea>57</textarea>', checkbox: '<input type="checkbox">',
		radio: '<input type="radio">', range: '<input type="range">',
		sized: '<input type="text" value="57" style="font-size: 20px">',
		boxed: '<input type="text" value="57" style="width: 100px; height: 28px">'
	};
	var props = ['fontFamily', 'fontSize', 'fontWeight', 'fontStyle', 'lineHeight', 'textAlign', 'color',
		'backgroundColor', 'borderTopWidth', 'borderTopStyle', 'borderTopColor',
		'paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft',
		'boxSizing', 'textIndent', 'cursor'];
	// Computed ones are named in the original
	var weights = {'400': 'normal', '700': 'bold'};
	var fonts = {plain: '20px Cinzel', styled: 'italic bold 30px/50px Cinzel'};
	var answers = {}, sizes = {};
	var box = document.createElement('div');
	document.body.appendChild(box);
	for (var font in fonts) {
		box.style.cssText = 'position: absolute; top: 0; left: 0; color: rgb(1, 2, 3); ' +
			'text-align: right; font: ' + fonts[font];
		for (var name in cases) {
			box.innerHTML = cases[name];
			var e = box.firstChild, style = getComputedStyle(e);
			sizes[font + ' ' + name] = e.offsetWidth + 'x' + e.offsetHeight;
			answers[font + ' ' + name] =
				props.map(function (p) { return p + ' ' + (weights[style[p]] || style[p]); }).join('; ');
		}
	}
	document.body.removeChild(box);
	BbProbe.send('controls', JSON.stringify(answers));
	BbProbe.send('sizes', JSON.stringify(sizes));
	BbProbe.done();
};
