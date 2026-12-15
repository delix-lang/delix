use delix_interp::Interpreter;
use delix_parser::parse;

/// Run a program on a thread with a big stack; returns its output or the error message.
fn run_with(src: &str, input: &str) -> Result<String, String> {
    let src = src.to_string();
    let input = input.to_string();
    std::thread::Builder::new()
        .stack_size(128 * 1024 * 1024)
        .spawn(move || {
            let parsed = parse(&src);
            assert!(
                parsed.errors.is_empty(),
                "syntax errors: {:?}",
                parsed.errors
            );
            let mut it = Interpreter::capture(&input);
            match it.run(&parsed.program) {
                Ok(()) => Ok(it.output().to_string()),
                Err(e) => Err(format!("{}:{}: {}", e.span.line, e.span.col, e.message)),
            }
        })
        .unwrap()
        .join()
        .unwrap()
}

/// Programs that run fine must not be rejected by the static checks either.
fn assert_no_static_errors(src: &str) {
    let parsed = parse(src);
    let errors: Vec<String> = delix_sema::analyze(&parsed.program)
        .into_iter()
        .filter(|d| d.is_error())
        .map(|d| format!("{}:{}: {}", d.span.line, d.span.col, d.message))
        .collect();
    assert!(
        errors.is_empty(),
        "static errors in a valid program: {errors:?}\nprogram:\n{src}"
    );
}

fn run(src: &str) -> String {
    assert_no_static_errors(src);
    match run_with(src, "") {
        Ok(out) => out,
        Err(e) => panic!("runtime error: {e}\nprogram:\n{src}"),
    }
}

fn fails(src: &str) -> String {
    match run_with(src, "") {
        Ok(out) => panic!("expected an error, got output {out:?}"),
        Err(e) => e,
    }
}

// ---- values and arithmetic -----------------------------------------------------

#[test]
fn printing_and_basic_values() {
    assert_eq!(run("!print(1)"), "1\n");
    assert_eq!(run("!print(\"hi\", 2, true, none)"), "hi 2 true none\n");
    assert_eq!(run("!print()"), "\n");
    assert_eq!(run("!print(2.5)"), "2.5\n");
    assert_eq!(run("!print(3.0)"), "3.0\n");
}

#[test]
fn arithmetic() {
    assert_eq!(run("!print(1 + 2 * 3)"), "7\n");
    assert_eq!(run("!print((1 + 2) * 3)"), "9\n");
    assert_eq!(run("!print(7 / 2)"), "3.5\n");
    assert_eq!(run("!print(4 / 2)"), "2.0\n");
    assert_eq!(run("!print(7 div 2)"), "3\n");
    assert_eq!(run("!print(-7 div 2)"), "-4\n");
    assert_eq!(run("!print(7 % 3)"), "1\n");
    assert_eq!(run("!print(-7 % 3)"), "2\n");
    assert_eq!(run("!print(2 ** 10)"), "1024\n");
    assert_eq!(run("!print(2 ** -1)"), "0.5\n");
    assert_eq!(run("!print(1 + 2.5)"), "3.5\n");
    assert_eq!(run("!print(-(3))"), "-3\n");
    assert_eq!(run("!print(1_000 * 1_000)"), "1000000\n");
}

#[test]
fn arithmetic_errors() {
    assert!(fails("!print(1 / 0)").contains("division by zero"));
    assert!(fails("!print(1 % 0)").contains("division by zero"));
    assert!(fails("!print(9223372036854775807 + 1)").contains("overflow"));
    assert!(fails("!print(2 ** 100)").contains("overflow"));
    let e = fails("!print(\"a\" + 1)");
    assert!(e.contains("cannot use `+` with word and count"), "{e}");
    assert!(e.contains("!to(word, x)"), "{e}");
}

#[test]
fn strings() {
    assert_eq!(run("!print(\"a\" + \"b\")"), "ab\n");
    assert_eq!(
        run("$n <- 5\n!print(\"n = {$n}, next = {$n + 1}\")"),
        "n = 5, next = 6\n"
    );
    assert_eq!(run("!print(\"héllo\"[1])"), "é\n");
    assert_eq!(run("!print(\"hello\"[1..3])"), "el\n");
    assert_eq!(run("!print(\"hello\"[-1])"), "o\n");
    assert_eq!(run("!print(!len(\"سلام\"))"), "4\n");
    assert_eq!(
        run("$امتیاز <- 7\n!print(\"امتیاز: {$امتیاز}\")"),
        "امتیاز: 7\n"
    );
}

#[test]
fn comparison_and_logic() {
    assert_eq!(
        run("!print(1 < 2, 2 <= 2, 3 > 4, 1 == 1.0, 1 != 2)"),
        "true true false true true\n"
    );
    assert_eq!(run("!print(\"a\" < \"b\", \"x\" == \"x\")"), "true true\n");
    assert_eq!(
        run("!print(true and false, true or false, not true)"),
        "false true false\n"
    );
    assert_eq!(
        run("!print(3 in {1, 2, 3}, 5 in {1, 2}, \"ell\" in \"hello\", 2 in 1..3)"),
        "true false true true\n"
    );
    assert_eq!(run("!print({1, 2} == {1, 2}, {1} == {2})"), "true false\n");
    assert!(fails("!print(1 < \"a\")").contains("cannot compare count with word"));
}

#[test]
fn logic_short_circuits() {
    let src = "!task boom() -> flag [ !print(\"boom\")\n !give true ]\n!print(false and boom())\n!print(true or boom())";
    assert_eq!(run(src), "false\ntrue\n");
}

#[test]
fn conditions_must_be_flags() {
    assert!(fails("? (1) [ ]").contains("must be a flag"));
    assert!(fails("!print(not 1)").contains("`not` needs a flag"));
    assert!(fails("!print(1 and true)").contains("must be a flag"));
}

#[test]
fn coalesce_and_ternary() {
    assert_eq!(
        run("!print(none ?? 5, 3 ?? 5, none ?? none ?? 7)"),
        "5 3 7\n"
    );
    assert_eq!(
        run("$n <- 10\n!print(($n > 5) ? \"big\" : \"small\")"),
        "big\n"
    );
    assert_eq!(run("!print(false ? 1 : true ? 2 : 3)"), "2\n");
}

#[test]
fn is_checks_types() {
    assert_eq!(
        run("!print(1 is count, 1 is decimal, \"a\" is word, none is none, {1} is list)"),
        "true false true true true\n"
    );
    assert_eq!(
        run("!print(none is none, 3 is count, 3 is any)"),
        "true true true\n"
    );
    assert!(fails("!print(1 is Wat)").contains("unknown type"));
}

// ---- collections -----------------------------------------------------------------

#[test]
fn lists_ranges_and_indexing() {
    assert_eq!(
        run("$l <- {10, 20, 30}\n!print($l, $l[0], $l[-1], $l[1..3])"),
        "{10, 20, 30} 10 30 {20, 30}\n"
    );
    assert_eq!(run("!print({\"a\", 1, 2.5})"), "{\"a\", 1, 2.5}\n");
    assert_eq!(run("!print({}, !len({}))"), "{} 0\n");
    assert_eq!(run("!print(1..4, 1..=4, !len(1..=4))"), "1..4 1..5 4\n");
    assert_eq!(run("!print({1, 2} + {3})"), "{1, 2, 3}\n");
    assert_eq!(run("!print((1, 2), (5,), (1, 2)[0])"), "(1, 2) (5,) 1\n");
    assert_eq!(
        run("!print(!to(list, 1..4), !to(list, \"ab\"))"),
        "{1, 2, 3} {\"a\", \"b\"}\n"
    );
    assert_eq!(run("!print({1, 2, 3}[5..9], {1, 2, 3}[2..1])"), "{} {}\n");
}

#[test]
fn list_assignment_shares_the_list() {
    assert_eq!(
        run("$a <- {1, 2}\n$b <- $a\n$b[0] <- 99\n!print($a)"),
        "{99, 2}\n"
    );
    assert_eq!(run("$a <- {1, 2}\n$a[1] += 5\n!print($a)"), "{1, 7}\n");
}

#[test]
fn index_errors() {
    assert!(fails("!print({1, 2}[5])").contains("out of range"));
    assert!(fails("!print({1, 2}[\"a\"])").contains("must be a count"));
    assert!(fails("!print(5[0])").contains("cannot index"));
    assert!(fails("$a <- {1}\n$a[3] <- 1").contains("out of range"));
}

// ---- variables and scope ----------------------------------------------------------

#[test]
fn variables_and_assignment() {
    assert_eq!(run("$a <- 1\n$a <- $a + 1\n!print($a)"), "2\n");
    assert_eq!(
        run("$a <- 1\n$a += 4\n$a *= 3\n$a -= 1\n!print($a)"),
        "14\n"
    );
    assert_eq!(run("$a <- 10\n$a /= 4\n!print($a)"), "2.5\n");
    assert!(fails("!print($nope)").contains("unknown variable `$nope`"));
    assert!(fails("$a += 1").contains("unknown variable"));
}

#[test]
fn typed_and_fixed_variables() {
    assert_eq!(run("$n: count <- 5\n$n <- 6\n!print($n)"), "6\n");
    assert!(fails("$n: count <- \"x\"").contains("expected count, found word"));
    assert!(fails("$n: count <- 5\n$n <- \"x\"").contains("expected count, found word"));
    assert_eq!(run("$d: decimal <- 3\n!print($d)"), "3.0\n");
    assert_eq!(
        run("$m: count? <- none\n!print($m)\n$m <- 4\n!print($m)"),
        "none\n4\n"
    );
    assert!(fails("$m: count <- none").contains("expected count, found none"));
    assert_eq!(run("!fixed $PI <- 3.14\n!print($PI)"), "3.14\n");
    assert!(fails("!fixed $PI <- 3\n$PI <- 4").contains("fixed and cannot be changed"));
    assert!(fails("$a: count <- 1\n$a: count <- 2").contains("already declared"));
    assert_eq!(run("!live $n: count <- 1\n$n += 1\n!print($n)"), "2\n");
}

#[test]
fn block_scopes() {
    // an inner block changes an outer variable
    assert_eq!(run("$a <- 1\n? (true) [ $a <- 2 ]\n!print($a)"), "2\n");
    // a variable created inside a block disappears afterwards
    assert!(fails("? (true) [ $inner <- 1 ]\n!print($inner)").contains("unknown variable `$inner`"));
    // a typed declaration shadows the outer name
    assert_eq!(
        run("$a <- 1\n? (true) [\n $a: count <- 5\n !print($a)\n]\n!print($a)"),
        "5\n1\n"
    );
}

// ---- control flow -----------------------------------------------------------------

#[test]
fn if_elif_else() {
    let src = "!task f($n) [\n ? ($n > 0) [ !print(\"pos\") ] ?elif ($n < 0) [ !print(\"neg\") ] ?else [ !print(\"zero\") ]\n]\nf(1)\nf(-1)\nf(0)";
    assert_eq!(run(src), "pos\nneg\nzero\n");
}

#[test]
fn loops() {
    assert_eq!(run("!repeat(3) [ !print(\"x\") ]"), "x\nx\nx\n");
    assert_eq!(
        run("$i <- 0\n!while($i < 3) [\n !print($i)\n $i += 1\n]"),
        "0\n1\n2\n"
    );
    assert_eq!(run("!each($x in 1..=3) [ !print($x * $x) ]"), "1\n4\n9\n");
    assert_eq!(
        run("!each($i, $v in {\"a\", \"b\"}) [ !print(\"{$i}={$v}\") ]"),
        "0=a\n1=b\n"
    );
    assert_eq!(run("!each($c in \"hi\") [ !print($c) ]"), "h\ni\n");
    assert_eq!(run("!each($x in (7, 8)) [ !print($x) ]"), "7\n8\n");
    assert_eq!(
        run("!each($x in 5..2) [ !print($x) ]\n!print(\"done\")"),
        "done\n"
    );
    assert_eq!(run("!each($i in !range(3)) [ !print($i) ]"), "0\n1\n2\n");
}

#[test]
fn stop_and_skip() {
    assert_eq!(run("!each($x in 1..=10) [\n ? ($x % 2 == 0) [ !skip ]\n ? ($x > 6) [ !stop ]\n !print($x)\n]"), "1\n3\n5\n");
    assert_eq!(
        run("$i <- 0\n!while(true) [\n $i += 1\n ? ($i == 3) [ !stop ]\n]\n!print($i)"),
        "3\n"
    );
    assert!(fails("!stop").contains("only be used inside a loop"));
    assert!(fails("!skip").contains("only be used inside a loop"));
    assert!(fails("!give 1").contains("only be used inside a `!task`"));
}

#[test]
fn loop_errors() {
    assert!(fails("!repeat(-1) [ ]").contains("0 or more"));
    assert!(fails("!repeat(\"a\") [ ]").contains("needs a count"));
    assert!(fails("!each($x in 5) [ ]").contains("cannot walk over"));
}

#[test]
fn closures_capture_per_iteration_variables() {
    let src = "$fns <- {}\n$fns <- $fns + {$a -> $a}\n!each($i in 1..=3) [ !print(((($x) -> $x + 1))($i)) ]";
    assert_eq!(run(src), "2\n3\n4\n");
}

// ---- tasks ------------------------------------------------------------------------

#[test]
fn tasks_and_give() {
    assert_eq!(
        run("!task add($a: count, $b: count) -> count [ !give $a + $b ]\n!print(add(2, 3))"),
        "5\n"
    );
    assert_eq!(run("!task nothing() [ ]\n!print(nothing())"), "none\n");
    assert_eq!(run("!task early($n) [\n ? ($n > 1) [ !give \"big\" ]\n !give \"small\"\n]\n!print(early(5), early(0))"), "big small\n");
}

#[test]
fn tasks_can_be_used_before_they_are_declared() {
    assert_eq!(
        run("!print(later())\n!task later() -> word [ !give \"ok\" ]"),
        "ok\n"
    );
    let src = "!task is_even($n) -> flag [ ? ($n == 0) [ !give true ]\n !give is_odd($n - 1) ]\n!task is_odd($n) -> flag [ ? ($n == 0) [ !give false ]\n !give is_even($n - 1) ]\n!print(is_even(10), is_odd(7))";
    assert_eq!(run(src), "true true\n");
}

#[test]
fn recursion() {
    let fib = "!task fib($n: count) -> count [\n ? ($n < 2) [ !give $n ]\n !give fib($n - 1) + fib($n - 2)\n]\n!print(fib(20))";
    assert_eq!(run(fib), "6765\n");
    assert_eq!(run("!task fact($n) [ ? ($n <= 1) [ !give 1 ]\n !give $n * fact($n - 1) ]\n!print(fact(20))"), "2432902008176640000\n");
}

#[test]
fn endless_recursion_is_reported() {
    let e = fails("!task loop($n) [ loop($n + 1) ]\nloop(0)");
    assert!(e.contains("too many nested calls"), "{e}");
}

#[test]
fn default_named_and_variadic_arguments() {
    let src = "!task greet($name: word, $greeting: word = \"Hello\") -> word [ !give \"{$greeting}, {$name}!\" ]\n!print(greet(\"A\"))\n!print(greet(\"B\", \"Hi\"))\n!print(greet(\"C\", greeting: \"Yo\"))\n!print(greet(greeting: \"Hey\", name: \"D\"))";
    assert_eq!(run(src), "Hello, A!\nHi, B!\nYo, C!\nHey, D!\n");
    assert_eq!(
        run("!task add($a, $b = $a * 2) [ !give $a + $b ]\n!print(add(5))"),
        "15\n"
    );
    assert_eq!(run("!task total(...$nums) [\n $s <- 0\n !each($n in $nums) [ $s += $n ]\n !give $s\n]\n!print(total(1, 2, 3), total())"), "6 0\n");
    assert_eq!(
        run("!task f($first, ...$rest) [ !give !len($rest) ]\n!print(f(1, 2, 3))"),
        "2\n"
    );
}

#[test]
fn argument_errors() {
    assert!(fails("!task f($a) [ ]\nf()").contains("missing argument `a`"));
    assert!(fails("!task f($a) [ ]\nf(1, 2)").contains("more were given"));
    assert!(fails("!task f($a) [ ]\nf(1, a: 2)").contains("given twice"));
    assert!(fails("!task f($a) [ ]\nf(b: 2)").contains("no argument called `b`"));
    assert!(fails("!task f($a: count) [ ]\nf(\"x\")")
        .contains("argument `a` of `f`: expected count, found word"));
    assert!(fails("!task f() -> count [ !give \"x\" ]\nf()")
        .contains("should give a value: expected count"));
    assert!(fails("!task f() -> count [ ]\nf()").contains("expected count, found none"));
    assert!(fails("nope()").contains("unknown task `nope`"));
    assert!(fails("$a <- 1\n$a()").contains("cannot call a value of type count"));
}

#[test]
fn lambdas_and_closures() {
    assert_eq!(run("$double <- $x -> $x * 2\n!print($double(21))"), "42\n");
    assert_eq!(
        run("$add <- ($a, $b) -> $a + $b\n!print($add(1, 2))"),
        "3\n"
    );
    assert_eq!(run("$k <- () -> 7\n!print($k())"), "7\n");
    let counter = "!task make() [\n $n <- 0\n !give () -> [ $n ]\n]\n";
    let _ = counter;
    let src = "$base <- 10\n$addbase <- $x -> $x + $base\n$base <- 20\n!print($addbase(1))";
    assert_eq!(run(src), "21\n");
    let src = "!task make_adder($n) [ !give $x -> $x + $n ]\n$add5 <- make_adder(5)\n$add7 <- make_adder(7)\n!print($add5(1), $add7(1))";
    assert_eq!(run(src), "6 8\n");
}

#[test]
fn tasks_are_values() {
    let src =
        "!task twice($f, $x) [ !give $f($f($x)) ]\n$inc <- $n -> $n + 1\n!print(twice($inc, 5))";
    assert_eq!(run(src), "7\n");
    assert_eq!(
        run("!task hi() -> word [ !give \"hi\" ]\n!print(hi)"),
        "<task hi>\n"
    );
    assert_eq!(run("!print(($x -> $x))"), "<lambda>\n");
}

#[test]
fn pipes() {
    assert_eq!(run("!task inc($n) [ !give $n + 1 ]\n!task add($a, $b) [ !give $a + $b ]\n!print(1 |> inc() |> inc() |> add(10))"), "13\n");
    assert_eq!(
        run("!task inc($n) [ !give $n + 1 ]\n!print(5 |> inc)"),
        "6\n"
    );
    assert_eq!(run("$sq <- $x -> $x * $x\n!print(4 |> $sq)"), "16\n");
}

// ---- built-in commands --------------------------------------------------------------

#[test]
fn conversions_and_type() {
    assert_eq!(
        run("!print(!to(word, 12), !to(word, 2.5), !to(word, true))"),
        "12 2.5 true\n"
    );
    assert_eq!(
        run("!print(!to(count, \"42\"), !to(count, 3.9), !to(count, true))"),
        "42 3 1\n"
    );
    assert_eq!(
        run("!print(!to(decimal, 2), !to(decimal, \"1.5\"))"),
        "2.0 1.5\n"
    );
    assert_eq!(
        run("!print(!to(flag, \"true\"), !to(flag, 0), !to(flag, 5))"),
        "true false true\n"
    );
    assert_eq!(run("!print(!type(1), !type(1.5), !type(\"a\"), !type(true), !type(none), !type({1}), !type((1, 2)), !type(1..2))"), "count decimal word flag none list group range\n");
    assert!(
        fails("!print(!to(count, \"abc\"))").contains("cannot turn \"abc\" (word) into a count")
    );
    assert!(fails("!print(!to(wat, 1))").contains("cannot convert to `wat`"));
    assert!(fails("!print(!to(1, 1))").contains("type name"));
    assert!(fails("!nope()").contains("unknown command `!nope`"));
    assert!(fails("!len(1)").contains("needs a word, list or range"));
    assert!(fails("!print(a: 1)").contains("does not take named arguments"));
}

#[test]
fn input_reads_lines() {
    let src =
        "$name <- !input(\"Name? \")\n$age <- !to(count, !input())\n!print(\"{$name} is {$age}\")";
    assert_eq!(run_with(src, "Sara\n30\n").unwrap(), "Name? Sara is 30\n");
    assert_eq!(run_with("!print(\"[{!input()}]\")", "").unwrap(), "[]\n");
}

#[test]
fn range_command() {
    assert_eq!(run("!print(!range(3), !range(2, 5))"), "0..3 2..5\n");
    assert!(fails("!range()").contains("one or two counts"));
}

// ---- not yet supported ------------------------------------------------------------------

#[test]
fn unsupported_features_have_clear_messages() {
    assert!(fails("!match 1 [ _ => 1 ]").contains("`!match` is not supported yet (planned for M5)"));
    assert!(fails("!thing T [ ]").contains("planned for M6"));
    assert!(fails("*text(\"x\")").contains("planned for M9"));
    assert!(fails("!use std.math").contains("planned for M7"));
    assert!(fails("$m <- {\"a\": 1}").contains("maps is not supported yet"));
    assert!(fails("$l <- {1}\n$l.add(2)").contains("planned for M5"));
    assert!(fails("async !task f() [ ]").contains("`async` tasks"));
    assert!(fails("!try [ ] !finally [ ]").contains("planned for M6"));
}

#[test]
fn runtime_errors_point_at_the_right_line() {
    let e = fails("$a <- 1\n$b <- 2\n!print($a / 0)");
    assert!(e.starts_with("3:"), "{e}");
    let e = fails("!task f() [\n $x <- 1\n !print($y)\n]\nf()");
    assert!(e.starts_with("3:"), "{e}");
}

// ---- real programs ----------------------------------------------------------------------

#[test]
fn the_example_program_runs() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/run_me.dlx");
    let src = std::fs::read_to_string(path).unwrap();
    let out = run(&src);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "1");
    assert_eq!(lines[2], "Fizz");
    assert_eq!(lines[4], "Buzz");
    assert_eq!(lines[14], "FizzBuzz");
    assert!(out.contains("5! = 120"));
    assert!(out.contains("total: 60"));
    assert!(out.contains("Hello, Delix!"));
    assert!(out.contains("Salam, Sara!"));
    assert!(out.trim_end().ends_with("{50, 3, 8} 3 8"));
}

#[test]
fn bubble_sort_and_primes() {
    let src = "$a <- {5, 2, 9, 1, 7}\n$n <- !len($a)\n!repeat($n) [\n !each($i in 0..($n - 1)) [\n  ? ($a[$i] > $a[$i + 1]) [\n   $t <- $a[$i]\n   $a[$i] <- $a[$i + 1]\n   $a[$i + 1] <- $t\n  ]\n ]\n]\n!print($a)\n!task is_prime($n) -> flag [\n ? ($n < 2) [ !give false ]\n !each($d in 2..$n) [ ? ($n % $d == 0) [ !give false ] ]\n !give true\n]\n$found <- {}\n!each($k in 1..30) [ ? (is_prime($k)) [ $found <- $found + {$k} ] ]\n!print($found)";
    assert_eq!(
        run(src),
        "{1, 2, 5, 7, 9}\n{2, 3, 5, 7, 11, 13, 17, 19, 23, 29}\n"
    );
}

#[test]
fn typed_variadic_arguments_are_checked_one_by_one() {
    let ok = "!task total(...$nums: count) [\n $s <- 0\n !each($n in $nums) [ $s += $n ]\n !give $s\n]\n!print(total(1, 2, 3))";
    assert_eq!(run(ok), "6\n");
    let e = fails("!task total(...$nums: count) [ ]\ntotal(1, \"a\")");
    assert!(
        e.contains("argument `nums` of `total`: expected count, found word"),
        "{e}"
    );
}
