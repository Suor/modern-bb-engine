//! `setdebughook` with a cheaper way to run Modern Hooks' hook. The VM calls a hook for
//! every call, return and line of script while it is set, all the time mods load, where
//! Modern Hooks' does nothing but at the return of a file's `main`:
//!
//! ```text
//! function( _eventType, _src, _line, _funcName ) { if (_eventType == 'r' && _funcName == "main") { … } }
//! ```
//!
//! A hook whose code shows that ([`only_main_returns`]) is called for those returns alone:
//! a native hook drops the other events. Any other hook is the VM's own business.

use std::collections::HashMap;
use std::ffi::{CStr, c_char};

use squirrel_sys::{HSQUIRRELVM, SQInteger};

use super::SQVM;
use crate::bytecode::{Code, Constant, FunctionProto, Op, decode};
use crate::{Retained, SqTable};

/// Where the registry keeps the hook the native one calls.
const KEY: &CStr = c"bb_debug_hook";
const KEY_STR: &str = "bb_debug_hook";

impl SQVM {
	/// Replace the base library's `setdebughook` (see the module notes).
	pub fn install_debug_hook_filter(&mut self) {
		self.register("setdebughook", |vm: &SQVM, hook: Retained| {
			let filtered = hook.0.write_closure(vm).is_ok_and(|bytes| decode(&bytes).is_ok_and(|proto| only_main_returns(&proto)));
			let mut registry = SqTable::registry(vm);
			if filtered {
				registry.set(KEY_STR, hook.0.clone());
				unsafe { squirrel_sys::sq_setnativedebughook(vm.as_ptr(), Some(on_event)) };
				return;
			}
			unsafe {
				let top = squirrel_sys::sq_gettop(vm.as_ptr());
				hook.0.push(vm);
				squirrel_sys::sq_setdebughook(vm.as_ptr());
				// It pops the hook it took; one that can't be a hook stays, and the old hook on.
				if squirrel_sys::sq_gettop(vm.as_ptr()) == top {
					registry.remove(KEY_STR);
				}
				squirrel_sys::sq_settop(vm.as_ptr(), top);
			}
		});
	}
}

/// The native hook: calls the script's one as the VM would, for a `main`'s return.
unsafe extern "C" fn on_event(v: HSQUIRRELVM, kind: SQInteger, source: *const c_char, line: SQInteger, name: *const c_char) {
	if kind != SQInteger::from(b'r') || name.is_null() || unsafe { CStr::from_ptr(name) } != c"main" {
		return;
	}
	unsafe {
		let top = squirrel_sys::sq_gettop(v);
		squirrel_sys::sq_pushregistrytable(v);
		squirrel_sys::sq_pushstring(v, KEY.as_ptr(), -1);
		if squirrel_sys::sq_rawget(v, -2) == 0 {
			squirrel_sys::sq_pushroottable(v);
			squirrel_sys::sq_pushinteger(v, kind);
			if source.is_null() {
				squirrel_sys::sq_pushnull(v);
			} else {
				squirrel_sys::sq_pushstring(v, source, -1);
			}
			squirrel_sys::sq_pushinteger(v, line);
			squirrel_sys::sq_pushstring(v, name, -1);
			// Its errors go nowhere, as from the VM's own call.
			squirrel_sys::sq_call(v, 5, 0, 0);
		}
		squirrel_sys::sq_settop(v, top);
	}
}

/// A register's value as far as [`returns_at_once`] follows it.
#[derive(Clone, PartialEq)]
enum Value {
	/// The `i`th parameter's, `this` being 0.
	Parameter(u8),
	Constant(Constant),
	Bool(bool),
}

/// Whether the hook `proto` does nothing unless it's told of a return (`'r'`) from a
/// function named `main`.
fn only_main_returns(proto: &FunctionProto) -> bool {
	if proto.parameters.len() != 5 || proto.generator || proto.var_params != 0 || !proto.default_params.is_empty() {
		return false;
	}
	let Ok(code) = Code::decode(proto) else { return false };
	let is_return = |v: &Constant| *v == Constant::Integer(i64::from(b'r'));
	let is_main = |v: &Constant| v.as_text().as_deref() == Some("main");
	// The two ways an event isn't one: of another kind, or of another function. The name
	// may be compared first, whatever the kind, so each is followed with the other open.
	returns_at_once(&code, |parameter, v| (parameter == 1 && is_return(v)).then_some(false))
		&& returns_at_once(&code, |parameter, v| match parameter {
			1 if is_return(v) => Some(true),
			4 if is_main(v) => Some(false),
			_ => None,
		})
}

/// Whether `code` returns having done nothing but compare parameters with constants, as
/// `equal` answers these; `None` from it is an answer not known, so "no".
fn returns_at_once(code: &Code, equal: impl Fn(u8, &Constant) -> Option<bool>) -> bool {
	let mut registers: HashMap<u8, Value> = (0..5).map(|i| (i, Value::Parameter(i))).collect();
	let mut at = 0;
	while let Some(instr) = code.get(at) {
		let mut next = at + 1;
		match instr.op {
			Op::Line => {}
			Op::Return => return true,
			Op::Load => {
				let Some(value) = code.literals.get(instr.arg1 as usize) else { return false };
				registers.insert(instr.arg0, Value::Constant(value.clone()));
			}
			Op::LoadInt => {
				registers.insert(instr.arg0, Value::Constant(Constant::Integer(i64::from(instr.arg1))));
			}
			Op::Move => {
				let Some(value) = u8::try_from(instr.arg1).ok().and_then(|r| registers.get(&r).cloned()) else { return false };
				registers.insert(instr.arg0, value);
			}
			Op::Eq => {
				let right = if instr.arg3 != 0 {
					code.literals.get(instr.arg1 as usize).cloned().map(Value::Constant)
				} else {
					u8::try_from(instr.arg1).ok().and_then(|r| registers.get(&r).cloned())
				};
				let answer = match (registers.get(&instr.arg2), right.as_ref()) {
					(Some(Value::Parameter(p)), Some(Value::Constant(c))) | (Some(Value::Constant(c)), Some(Value::Parameter(p))) => {
						equal(*p, c)
					}
					_ => None,
				};
				let Some(answer) = answer else { return false };
				registers.insert(instr.arg0, Value::Bool(answer));
			}
			Op::And | Op::Jz | Op::Jmp => {
				let tested = if instr.op == Op::And { instr.arg2 } else { instr.arg0 };
				let jumps = match (instr.op, registers.get(&tested)) {
					(Op::Jmp, _) => true,
					(_, Some(Value::Bool(value))) => !value,
					_ => return false,
				};
				if jumps {
					if instr.op == Op::And {
						registers.insert(instr.arg0, Value::Bool(false));
					}
					match instr.jump.and_then(|id| code.index_of(id)) {
						// Forward only, so this ends.
						Some(target) if target > at => next = target,
						_ => return false,
					}
				}
			}
			_ => return false,
		}
		at = next;
	}
	false
}

#[cfg(test)]
mod tests {
	use super::*;

	fn filtered(hook: &str) -> bool {
		let vm = SQVM::new(1024);
		let bytes = vm.compile(hook, "scripts/test.nut").expect("compiles").write_closure(&vm).expect("writes");
		only_main_returns(&decode(&bytes).unwrap().functions[0])
	}

	#[test]
	fn a_hook_that_only_acts_on_a_mains_return_is_known_by_its_code() {
		let on = |condition: &str| filtered(&format!("function hook(_type, _src, _line, _name) {{ if ({condition}) ::seen(_src); }}"));
		assert!(on("_type == 'r' && _name == \"main\""));
		assert!(filtered("function hook(t, s, l, n) {\n if (t == 'r')\n {\n if (n == \"main\") ::seen(s);\n }\n}"));
		assert!(!on("_type == 'r'"));
		assert!(!on("_name == \"main\""));
		assert!(!on("_type == 'c' && _name == \"main\""));
		assert!(!on("_type == 'r' && _name == \"other\""));
		assert!(!on("_type == 'r' || _name == \"main\""));
		assert!(!on("_type != 'r' && _name == \"main\""));
		assert!(!on("::count() && _type == 'r' && _name == \"main\""));
		assert!(!filtered("function hook(t, s, l, n) { ::seen(s); if (t == 'r' && n == \"main\") ::seen(s); }"));
		assert!(!filtered("function hook(t, s, l, n) { if (t == 'r' && n == \"main\") ::seen(s); else ::seen(l); }"));
		assert!(!filtered("function hook(t, s, l, n) { if (t == 'r' && n == \"main\") ::seen(s); ::seen(l); }"));
	}

	/// What a script's hook sees, and what `getstackinfos` finds from it, with the base
	/// library's `setdebughook` or ours.
	fn events(ours: bool, hook: &str) -> String {
		let mut vm = SQVM::new(1024);
		if ours {
			vm.install_debug_hook_filter();
		}
		vm.enable_debug_info(true);
		vm.run_script(
			&format!(
				r#"
				::log <- "";
				::env <- {{ mark = "env" }};
				local file = compilestring("local inFile = 5;\nlocal function f() {{ return 1; }}\nf();\nreturn 2;", "a/file.nut");
				::setdebughook((function(_type, _src, _line, _name) {{ {hook} }}).bindenv(::env));
				file();
				local co = newthread(file);
				co.call();
				::setdebughook(null);
				file();
				"#
			),
			"test",
		)
		.expect("runs");
		SqTable::root(&vm).get::<String>("log").expect("the log")
	}

	#[test]
	fn a_filtered_hook_sees_what_the_vms_own_shows_it() {
		let acts = r#"
			local locals = ::getstackinfos(2).locals;
			::log += this.mark + " " + _type + " " + _src + " " + _line + " " + _name + " " + ("inFile" in locals ? locals.inFile : "-") + "\n";
			if (_src == "a/file.nut") throw "an error in a hook goes nowhere";
		"#;
		let hook = format!("if (_type == 'r' && _name == \"main\") {{ {acts} }}");
		let seen = events(true, &hook);
		assert_eq!(seen, events(false, &hook));
		assert_eq!(seen, "env 114 a/file.nut 4 main 5\nenv 114 a/file.nut 4 main 5\n");
		let all = "::log += _type + \" \" + _line + \"\\n\";";
		assert_eq!(events(true, all), events(false, all));
	}

	#[test]
	fn a_value_that_is_no_hook_changes_nothing() {
		let mut vm = SQVM::new(1024);
		vm.install_debug_hook_filter();
		vm.run_script("local before = 1; ::setdebughook(5); ::setdebughook(\"x\"); ::setdebughook(null); assert(before == 1);", "test")
			.expect("runs");
	}
}
