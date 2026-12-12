use delix_ast::*;
use delix_parser::parse;

fn ok(src: &str) -> Program {
    let r = parse(src);
    assert!(
        r.errors.is_empty(),
        "unexpected errors for {src:?}: {:?}",
        r.errors
    );
    r.program
}

fn first(src: &str) -> StmtKind {
    ok(src).stmts.remove(0).kind
}

/// S-expression of a single expression statement.
fn ex(src: &str) -> String {
    match first(src) {
        StmtKind::Expr(e) => e.to_sexpr(),
        other => panic!("not an expression statement: {other:?}"),
    }
}

fn errs(src: &str) -> Vec<String> {
    parse(src).errors.into_iter().map(|e| e.message).collect()
}

// ---- expressions ---------------------------------------------------------

#[test]
fn arithmetic_precedence() {
    assert_eq!(ex("1 + 2 * 3"), "(+ 1 (* 2 3))");
    assert_eq!(ex("(1 + 2) * 3"), "(* (+ 1 2) 3)");
    assert_eq!(ex("1 - 2 - 3"), "(- (- 1 2) 3)");
    assert_eq!(ex("8 / 4 / 2"), "(/ (/ 8 4) 2)");
    assert_eq!(ex("7 % 3 + 1"), "(+ (% 7 3) 1)");
    assert_eq!(ex("7 div 2"), "(div 7 2)");
}

#[test]
fn power_is_right_associative_and_binds_tighter_than_negation() {
    assert_eq!(ex("2 ** 3 ** 2"), "(** 2 (** 3 2))");
    assert_eq!(ex("-2 ** 2"), "(neg (** 2 2))");
    assert_eq!(ex("-$a * 2"), "(* (neg $a) 2)");
}

#[test]
fn logic_and_comparison() {
    assert_eq!(ex("$a or $b and $c"), "(or $a (and $b $c))");
    assert_eq!(ex("not $a == $b"), "(not (== $a $b))");
    assert_eq!(ex("not $a and $b"), "(and (not $a) $b)");
    assert_eq!(ex("$a + 1 >= $b * 2"), "(>= (+ $a 1) (* $b 2))");
    assert_eq!(ex("3 in $list"), "(in 3 $list)");
    assert_eq!(ex("$x is word"), "(is $x word)");
    assert_eq!(ex("$x is list<count>"), "(is $x list<count>)");
}

#[test]
fn ranges() {
    assert_eq!(ex("1..5"), "(.. 1 5)");
    assert_eq!(ex("1..=$n + 1"), "(..= 1 (+ $n 1))");
}

#[test]
fn ternary_coalesce_and_pipe() {
    assert_eq!(ex("$a ? 1 : 2"), "(? $a 1 2)");
    assert_eq!(ex("$a ? 1 : $b ? 2 : 3"), "(? $a 1 (? $b 2 3))");
    assert_eq!(
        ex("($s > 10) ? \"hi\" : \"lo\""),
        "(? (> $s 10) \"hi\" \"lo\")"
    );
    assert_eq!(ex("$a ?? $b ?? 0"), "(?? $a (?? $b 0))");
    assert_eq!(ex("$a |> f() |> g(1)"), "(|> (|> $a (call f)) (call g 1))");
    assert_eq!(ex("$a ?? 1 + 2"), "(?? $a (+ 1 2))");
}

#[test]
fn literals() {
    assert_eq!(ex("true"), "true");
    assert_eq!(ex("none"), "none");
    assert_eq!(ex("2.5"), "2.5");
    assert_eq!(ex("500ms"), "500ms");
    assert_eq!(ex("50pct"), "50pct");
    assert_eq!(ex("#3978e8"), "#3978e8ff");
    assert_eq!(ex("\"hi\""), "\"hi\"");
}

#[test]
fn collections() {
    assert_eq!(ex("{}"), "(list)");
    assert_eq!(ex("{1, 2, 3}"), "(list 1 2 3)");
    assert_eq!(ex("{1, 2,}"), "(list 1 2)");
    assert_eq!(ex("{:}"), "(map)");
    assert_eq!(ex("{\"a\": 1, \"b\": 2}"), "(map \"a\":1 \"b\":2)");
    assert_eq!(ex("(1, 2)"), "(group 1 2)");
    assert_eq!(ex("()"), "(group)");
    assert_eq!(ex("{1,\n 2}"), "(list 1 2)");
}

#[test]
fn calls_members_and_indexing() {
    assert_eq!(ex("add(1, 2)"), "(call add 1 2)");
    assert_eq!(ex("add(b: 5, a: 1)"), "(call add b:5 a:1)");
    assert_eq!(ex("!call add(1, 2)"), "(call add 1 2)");
    assert_eq!(ex("$d.speak()"), "(call (. $d speak))");
    assert_eq!(ex("$a.b.c"), "(. (. $a b) c)");
    assert_eq!(ex("$a?.b"), "(?. $a b)");
    assert_eq!(ex("$l[0]"), "(index $l 0)");
    assert_eq!(ex("$l[-1]"), "(index $l (neg 1))");
    assert_eq!(ex("$l[1..3]"), "(index $l (.. 1 3))");
    assert_eq!(ex("$m[\"k\"][0]"), "(index (index $m \"k\") 0)");
    assert_eq!(ex("file.read(\"a\")"), "(call (. file read) \"a\")");
    assert_eq!(ex("$p with (x: 5.0)"), "(with $p x:5.0)");
    assert_eq!(ex("$label~ink"), "(~ $label ink)");
}

#[test]
fn chained_pipe_over_lines() {
    assert_eq!(
        ex("$n\n    |> filter($x -> $x > 3)\n    |> sort()"),
        "(|> (|> $n (call filter (lambda ($x) (> $x 3)))) (call sort))"
    );
}

#[test]
fn lambdas() {
    assert_eq!(ex("$x -> $x * 2"), "(lambda ($x) (* $x 2))");
    assert_eq!(ex("($a, $b) -> $a + $b"), "(lambda ($a $b) (+ $a $b))");
    assert_eq!(ex("() -> 1"), "(lambda () 1)");
    assert_eq!(ex("($a) -> $a"), "(lambda ($a) $a)");
    assert_eq!(ex("map($x -> $x + 1)"), "(call map (lambda ($x) (+ $x 1)))");
}

#[test]
fn commands_in_expressions() {
    assert_eq!(ex("!print(\"x\")"), "(!print \"x\")");
    assert_eq!(ex("!len($a) + 1"), "(+ (!len $a) 1)");
    assert_eq!(ex("!to(word, $n)"), "(!to word $n)");
    assert_eq!(ex("!new Dog(\"Rex\")"), "(new Dog \"Rex\")");
    assert_eq!(ex("!new Box<count>(1)"), "(new Box<count> 1)");
    assert_eq!(ex("!wait http.get($u)"), "(wait (call (. http get) $u))");
}

#[test]
fn string_interpolation_is_parsed() {
    assert_eq!(ex("\"a {$x + 1} b\""), "\"a {(+ $x 1)} b\"");
    assert_eq!(
        ex("\"{me.name} ({me.energy})\""),
        "\"{(. me name)} ({(. me energy)})\""
    );
    assert_eq!(ex("\"{f(\"q\")}\""), "\"{(call f \"q\")}\"");
}

#[test]
fn index_needs_no_space_but_block_needs_one() {
    // `$s [` starts the match block, `$l[0]` indexes.
    let src = "!match $s [\n _ => $l[0]\n]";
    ok(src);
    // With a space `[` is not an index, so this is a syntax error.
    assert!(errs("$a [0]")[0].contains("expected end of line"));
}

// ---- statements ----------------------------------------------------------

#[test]
fn assignments_and_declarations() {
    match first("$score <- 100") {
        StmtKind::Assign { target, op, value } => {
            assert_eq!(target.to_sexpr(), "$score");
            assert_eq!(op, AssignOp::Set);
            assert_eq!(value.to_sexpr(), "100");
        }
        other => panic!("{other:?}"),
    }
    match first("$n += 2") {
        StmtKind::Assign { op, .. } => assert_eq!(op, AssignOp::Add),
        other => panic!("{other:?}"),
    }
    match first("$name: word <- \"D\"") {
        StmtKind::VarDecl { mode, name, ty, .. } => {
            assert_eq!(mode, VarMode::Let);
            assert_eq!(name, "name");
            assert_eq!(ty.unwrap().to_text(), "word");
        }
        other => panic!("{other:?}"),
    }
    match first("!fixed $PI <- 3.14") {
        StmtKind::VarDecl { mode, .. } => assert_eq!(mode, VarMode::Fixed),
        other => panic!("{other:?}"),
    }
    match first("!live $n: count? <- none") {
        StmtKind::VarDecl { mode, ty, .. } => {
            assert_eq!(mode, VarMode::Live);
            assert_eq!(ty.unwrap().to_text(), "count?");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn assignment_targets() {
    for src in [
        "me.name <- 1",
        "Animal.total += 1",
        "$a[\"k\"] <- 2",
        "$label~ink <- #f00",
        "$a.b.c <- 1",
    ] {
        assert!(matches!(first(src), StmtKind::Assign { .. }), "{src}");
    }
    assert!(errs("1 <- 2")[0].contains("cannot assign"));
    assert!(errs("f() <- 2")[0].contains("cannot assign"));
}

#[test]
fn if_elif_else() {
    let src = "? ($a > 1) [\n !print(1)\n] ?elif ($a > 0) [\n !print(2)\n] ?else [\n !print(3)\n]";
    match first(src) {
        StmtKind::If {
            branches,
            else_block,
        } => {
            assert_eq!(branches.len(), 2);
            assert!(else_block.is_some());
            assert_eq!(branches[0].0.to_sexpr(), "(> $a 1)");
        }
        other => panic!("{other:?}"),
    }
    // else on its own line also works
    let r = ok("? ($a) [ ]\n?else [ ]\n$b <- 1");
    assert_eq!(r.stmts.len(), 2);
    // no else: following statement is separate
    assert_eq!(ok("? ($a) [ ]\n$b <- 1").stmts.len(), 2);
}

#[test]
fn loops() {
    assert!(matches!(
        first("!repeat(3) [ !stop ]"),
        StmtKind::Repeat { .. }
    ));
    assert!(matches!(
        first("!while($x < 10) [ $x += 1 ]"),
        StmtKind::While { .. }
    ));
    match first("!each($x in 1..=5) [ !skip ]") {
        StmtKind::Each {
            index, item, iter, ..
        } => {
            assert_eq!(index, None);
            assert_eq!(item, "x");
            assert_eq!(iter.to_sexpr(), "(..= 1 5)");
        }
        other => panic!("{other:?}"),
    }
    match first("!each($i, $v in $list) [ ]") {
        StmtKind::Each { index, item, .. } => {
            assert_eq!(index.as_deref(), Some("i"));
            assert_eq!(item, "v");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn match_statement_and_patterns() {
    let src = "$t <- !match $n [\n 0 => \"zero\"\n 1..=9 => \"small\"\n $x when $x % 2 == 0 => \"even\"\n word $w => $w\n Circle($r) => $r\n Empty => 0\n ($a, $b) => $a\n -1 => 1\n _ => \"other\"\n]";
    match first(src) {
        StmtKind::Assign { value, .. } => match value.kind {
            ExprKind::Match { arms, .. } => {
                assert_eq!(arms.len(), 9);
                assert!(matches!(arms[0].pattern, Pattern::Literal(_)));
                assert!(matches!(
                    arms[1].pattern,
                    Pattern::Range {
                        inclusive: true,
                        ..
                    }
                ));
                assert!(matches!(&arms[2].pattern, Pattern::Bind(n) if n == "x"));
                assert!(arms[2].guard.is_some());
                assert!(
                    matches!(&arms[3].pattern, Pattern::Typed { ty, name } if ty == "word" && name == "w")
                );
                assert!(
                    matches!(&arms[4].pattern, Pattern::Variant { name, args } if name == "Circle" && args.len() == 1)
                );
                assert!(
                    matches!(&arms[5].pattern, Pattern::Variant { name, args } if name == "Empty" && args.is_empty())
                );
                assert!(matches!(&arms[6].pattern, Pattern::Group(g) if g.len() == 2));
                assert!(matches!(arms[7].pattern, Pattern::Literal(_)));
                assert!(matches!(arms[8].pattern, Pattern::Wild));
            }
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

#[test]
fn match_arm_with_block_body() {
    let src = "!match $x [\n 1 => [\n !print(\"one\")\n !print(\"!\")\n ]\n _ => !print(\"x\")\n]";
    match first(src) {
        StmtKind::Expr(Expr {
            kind: ExprKind::Match { arms, .. },
            ..
        }) => {
            assert!(matches!(&arms[0].body, ArmBody::Block(b) if b.stmts.len() == 2));
            assert!(matches!(arms[1].body, ArmBody::Expr(_)));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn try_catch_finally_and_fail() {
    let src = "!try [\n $a <- 1\n] !catch($e: FileError) [\n !print(1)\n] !catch($e: Error) [ ] !finally [\n !print(2)\n]";
    match first(src) {
        StmtKind::Try {
            catches, finally, ..
        } => {
            assert_eq!(catches.len(), 2);
            assert_eq!(catches[0].ty.name, "FileError");
            assert!(finally.is_some());
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(first("!fail Error(\"x\")"), StmtKind::Fail(_)));
    assert!(errs("!try [ ]")[0].contains("needs at least one"));
    assert!(errs("!catch($e: Error) [ ]")[0].contains("must directly follow"));
}

#[test]
fn spawn_timers_open_close_give() {
    assert!(matches!(first("!spawn [ ]"), StmtKind::Spawn(_)));
    assert!(matches!(
        first("!after(500ms) [ ]"),
        StmtKind::Timer {
            repeating: false,
            ..
        }
    ));
    assert!(matches!(
        first("!every(1s) [ ]"),
        StmtKind::Timer {
            repeating: true,
            ..
        }
    ));
    assert!(matches!(first("!open(\"Settings\")"), StmtKind::Open(_)));
    assert!(matches!(first("!close(\"Settings\")"), StmtKind::Close(_)));
    assert!(matches!(first("!give"), StmtKind::Give(None)));
    assert!(matches!(first("!give 1 + 2"), StmtKind::Give(Some(_))));
}

#[test]
fn use_statements() {
    assert_eq!(
        first("!use std.math"),
        StmtKind::Use(UsePath::Module(vec!["std".into(), "math".into()]))
    );
    assert_eq!(
        first("!use \"other.dlx\""),
        StmtKind::Use(UsePath::File("other.dlx".into()))
    );
}

#[test]
fn doc_comments_attach_to_the_next_statement() {
    let p = ok("/// first\n/// second\n$a <- 1\n$b <- 2");
    assert_eq!(p.stmts[0].docs, vec!["first", "second"]);
    assert!(p.stmts[1].docs.is_empty());
}

// ---- declarations --------------------------------------------------------

#[test]
fn tasks() {
    match first("!task add($a: count, $b: count = 0) -> count [\n !give $a + $b\n]") {
        StmtKind::Task(t) => {
            assert_eq!(t.name, "add");
            let params = t.params.unwrap();
            assert_eq!(params.len(), 2);
            assert_eq!(params[1].default.as_ref().unwrap().to_sexpr(), "0");
            assert_eq!(t.ret.unwrap().to_text(), "count");
            assert_eq!(t.body.unwrap().stmts.len(), 1);
        }
        other => panic!("{other:?}"),
    }
    match first("!task first<T>($items: list<T>) -> T? [ ]") {
        StmtKind::Task(t) => {
            assert_eq!(t.generics, vec!["T"]);
            assert_eq!(t.ret.unwrap().to_text(), "T?");
            assert_eq!(
                t.params.unwrap()[0].ty.as_ref().unwrap().to_text(),
                "list<T>"
            );
        }
        other => panic!("{other:?}"),
    }
    match first("!task total(...$nums: count) [ ]") {
        StmtKind::Task(t) => assert!(t.params.unwrap()[0].variadic),
        other => panic!("{other:?}"),
    }
    match first("async !task load() -> word [ ]") {
        StmtKind::Task(t) => assert!(t.modifiers.is_async),
        other => panic!("{other:?}"),
    }
    match first("!task hello") {
        StmtKind::Task(t) => assert!(t.params.is_none() && t.body.is_none()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn things_rules_records_choices() {
    let src = "!thing Dog : Animal, Speaker [\n    $name: word\n    hidden $energy: count <- 10\n    shared $total <- 0\n    !init($name: word) [ base.init($name) ]\n    over !task speak() -> word [ !give \"Woof\" ]\n    !task info -> word [ !give me.name ]\n]";
    match first(src) {
        StmtKind::Thing(t) => {
            assert_eq!(t.bases.len(), 2);
            assert_eq!(t.members.len(), 6);
            assert!(matches!(&t.members[1], Member::Field { modifiers, .. } if modifiers.hidden));
            assert!(matches!(&t.members[2], Member::Field { modifiers, .. } if modifiers.shared));
            assert!(matches!(&t.members[3], Member::Init { .. }));
            assert!(matches!(&t.members[4], Member::Task(t) if t.modifiers.over));
            assert!(matches!(&t.members[5], Member::Task(t) if t.params.is_none()));
        }
        other => panic!("{other:?}"),
    }
    match first("!rule Speaker [\n !task speak() -> word\n !task quiet()\n]") {
        StmtKind::Rule(r) => {
            assert_eq!(r.signatures.len(), 2);
            assert!(r.signatures[0].body.is_none());
        }
        other => panic!("{other:?}"),
    }
    match first("!record Point($x: decimal, $y: decimal)") {
        StmtKind::Record(r) => assert_eq!(r.fields.len(), 2),
        other => panic!("{other:?}"),
    }
    match first("!choice Shape [\n Circle($r: decimal)\n Rect($w: decimal, $h: decimal)\n Empty\n]")
    {
        StmtKind::Choice(c) => {
            assert_eq!(c.variants.len(), 3);
            assert!(c.variants[2].fields.is_empty());
        }
        other => panic!("{other:?}"),
    }
}

// ---- graphics ------------------------------------------------------------

#[test]
fn elements_with_all_parts() {
    let src = "*text(\"Hi {$n}\") as $label @ (40, 50)\n    ~font(32)\n    ~ink(#ffffff)\n    => click [ $n += 1 ]";
    match first(src) {
        StmtKind::Element(e) => {
            assert_eq!(e.name, "text");
            assert_eq!(e.args.len(), 1);
            assert_eq!(e.alias.as_deref(), Some("label"));
            assert!(
                matches!(&e.position, Some(Position::At(x, y)) if x.to_sexpr() == "40" && y.to_sexpr() == "50")
            );
            assert_eq!(e.props.len(), 2);
            assert_eq!(e.props[0].name, "font");
            assert_eq!(e.events.len(), 1);
            assert_eq!(e.events[0].name, "click");
            assert!(e.children.is_none());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn element_children_anchors_and_event_args() {
    let src = "*column ~pad(24) ~gap(16) [\n *rectangle @ center\n *circle @ top-left\n *button(\"x\") => key(\"space\") [ ]\n *Counter(5)\n]";
    match first(src) {
        StmtKind::Element(e) => {
            assert_eq!(e.props.len(), 2);
            let kids = e.children.unwrap().stmts;
            assert_eq!(kids.len(), 4);
            let StmtKind::Element(a) = &kids[0].kind else {
                panic!()
            };
            assert!(matches!(&a.position, Some(Position::Anchor(n)) if n == "center"));
            let StmtKind::Element(b) = &kids[1].kind else {
                panic!()
            };
            assert!(matches!(&b.position, Some(Position::Anchor(n)) if n == "top-left"));
            let StmtKind::Element(c) = &kids[2].kind else {
                panic!()
            };
            assert_eq!(c.events[0].args.len(), 1);
            let StmtKind::Element(d) = &kids[3].kind else {
                panic!()
            };
            assert_eq!(d.name, "Counter");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn multiplication_vs_element() {
    assert_eq!(ex("$a * $b"), "(* $a $b)");
    let p = ok("$a <- 2\n*text(\"x\")");
    assert!(matches!(p.stmts[1].kind, StmtKind::Element(_)));
}

#[test]
fn app_window_part_style_theme() {
    let src = "!app(\"Todo\") [\n !window(\"Main\") ~size(800, 500) ~fill(#202433) [\n *text(\"hi\")\n ]\n]";
    match first(src) {
        StmtKind::App { title, body } => {
            assert_eq!(title.to_sexpr(), "\"Todo\"");
            let StmtKind::Window { props, body, .. } = &body.stmts[0].kind else {
                panic!()
            };
            assert_eq!(props.len(), 2);
            assert_eq!(body.stmts.len(), 1);
        }
        other => panic!("{other:?}"),
    }
    match first("!part Counter($start: count = 0) [\n !live $n <- $start\n *text(\"{$n}\")\n]") {
        StmtKind::Part(p) => {
            assert_eq!(p.params.len(), 1);
            assert_eq!(p.body.stmts.len(), 2);
        }
        other => panic!("{other:?}"),
    }
    match first("!style Card [\n ~fill(#2b3045)\n ~round(14) ~pad(16)\n]") {
        StmtKind::Style(s) => assert_eq!(s.props.len(), 3),
        other => panic!("{other:?}"),
    }
    match first("!theme Dark [\n $bg <- #202433\n $ink <- #ffffff\n]") {
        StmtKind::Theme(t) => assert_eq!(t.body.stmts.len(), 2),
        other => panic!("{other:?}"),
    }
}

// ---- errors and recovery -------------------------------------------------

#[test]
fn error_messages_are_helpful() {
    assert!(errs("$a <- ")[0].contains("expected an expression"));
    assert!(errs("$a <- 1 2")[0].contains("expected end of line"));
    assert!(errs("!window(\"x\") $a")[0].contains("expected `[`"));
    assert!(errs("!each($x 1) [ ]")[0].contains("expected `in`"));
    assert!(errs("$a <- !give")[0].contains("is a statement"));
    assert!(errs("hidden $a")[0].contains("only be used"));
    assert!(errs("!init() [ ]")[0].contains("inside a `!thing`"));
    assert!(errs("!call 5")[0].contains("must be followed by a call"));
    assert!(errs("!thing T [\n 5\n]")[0].contains("expected a field"));
    assert!(errs("!match $x [\n => 1\n]")[0].contains("expected a pattern"));
    assert!(errs("/// lonely")[0].contains("doc comment"));
}

#[test]
fn several_errors_are_reported_and_later_code_is_still_parsed() {
    let r = parse("$a <- * 2\n$b <- 2\n$c <- 3 4\n!print(\"ok\")\n$d <- )");
    assert!(r.errors.len() >= 3, "{:?}", r.errors);
    // statements after the broken ones were still parsed
    assert!(r
        .program
        .stmts
        .iter()
        .any(|s| matches!(&s.kind, StmtKind::Expr(e) if e.to_sexpr() == "(!print \"ok\")")));
    assert!(r
        .program
        .stmts
        .iter()
        .any(|s| matches!(&s.kind, StmtKind::Assign { target, .. } if target.to_sexpr() == "$b")));
}

#[test]
fn recovery_inside_a_block_keeps_the_block() {
    let r = parse("!task f() [\n $a <- * 2\n $b <- 2\n]\n$z <- 1");
    assert_eq!(r.errors.len(), 1);
    assert_eq!(r.program.stmts.len(), 2);
    let StmtKind::Task(t) = &r.program.stmts[0].kind else {
        panic!()
    };
    assert_eq!(t.body.as_ref().unwrap().stmts.len(), 1);
}

#[test]
fn errors_inside_string_interpolation() {
    let r = parse("$a <- \"x {$b +} y\"");
    assert_eq!(r.errors.len(), 1);
    assert!(r.errors[0].message.contains("expected an expression"));
    let r = parse("$a <- \"x {1 2} y\"");
    assert!(r.errors[0].message.contains("unexpected"));
}

#[test]
fn lexer_errors_are_included() {
    let r = parse("$a <- 1;");
    assert!(r
        .errors
        .iter()
        .any(|e| e.message.contains("does not use `;`")));
}

#[test]
fn unclosed_block_does_not_hang() {
    let r = parse("!task f() [\n $a <- 1\n");
    assert!(!r.errors.is_empty());
    let r = parse("!app(\"x\") [\n !window(\"y\") [\n");
    assert!(!r.errors.is_empty());
}

#[test]
fn garbage_never_hangs_or_panics() {
    for src in [
        "",
        "]",
        "[[[",
        ")))",
        "$",
        "!",
        "?",
        "?else",
        "*",
        "~",
        "@",
        "=>",
        "->",
        "{",
        "{:",
        "(",
        "(1,",
        "\"",
        "\"{",
        "#",
        "..",
        "!each(",
        "!match [",
        "!thing",
        "!thing X [",
        "!task",
        "!choice C [ A( ]",
        "*text(",
        "* text",
        "$a <- {1: }",
        "$x -> ",
        "!try",
        "a b c",
        "1 2 3",
    ] {
        let _ = parse(src);
    }
}

// ---- whole files ---------------------------------------------------------

#[test]
fn all_examples_parse_cleanly() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "dlx") {
            let src = std::fs::read_to_string(&path).unwrap();
            let r = parse(&src);
            assert!(
                r.errors.is_empty(),
                "{}:\n{}",
                path.display(),
                r.errors
                    .iter()
                    .map(|e| e.render("x", &src))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            assert!(!r.program.stmts.is_empty());
            count += 1;
        }
    }
    assert!(count >= 4);
}

#[test]
fn counter_example_has_the_expected_shape() {
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/counter.dlx"
    ))
    .unwrap();
    let p = ok(&src);
    assert_eq!(p.stmts.len(), 1);
    let StmtKind::App { body, .. } = &p.stmts[0].kind else {
        panic!()
    };
    assert!(matches!(
        &body.stmts[0].kind,
        StmtKind::VarDecl {
            mode: VarMode::Live,
            ..
        }
    ));
    let StmtKind::Window { body, .. } = &body.stmts[1].kind else {
        panic!()
    };
    let StmtKind::Element(column) = &body.stmts[0].kind else {
        panic!()
    };
    assert_eq!(column.name, "column");
    assert_eq!(column.children.as_ref().unwrap().stmts.len(), 2);
}

#[test]
fn a_broken_call_reports_a_single_error() {
    let r = parse("!task f() [\n !print(\"x\" 5)\n $ok <- 1\n]");
    assert_eq!(r.errors.len(), 1, "{:?}", r.errors);
    let StmtKind::Task(t) = &r.program.stmts[0].kind else {
        panic!()
    };
    assert_eq!(t.body.as_ref().unwrap().stmts.len(), 1);
}
