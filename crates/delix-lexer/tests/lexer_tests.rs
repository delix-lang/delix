use delix_lexer::{lex, lex_fragment, Keyword, StrPart, TokenKind, TokenKind as T, Unit};

fn kinds(src: &str) -> Vec<TokenKind> {
    let r = lex(src);
    assert!(r.errors.is_empty(), "unexpected errors: {:?}", r.errors);
    let mut k: Vec<TokenKind> = r.tokens.into_iter().map(|t| t.kind).collect();
    assert_eq!(k.pop(), Some(T::Eof));
    k
}

fn errors(src: &str) -> Vec<String> {
    lex(src).errors.into_iter().map(|e| e.message).collect()
}

fn var(s: &str) -> TokenKind {
    T::Var(s.into())
}
fn ident(s: &str) -> TokenKind {
    T::Ident(s.into())
}
fn cmd(s: &str) -> TokenKind {
    T::Command(s.into())
}

/// Simplified view of a string literal: `t:text` / `i:source`.
fn str_parts(src: &str) -> Vec<String> {
    match kinds(src).remove(0) {
        T::Str(parts) => parts
            .into_iter()
            .map(|p| match p {
                StrPart::Text(t) => format!("t:{t}"),
                StrPart::Interp { src, .. } => format!("i:{src}"),
            })
            .collect(),
        other => panic!("not a string: {other:?}"),
    }
}

#[test]
fn assignment_and_eof() {
    assert_eq!(
        kinds("$score <- 100"),
        vec![var("score"), T::Assign, T::Int(100)]
    );
    let r = lex("");
    assert_eq!(r.tokens.len(), 1);
    assert_eq!(r.tokens[0].kind, T::Eof);
}

#[test]
fn commands_and_not_equal() {
    assert_eq!(
        kinds("!print(\"x\")"),
        vec![
            cmd("print"),
            T::LParen,
            T::Str(vec![StrPart::Text("x".into())]),
            T::RParen
        ]
    );
    assert_eq!(kinds("$a != $b"), vec![var("a"), T::NotEq, var("b")]);
}

#[test]
fn numbers() {
    assert_eq!(kinds("13"), vec![T::Int(13)]);
    assert_eq!(kinds("2.75"), vec![T::Decimal(2.75)]);
    assert_eq!(kinds("1_000_000"), vec![T::Int(1_000_000)]);
    assert_eq!(kinds("0xFF"), vec![T::Int(255)]);
    assert_eq!(kinds("0b1010"), vec![T::Int(10)]);
    assert_eq!(kinds("1e3"), vec![T::Decimal(1000.0)]);
    assert_eq!(kinds("2.5e-1"), vec![T::Decimal(0.25)]);
}

#[test]
fn quantities() {
    assert_eq!(
        kinds("500ms"),
        vec![T::Quantity {
            value: 500.0,
            unit: Unit::Ms
        }]
    );
    assert_eq!(
        kinds("2s"),
        vec![T::Quantity {
            value: 2.0,
            unit: Unit::S
        }]
    );
    assert_eq!(
        kinds("50pct"),
        vec![T::Quantity {
            value: 50.0,
            unit: Unit::Pct
        }]
    );
    assert_eq!(
        kinds("90deg"),
        vec![T::Quantity {
            value: 90.0,
            unit: Unit::Deg
        }]
    );
    assert_eq!(
        kinds("12px"),
        vec![T::Quantity {
            value: 12.0,
            unit: Unit::Px
        }]
    );
    assert_eq!(
        kinds("1.5s"),
        vec![T::Quantity {
            value: 1.5,
            unit: Unit::S
        }]
    );
}

#[test]
fn ranges_do_not_become_decimals() {
    assert_eq!(kinds("1..5"), vec![T::Int(1), T::DotDot, T::Int(5)]);
    assert_eq!(kinds("1..=5"), vec![T::Int(1), T::DotDotEq, T::Int(5)]);
    assert_eq!(
        kinds("$a[1..3]"),
        vec![
            var("a"),
            T::LBracket,
            T::Int(1),
            T::DotDot,
            T::Int(3),
            T::RBracket
        ]
    );
}

#[test]
fn colors() {
    assert_eq!(kinds("#3978e8"), vec![T::Color(0x3978e8ff)]);
    assert_eq!(kinds("#fff"), vec![T::Color(0xffffffff)]);
    assert_eq!(kinds("#f008"), vec![T::Color(0xff000088)]);
    assert_eq!(kinds("#00000066"), vec![T::Color(0x00000066)]);
}

#[test]
fn string_basics_and_escapes() {
    assert_eq!(str_parts("\"hello\""), vec!["t:hello"]);
    assert_eq!(str_parts("\"\""), vec!["t:"]);
    assert_eq!(
        str_parts(r#""a\nb\t\"q\" \\ \{x\} \u{41}""#),
        vec!["t:a\nb\t\"q\" \\ {x} A"]
    );
}

#[test]
fn string_interpolation() {
    assert_eq!(
        str_parts("\"Score: {$score}!\""),
        vec!["t:Score: ", "i:$score", "t:!"]
    );
    assert_eq!(str_parts("\"{$a + 1}\""), vec!["i:$a + 1"]);
    assert_eq!(
        str_parts(r#""x {f("}") + {1: 2}[1]} y""#),
        vec!["t:x ", "i:f(\"}\") + {1: 2}[1]", "t: y"]
    );
    assert_eq!(str_parts("\"{$a}{$b}\""), vec!["i:$a", "i:$b"]);
}

#[test]
fn interpolation_spans_are_exact() {
    let src = "$s <- \"ab {$x}\"";
    let r = lex(src);
    let TokenKind::Str(parts) = &r.tokens[2].kind else {
        panic!()
    };
    let StrPart::Interp { src: code, span } = &parts[1] else {
        panic!()
    };
    assert_eq!(code, "$x");
    assert_eq!(&src[span.start..span.end], "$x");
    assert_eq!((span.line, span.col), (1, 12));

    let frag = lex_fragment(code, *span);
    assert_eq!(frag.tokens[0].kind, var("x"));
    assert_eq!((frag.tokens[0].span.line, frag.tokens[0].span.col), (1, 12));
}

#[test]
fn multiline_string_is_dedented() {
    let src = "$t <- \"\"\"\n    line one\n      line two {$x}\n    \"\"\"";
    let r = lex(src);
    assert!(r.errors.is_empty());
    let TokenKind::Str(parts) = &r.tokens[2].kind else {
        panic!()
    };
    assert_eq!(parts[0], StrPart::Text("line one\n  line two ".into()));
    assert!(matches!(&parts[1], StrPart::Interp { src, .. } if src == "$x"));
}

#[test]
fn comments() {
    assert_eq!(
        kinds("$a <- 1 // note\n$b <- 2"),
        vec![
            var("a"),
            T::Assign,
            T::Int(1),
            T::Newline,
            var("b"),
            T::Assign,
            T::Int(2)
        ]
    );
    assert_eq!(
        kinds("$a /* x /* nested */ y */ <- 1"),
        vec![var("a"), T::Assign, T::Int(1)]
    );
    assert_eq!(
        kinds("/// hello doc\n$a"),
        vec![T::DocComment("hello doc".into()), T::Newline, var("a")]
    );
    assert_eq!(kinds("//// not a doc comment\n$a"), vec![var("a")]);
}

#[test]
fn operators() {
    assert_eq!(
        kinds("+ - * / % ** += -= *= /= == != < > <= >= <- -> => |> = ?? ?. ? .. ..= . , : @ ~"),
        vec![
            T::Plus,
            T::Minus,
            T::Star,
            T::Slash,
            T::Percent,
            T::StarStar,
            T::PlusEq,
            T::MinusEq,
            T::StarEq,
            T::SlashEq,
            T::EqEq,
            T::NotEq,
            T::Lt,
            T::Gt,
            T::LtEq,
            T::GtEq,
            T::Assign,
            T::Arrow,
            T::FatArrow,
            T::Pipe,
            T::Eq,
            T::QuestionQuestion,
            T::QuestionDot,
            T::Question,
            T::DotDot,
            T::DotDotEq,
            T::Dot,
            T::Comma,
            T::Colon,
            T::At,
            T::Tilde
        ]
    );
}

#[test]
fn generic_closers_stay_separate() {
    assert_eq!(
        kinds("map<word, list<count>>"),
        vec![
            ident("map"),
            T::Lt,
            ident("word"),
            T::Comma,
            ident("list"),
            T::Lt,
            ident("count"),
            T::Gt,
            T::Gt
        ]
    );
}

#[test]
fn keywords() {
    assert_eq!(
        kinds("and or not in is true false none me base when as of with"),
        [
            Keyword::And,
            Keyword::Or,
            Keyword::Not,
            Keyword::In,
            Keyword::Is,
            Keyword::True,
            Keyword::False,
            Keyword::None,
            Keyword::Me,
            Keyword::Base,
            Keyword::When,
            Keyword::As,
            Keyword::Of,
            Keyword::With
        ]
        .map(T::Keyword)
        .to_vec()
    );
    assert_eq!(kinds("android"), vec![ident("android")]);
}

#[test]
fn unicode_identifiers() {
    assert_eq!(
        kinds("$امتیاز <- 10"),
        vec![var("امتیاز"), T::Assign, T::Int(10)]
    );
    assert_eq!(kinds("$می\u{200c}خواهم"), vec![var("می\u{200c}خواهم")]);
}

#[test]
fn newlines_are_collapsed() {
    assert_eq!(kinds("$a\n\n\n$b\n"), vec![var("a"), T::Newline, var("b")]);
    assert_eq!(kinds("\n\n$a"), vec![var("a")]);
}

#[test]
fn newline_continuation_after_operator_or_comma() {
    assert_eq!(
        kinds("$t <- 1 +\n 2"),
        vec![var("t"), T::Assign, T::Int(1), T::Plus, T::Int(2)]
    );
    assert_eq!(
        kinds("f(1,\n 2)"),
        vec![
            ident("f"),
            T::LParen,
            T::Int(1),
            T::Comma,
            T::Int(2),
            T::RParen
        ]
    );
}

#[test]
fn newline_continuation_before_element_parts_and_pipes() {
    assert_eq!(
        kinds("*text(\"a\")\n    ~font(3)\n    @ (1, 2)"),
        vec![
            T::Star,
            ident("text"),
            T::LParen,
            T::Str(vec![StrPart::Text("a".into())]),
            T::RParen,
            T::Tilde,
            ident("font"),
            T::LParen,
            T::Int(3),
            T::RParen,
            T::At,
            T::LParen,
            T::Int(1),
            T::Comma,
            T::Int(2),
            T::RParen
        ]
    );
    assert_eq!(
        kinds("$a\n    |> f()"),
        vec![var("a"), T::Pipe, ident("f"), T::LParen, T::RParen]
    );
    assert_eq!(kinds("*text(\"a\")\n    => click [ ]").len(), 9);
}

#[test]
fn newlines_inside_braces_and_parens_are_ignored_but_not_in_blocks() {
    assert_eq!(
        kinds("{1,\n2\n}"),
        vec![T::LBrace, T::Int(1), T::Comma, T::Int(2), T::RBrace]
    );
    assert_eq!(
        kinds("f(\n1\n)"),
        vec![ident("f"), T::LParen, T::Int(1), T::RParen]
    );
    assert_eq!(
        kinds("[\n$a\n$b\n]"),
        vec![T::LBracket, var("a"), T::Newline, var("b"), T::RBracket]
    );
}

#[test]
fn space_before_tells_index_from_block() {
    let r = lex("$l[0]\n? ($x) [ ]");
    let idx = r.tokens.iter().find(|t| t.kind == T::LBracket).unwrap();
    assert!(!idx.space_before);
    let block = r
        .tokens
        .iter()
        .rev()
        .find(|t| t.kind == T::LBracket)
        .unwrap();
    assert!(block.space_before);
}

#[test]
fn spans_have_line_and_column() {
    let r = lex("$a <- 1\n  $bb");
    let t = &r.tokens;
    assert_eq!(
        (
            t[0].span.line,
            t[0].span.col,
            t[0].span.start,
            t[0].span.end
        ),
        (1, 1, 0, 2)
    );
    let last = t.iter().rev().nth(1).unwrap();
    assert_eq!((last.span.line, last.span.col), (2, 3));
}

#[test]
fn error_messages() {
    assert!(errors("$a <- 1;")[0].contains("does not use `;`"));
    assert!(errors("\"abc")[0].contains("unterminated string"));
    assert!(errors("#12")[0].contains("invalid color"));
    assert!(errors("#ggg")[0].contains("invalid color"));
    assert!(errors("5kg")[0].contains("unknown number suffix"));
    assert!(errors("$a )")[0].contains("unmatched `)`"));
    assert!(errors("f(1")[0].contains("unclosed `(`"));
    assert!(errors("$")[0].contains("variable name"));
    assert!(errors("! x")[0].contains("command name"));
    assert!(errors("a | b")[0].contains("`|>`"));
    assert!(errors("/* x")[0].contains("unterminated block comment"));
    assert!(errors("\"a\\qb\"")[0].contains("unknown escape"));
    assert!(errors("\"{}\"")[0].contains("empty interpolation"));
    assert!(errors("99999999999999999999")[0].contains("too large"));
}

#[test]
fn lexing_continues_after_an_error() {
    let r = lex("$a <- 1; $b <- 2");
    assert_eq!(r.errors.len(), 1);
    assert!(r.tokens.iter().any(|t| t.kind == var("b")));
}

#[test]
fn error_rendering_points_at_the_problem() {
    let src = "$a <- 1;\n";
    let r = lex(src);
    let text = r.errors[0].render("main.dlx", src);
    assert!(text.contains("main.dlx:1:8"));
    assert!(text.contains("$a <- 1;"));
}

#[test]
fn all_examples_lex_cleanly() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "dlx") {
            let src = std::fs::read_to_string(&path).unwrap();
            let r = lex(&src);
            assert!(r.errors.is_empty(), "{}: {:?}", path.display(), r.errors);
            count += 1;
        }
    }
    assert!(count >= 4);
}
