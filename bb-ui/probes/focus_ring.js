// Whether Coherent draws a ring around a focused element (menu mode, `--shots DIR`):
// a div, an input and a button, the one `BBFocus.show(id)` names focused. ES5 only.
var BBFocus = {
	show: function (id)
	{
		var tags = ['div', 'input', 'button'];
		for (var i = 0; i < tags.length; i++) {
			if (document.getElementById('bb-focus-' + tags[i])) continue;
			var e = document.createElement(tags[i]);
			e.id = 'bb-focus-' + tags[i];
			e.tabIndex = -1;
			e.style.cssText = 'position:absolute;z-index:99999;top:100px;width:80px;height:80px;' +
				'background:#444;left:' + (100 + 200 * i) + 'px';
			document.body.appendChild(e);
		}
		document.getElementById('bb-focus-' + id).focus();
	}
};
BBFocus.show('div');
