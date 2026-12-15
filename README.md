# Delix

**Delix** is a new, open-source programming language that puts logic *and* visual design
in one place. It borrows the power of C# (types, classes, pattern matching, async) and the
ease of Python (lists, maps, string interpolation, a REPL) and wraps them in its own syntax.

```dlx
!app("Counter") [
    !live $n: count <- 0

    !window("Main") ~size(420, 240) ~fill(#202433) [
        *column ~pad(24) ~gap(16) [
            *text("Count: {$n}") ~font(32) ~ink(#ffffff)
            *row ~gap(12) [
                *button("-") => click [ $n -= 1 ]
                *button("+") => click [ $n += 1 ]
            ]
        ]
    ]
]
```

- Files end in `.dlx`.
- Implemented in **Rust**; independent of Python or any other runtime.
- First target: Windows. Linux and macOS later.

## Status

Early development. The language is specified; the implementation is just starting.

| Milestone | Goal | State |
|---|---|---|
| M0 | Repository, license, spec, grammar | done |
| M1 | Lexer with tests | done |
| M2 | Parser and AST (`delix check`, `delix parse`) | done |
| M3 | Core interpreter (`delix run`) | done |
| M4 | Semantic analysis and type checking (`delix check`) | done |
| M5 | Collections, strings, `!match` | next |
| M6+ | Objects, modules, VM, graphics, tooling | planned |

## Build

You need [Rust](https://rustup.rs) 1.75 or newer.

```
cargo build
cargo test
cargo run -p delix-cli -- run examples/run_me.dlx    # run a program
cargo run -p delix-cli -- check examples/run_me.dlx  # syntax, names and types
cargo run -p delix-cli -- parse examples/hello.dlx   # print the syntax tree
cargo run -p delix-cli -- lex examples/hello.dlx     # print the tokens
```

## Docs
- [Language specification](docs/SPEC.md)
- [Formal grammar](docs/GRAMMAR.md)
- [Examples](examples/)
- [Contributing](CONTRIBUTING.md)
- [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [Privacy](PRIVACY.md)

## License
MIT — see [LICENSE](LICENSE).

---

## درباره (فارسی)
Delix یک زبان برنامه‌نویسی متن‌باز است که منطق برنامه و طراحی بصری را در یک زبان کنار هم می‌گذارد.
قدرت C# و سادگی Python را با ظاهر و گرامر اختصاصی ترکیب می‌کند و با Rust نوشته می‌شود.
مشخصات کامل زبان در [`docs/SPEC.md`](docs/SPEC.md) است.
