# Contributing to Delix

Thank you for helping! Delix is open source (MIT).

## Ground rules
- The language is specified in [`docs/SPEC.md`](docs/SPEC.md) and [`docs/GRAMMAR.md`](docs/GRAMMAR.md).
  Changes to the language need an issue first and bump the spec version.
- Implementation language: Rust. No external parser generators.
- Every feature needs tests. Run before opening a pull request:

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Layout
- `crates/delix-lexer` — tokens and lexer
- `crates/delix-ast` — syntax tree
- `crates/delix-parser` — parser (recursive descent + Pratt)
- `crates/delix-sema` — static checks: names and gradual types, run before a program starts
- `crates/delix-interp` — interpreter (values, scopes, evaluation)
- `crates/delix-cli` — the `delix` command
- `examples/` — `.dlx` programs (all must lex/parse cleanly)
- `docs/` — specification

Discussions and issues can be written in English or Persian (فارسی).
