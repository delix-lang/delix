use std::process::ExitCode;
use std::{env, fs};

const USAGE: &str = "\
Delix - a visual, expressive programming language

USAGE:
    delix <COMMAND> [ARGS]

COMMANDS:
    check <file.dlx>  Check the syntax of a file
    parse <file.dlx>  Print the syntax tree (add --short for a summary)
    lex <file.dlx>    Print the tokens of a file (development tool)
    help              Show this message
    version           Show the version

More commands (run, fmt, watch, build, repl) arrive in later milestones.";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("help") | Some("--help") | Some("-h") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("version") | Some("--version") | Some("-V") => {
            println!("delix {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("lex") => cmd_lex(&args[1..]),
        Some("check") => cmd_parse(&args[1..], Mode::Check),
        Some("parse") => cmd_parse(&args[1..], Mode::Tree),
        Some(other) => {
            eprintln!("error: unknown command `{other}`\n\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_lex(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("error: `delix lex` needs a file, e.g. `delix lex examples/hello.dlx`");
        return ExitCode::FAILURE;
    };
    let src = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read `{path}`: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = delix_lexer::lex(&src);
    for t in &result.tokens {
        println!("{:>4}:{:<3} {:?}", t.span.line, t.span.col, t.kind);
    }
    for e in &result.errors {
        eprintln!("{}", e.render(path, &src));
    }
    if result.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[derive(PartialEq)]
enum Mode {
    Check,
    Tree,
}

fn cmd_parse(args: &[String], mode: Mode) -> ExitCode {
    let Some(path) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("error: this command needs a file, e.g. `delix check examples/hello.dlx`");
        return ExitCode::FAILURE;
    };
    let src = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read `{path}`: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = delix_parser::parse(&src);
    for e in &result.errors {
        eprintln!("{}", e.render(path, &src));
    }
    if !result.errors.is_empty() {
        eprintln!(
            "{} error{} found in {path}",
            result.errors.len(),
            if result.errors.len() == 1 { "" } else { "s" }
        );
        return ExitCode::FAILURE;
    }
    match mode {
        Mode::Check => println!(
            "{path}: syntax OK ({} top-level statements)",
            result.program.stmts.len()
        ),
        Mode::Tree if args.iter().any(|a| a == "--short") => {
            println!(
                "{path}: {} top-level statements",
                result.program.stmts.len()
            )
        }
        Mode::Tree => println!("{:#?}", result.program),
    }
    ExitCode::SUCCESS
}
