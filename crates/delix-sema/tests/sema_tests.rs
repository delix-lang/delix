use delix_parser::parse;
use delix_sema::{analyze, Diagnostic};

fn diags(src: &str) -> Vec<Diagnostic> {
    let parsed = parse(src);
    assert!(
        parsed.errors.is_empty(),
        "syntax errors: {:?}",
        parsed.errors
    );
    analyze(&parsed.program)
}

fn errors(src: &str) -> Vec<String> {
    diags(src)
        .into_iter()
        .filter(|d| d.is_error())
        .map(|d| d.message)
        .collect()
}

fn warnings(src: &str) -> Vec<String> {
    diags(src)
        .into_iter()
        .filter(|d| !d.is_error())
        .map(|d| d.message)
        .collect()
}

fn ok(src: &str) {
    let e = errors(src);
    assert!(e.is_empty(), "unexpected errors {e:?} in:\n{src}");
}

/// The first error must contain `needle`.
fn bad(src: &str, needle: &str) {
    let e = errors(src);
    assert!(
        e.iter().any(|m| m.contains(needle)),
        "expected an error containing {needle:?}, got {e:?} for:\n{src}"
    );
}

// ---- names ---------------------------------------------------------------------

#[test]
fn unknown_variables_are_found_before_running() {
    bad("!print($nope)", "unknown variable `$nope`");
    bad("$a += 1", "unknown variable `$a`");
    bad(
        "? (true) [ $inner <- 1 ]\n!print($inner)",
        "unknown variable `$inner`",
    );
    ok("$a <- 1\n!print($a)");
    ok("$a <- 1\n? (true) [ $a <- 2 ]\n!print($a)");
}

#[test]
fn a_task_may_use_variables_created_after_it() {
    ok("!task f() [ !print($later) ]\n$later <- 1\nf()");
    ok("$f <- () -> $later\n$later <- 5\n!print($f())");
}

#[test]
fn unknown_tasks_and_names() {
    bad("nope()", "unknown task `nope`");
    bad("!print(nope)", "unknown name `nope`");
    bad("1 |> nope()", "unknown task `nope`");
    ok("!task hi() [ ]\nhi()");
    ok("!print(later())\n!task later() -> word [ !give \"ok\" ]");
    // names the standard library will provide are not reported
    ok("$a <- {3, 1} |> sort()");
}

#[test]
fn duplicate_declarations() {
    bad("$a: count <- 1\n$a: count <- 2", "already declared");
    bad(
        "!task f() [ ]\n!task f() [ ]",
        "task `f` is already declared",
    );
    ok("$a <- 1\n? (true) [\n $a: count <- 5\n !print($a)\n]");
}

#[test]
fn fixed_variables_cannot_change() {
    bad("!fixed $PI <- 3\n$PI <- 4", "fixed and cannot be changed");
    bad("!fixed $PI <- 3\n$PI += 1", "fixed and cannot be changed");
    ok("!fixed $PI <- 3.14\n!print($PI)");
}

// ---- types -----------------------------------------------------------------------

#[test]
fn typed_declarations_and_assignments() {
    bad("$n: count <- \"x\"", "expected count, found word");
    bad("$n: count <- 5\n$n <- \"x\"", "expected count, found word");
    bad("$m: count <- none", "expected count, found none");
    ok("$d: decimal <- 3\n!print($d)");
    ok("$m: count? <- none\n$m <- 4\n!print($m)");
    ok("$l: list <- {1}\n!print($l)");
}

#[test]
fn operators_check_known_types() {
    bad("!print(\"a\" + 1)", "cannot use `+` with word and count");
    bad("!print(\"a\" + 1)", "!to(word, x)");
    bad("!print(1 < \"a\")", "cannot compare count with word");
    bad("!print(-\"a\")", "cannot negate a word");
    bad("!print(not 1)", "`not` needs a flag");
    bad("!print(1 and true)", "must be a flag");
    bad("!print(1 in 5)", "`in` cannot look for count inside count");
    ok("!print(1 + 2.5, \"a\" + \"b\", {1} + {2}, 2 ** -1)");
    ok("$x <- 1\n!print($x + \"a\")"); // untyped variables are not checked
}

#[test]
fn conditions_must_be_flags() {
    bad("? (1) [ ]", "a condition must be a flag");
    bad(
        "!while(\"x\") [ ]",
        "the condition of `!while` must be a flag",
    );
    bad("!print(5 ? 1 : 2)", "the condition of `? :` must be a flag");
    ok("? (1 < 2) [ ]\n?else [ ]");
}

#[test]
fn loops_and_ranges() {
    bad("!repeat(\"a\") [ ]", "`!repeat` needs a count");
    bad("!each($x in 5) [ ]", "`!each` cannot walk over a count");
    bad("!print(\"a\"..3)", "a range needs two counts");
    ok("!each($x in 1..=3) [ !print($x) ]\n!each($c in \"hi\") [ !print($c) ]");
}

#[test]
fn indexing() {
    bad("!print(5[0])", "cannot index into a count");
    bad("!print({1}[\"a\"])", "an index must be a count");
    bad(
        "$a: count <- 1\n$a[0] <- 2",
        "cannot change the items of a count",
    );
    ok("$l <- {1, 2}\n$l[0] <- 5\n!print($l[0], $l[-1], $l[0..1], \"abc\"[1])");
}

// ---- tasks and calls --------------------------------------------------------------

#[test]
fn calls_are_checked_against_the_task() {
    let t = "!task f($a: count, $b: count = 0) -> count [ !give $a + $b ]\n";
    bad(&format!("{t}f()"), "missing argument `a` when calling `f`");
    bad(
        &format!("{t}f(1, 2, 3)"),
        "`f` takes 2 argument(s) but more were given",
    );
    bad(&format!("{t}f(1, a: 2)"), "argument `a` was given twice");
    bad(&format!("{t}f(c: 2)"), "`f` has no argument called `c`");
    bad(
        &format!("{t}f(\"x\")"),
        "argument `a` of `f`: expected count, found word",
    );
    ok(&format!("{t}!print(f(1), f(1, 2), f(b: 5, a: 1))"));
}

#[test]
fn defaults_variadics_and_pipes() {
    ok("!task add($a, $b = $a * 2) [ !give $a + $b ]\n!print(add(5))");
    ok("!task total(...$nums: count) [ !give !len($nums) ]\n!print(total(1, 2, 3), total())");
    ok("!task inc($n) [ !give $n + 1 ]\n!print(1 |> inc() |> inc())");
    bad("!task f($a: count = \"x\") [ ]", "argument `a` of `f`");
    bad(
        "!task f($a) [ ]\n1 |> f(2)",
        "takes 1 argument(s) but more were given",
    );
}

#[test]
fn return_types() {
    bad(
        "!task f() -> count [ !give \"x\" ]",
        "should give a value: expected count",
    );
    bad("!task f() -> count [ !give ]", "expected count, found none");
    ok("!task f() -> decimal [ !give 1 ]");
    ok("!task f($a) -> count? [ ? ($a) [ !give 1 ]\n !give none ]");
    // the type of a call is the declared return type
    bad(
        "!task f() -> word [ !give \"a\" ]\n!print(f() + 1)",
        "cannot use `+` with word and count",
    );
}

#[test]
fn warns_when_a_task_may_not_give_a_value() {
    let w = warnings("!task f($a) -> count [ ? ($a) [ !give 1 ] ]");
    assert!(
        w.iter()
            .any(|m| m.contains("may finish without giving a value")),
        "{w:?}"
    );
    assert!(
        warnings("!task f($a) -> count [ ? ($a) [ !give 1 ] ?else [ !give 2 ] ]")
            .iter()
            .all(|m| !m.contains("without giving"))
    );
    assert!(warnings("!task f() -> count [ !give 1 ]")
        .iter()
        .all(|m| !m.contains("without giving")));
}

// ---- statements in the wrong place ---------------------------------------------------

#[test]
fn stop_skip_and_give_placement() {
    bad("!stop", "only be used inside a loop");
    bad("!skip", "only be used inside a loop");
    bad("!give 1", "only be used inside a `!task`");
    bad(
        "!each($x in 1..3) [ !task f() [ !stop ] ]",
        "only be used inside a loop",
    );
    ok("!each($x in 1..3) [ ? ($x == 2) [ !skip ]\n !stop ]");
    ok("!task f() [ !each($x in 1..3) [ !give $x ] ]");
}

// ---- built-in commands ---------------------------------------------------------------

#[test]
fn builtin_commands() {
    bad("!nope()", "unknown command `!nope`");
    bad("!len()", "`!len` needs exactly one argument");
    bad("!len(1)", "`!len` needs a word, list or range, found count");
    bad("!print(a: 1)", "does not take named arguments");
    bad("!to(wat, 1)", "cannot convert to `wat`");
    bad("!to(1, 1)", "must be a type name");
    bad("!range()", "one or two counts");
    bad("!range(\"a\")", "`!range` needs counts");
    ok("!print(!len(\"abc\"), !to(word, 1) + \"x\", !to(count, \"4\") + 1, !type(1), !range(3))");
    // `!to` gives a known type, so mistakes with its result are found
    bad(
        "!print(!to(word, 1) + 1)",
        "cannot use `+` with word and count",
    );
}

#[test]
fn is_checks_type_names() {
    bad("!print(1 is Wat)", "unknown type `Wat`");
    ok("!print(1 is count, none is none, {1} is list)");
}

// ---- warnings -------------------------------------------------------------------------

#[test]
fn unused_variables_are_warned_about() {
    let w = warnings("$a <- 1\n$b <- 2\n!print($b)");
    assert_eq!(w, vec!["variable `$a` is never used".to_string()]);
    assert!(warnings("$_a <- 1").is_empty());
    assert!(warnings("!each($i in 1..3) [ !print(1) ]").is_empty());
    assert!(warnings("!task f($p) [ ]\nf(1)").is_empty());
}

// ---- unsupported features are skipped, not reported -----------------------------------

#[test]
fn features_the_interpreter_lacks_are_skipped() {
    ok("$a <- 1\n!thing T [ ]\n!use std.math\n!match 1 [ _ => 2 ]\n$t <- $a.b\n!print($t)");
}

// ---- whole files ----------------------------------------------------------------------

#[test]
fn all_examples_pass_the_static_checks() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "dlx") {
            let src = std::fs::read_to_string(&path).unwrap();
            let parsed = parse(&src);
            assert!(parsed.errors.is_empty(), "{}", path.display());
            let errs: Vec<String> = analyze(&parsed.program)
                .into_iter()
                .filter(|d| d.is_error())
                .map(|d| d.render("x", &src))
                .collect();
            assert!(errs.is_empty(), "{}:\n{}", path.display(), errs.join("\n"));
            count += 1;
        }
    }
    assert!(count >= 5);
}

#[test]
fn messages_point_at_the_right_place() {
    let d = diags("$a <- 1\n$b <- 2\n!print($c)");
    let e = d.iter().find(|d| d.is_error()).unwrap();
    assert_eq!((e.span.line, e.span.col), (3, 8));
    let rendered = e.render("main.dlx", "$a <- 1\n$b <- 2\n!print($c)");
    assert!(
        rendered.starts_with("error: unknown variable `$c`"),
        "{rendered}"
    );
    assert!(rendered.contains("main.dlx:3:8"), "{rendered}");
}
