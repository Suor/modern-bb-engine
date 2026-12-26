this.visibility_state <- this.inherit("scripts/states/state", {
	m = {},
	function onInit() { ::__stateVis.hook("onInit", this); }
	function onShow() { ::__stateVis.hook("onShow", this); }
	function onHide() { ::__stateVis.hook("onHide", this); }
	function onFinish() { ::__stateVis.hook("onFinish", this); }
});
