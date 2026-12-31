//! `compilestring` keeps what it made of a text for the next time. Scripts must not be able
//! to tell: each call gives a closure of its own, by the constants of its time.

use crate::SQVM;

#[test]
fn the_same_text_compiles_as_if_anew() {
	let vm = SQVM::new(1024);
	vm.run_script(
		r#"
		local eq = function(got, want) { if (got != want) throw "got " + got + ", wanted " + want; };
		local make = @() compilestring("return function (a, b = 2) { return a + b; }");
		eq(make()()(1), 3);
		eq(make() == make(), false);
		eq(make()() == make()(), false);
		// A closure's own `this` and what a run left behind are not shared.
		local count = @(env) compilestring("this.n <- \"n\" in this ? this.n + 1 : 1; return this.n;").call(env);
		eq(count({}), 1);
		eq(count({}), 1);

		// A constant declared, declared again, and by a text compiled each time.
		local read = @() compilestring("return LIMIT;")();
		::LIMIT <- "global";
		eq(read(), "global");
		compilestring("const LIMIT = 1;");
		eq(read(), 1);
		eq(read(), 1);
		compilestring("const LIMIT = 2;");
		eq(read(), 2);
		compilestring("const LIMIT = 1;");
		eq(read(), 1);
		local pick = @() compilestring("return Kind.B;")();
		compilestring("enum Kind { A, B }");
		eq(pick(), 1);
		compilestring("enum Kind { B, A }");
		eq(pick(), 0);
		// The table itself, kept and changed later.
		local consts = getconsttable();
		eq(read(), 1);
		consts.LIMIT = 3;
		eq(read(), 3);
		consts.LIMIT = 4;
		eq(read(), 4);
		"#,
		"compiled",
	)
	.unwrap();
}

#[test]
fn a_garbage_collection_leaves_the_kept_code_whole() {
	let vm = SQVM::new(1024);
	vm.run_script(
		r#"
		local make = @(i) compilestring("return function () { return [" + i + ", \"text" + i + "\"]; }")()();
		// More texts than are kept.
		for (local i = 0; i < 1500; i++) {
			local at = i % 700, made = make(at);
			if (made[0] != at || made[1] != "text" + at) throw "wrong code for " + at;
			if (i % 100 == 0) collectgarbage();
		}
		"#,
		"collected",
	)
	.unwrap();
}

#[test]
fn the_stamp_moves_with_the_constants_alone() {
	let vm = SQVM::new(1024);
	let run = |src: &str| {
		let before = vm.consts_stamp();
		vm.run_script(src, "stamp").unwrap();
		vm.consts_stamp() == before
	};
	assert_eq!(run("local a = {}; a.b <- compilestring(\"return 1\")();"), true);
	assert_eq!(run("const A = 1;"), false);
	assert_eq!(run("enum E { A }"), false);
	assert_eq!(run("return A + E.A;"), true);
	assert_eq!(run("getconsttable();"), false);
	assert_eq!(vm.consts_stamp(), 0);
}
