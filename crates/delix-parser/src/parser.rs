use delix_ast::*;
use delix_lexer::{
    lex, lex_fragment, render_diagnostic, Keyword, StrPart, Token, TokenKind, TokenKind as K,
};

/// A syntax problem. Parsing continues after an error so several can be reported.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub span: Span,
}

impl ParseError {
    pub fn render(&self, file: &str, src: &str) -> String {
        render_diagnostic(&self.message, self.span, file, src)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseResult {
    pub program: Program,
    /// Lexer and parser errors, ordered by position.
    pub errors: Vec<ParseError>,
}

/// Parse a whole source file.
pub fn parse(src: &str) -> ParseResult {
    let lexed = lex(src);
    let mut errors: Vec<ParseError> = lexed
        .errors
        .into_iter()
        .map(|e| ParseError {
            message: e.message,
            span: e.span,
        })
        .collect();
    let mut p = Parser::new(lexed.tokens);
    let program = p.parse_program();
    errors.extend(p.errors);
    errors.sort_by_key(|e| e.span.start);
    ParseResult { program, errors }
}

type PResult<T> = Result<T, ParseError>;

// Binding powers (see docs/GRAMMAR.md, section 6).
const BP_NOT: u8 = 9;
const BP_ADD: u8 = 14;
const BP_NEG: u8 = 18;

enum Infix {
    Ternary,
    Is,
    Range(bool),
    Bin(BinOp),
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    prev_span: Span,
    errors: Vec<ParseError>,
}

fn keyword_text(k: Keyword) -> &'static str {
    match k {
        Keyword::And => "and",
        Keyword::Or => "or",
        Keyword::Not => "not",
        Keyword::In => "in",
        Keyword::Is => "is",
        Keyword::True => "true",
        Keyword::False => "false",
        Keyword::None => "none",
        Keyword::Me => "me",
        Keyword::Base => "base",
        Keyword::When => "when",
        Keyword::As => "as",
        Keyword::Of => "of",
        Keyword::With => "with",
    }
}

fn symbol_text(k: &TokenKind) -> &'static str {
    match k {
        K::LParen => "(",
        K::RParen => ")",
        K::LBracket => "[",
        K::RBracket => "]",
        K::LBrace => "{",
        K::RBrace => "}",
        K::Comma => ",",
        K::Colon => ":",
        K::Dot => ".",
        K::DotDot => "..",
        K::DotDotEq => "..=",
        K::At => "@",
        K::Tilde => "~",
        K::Question => "?",
        K::QuestionQuestion => "??",
        K::QuestionDot => "?.",
        K::Plus => "+",
        K::Minus => "-",
        K::Star => "*",
        K::Slash => "/",
        K::Percent => "%",
        K::StarStar => "**",
        K::PlusEq => "+=",
        K::MinusEq => "-=",
        K::StarEq => "*=",
        K::SlashEq => "/=",
        K::EqEq => "==",
        K::NotEq => "!=",
        K::Lt => "<",
        K::Gt => ">",
        K::LtEq => "<=",
        K::GtEq => ">=",
        K::Assign => "<-",
        K::Arrow => "->",
        K::FatArrow => "=>",
        K::Pipe => "|>",
        K::Eq => "=",
        _ => "?",
    }
}

fn describe(k: &TokenKind) -> String {
    match k {
        K::Int(v) => format!("`{v}`"),
        K::Decimal(v) => format!("`{v}`"),
        K::Quantity { .. } => "a quantity".into(),
        K::Color(_) => "a color".into(),
        K::Str(_) => "a string".into(),
        K::Ident(n) => format!("`{n}`"),
        K::Var(n) => format!("`${n}`"),
        K::Command(n) => format!("`!{n}`"),
        K::Keyword(k) => format!("`{}`", keyword_text(*k)),
        K::DocComment(_) => "a doc comment".into(),
        K::Newline => "end of line".into(),
        K::Eof => "end of file".into(),
        other => format!("`{}`", symbol_text(other)),
    }
}

fn is_modifier(n: &str) -> bool {
    matches!(n, "hidden" | "shared" | "over" | "async")
}

fn is_statement_command(n: &str) -> bool {
    matches!(
        n,
        "use"
            | "app"
            | "window"
            | "fixed"
            | "live"
            | "task"
            | "thing"
            | "rule"
            | "record"
            | "choice"
            | "part"
            | "style"
            | "theme"
            | "repeat"
            | "while"
            | "each"
            | "stop"
            | "skip"
            | "give"
            | "fail"
            | "try"
            | "catch"
            | "finally"
            | "spawn"
            | "after"
            | "every"
            | "open"
            | "close"
            | "init"
    )
}

fn is_assignable(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Var(_)
            | ExprKind::Member { .. }
            | ExprKind::Index { .. }
            | ExprKind::StyleMember { .. }
    )
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Parser {
        let prev_span = tokens.first().map(|t| t.span).unwrap_or_default();
        Parser {
            tokens,
            pos: 0,
            prev_span,
            errors: Vec::new(),
        }
    }

    // ---- cursor helpers -------------------------------------------------

    fn tok(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn kind(&self) -> &TokenKind {
        &self.tok().kind
    }

    fn nth(&self, n: usize) -> &Token {
        &self.tokens[(self.pos + n).min(self.tokens.len() - 1)]
    }

    fn bump(&mut self) -> Token {
        let t = self.tok().clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        self.prev_span = t.span;
        t
    }

    fn at(&self, k: &TokenKind) -> bool {
        self.kind() == k
    }

    fn eat(&mut self, k: &TokenKind) -> bool {
        if self.at(k) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn at_keyword(&self, k: Keyword) -> bool {
        matches!(self.kind(), K::Keyword(x) if *x == k)
    }

    /// `(` directly after the previous token (a call), not after a space.
    fn at_adjacent_lparen(&self) -> bool {
        self.at(&K::LParen) && !self.tok().space_before
    }

    fn at_question_word(&self, w: &str) -> bool {
        self.at(&K::Question)
            && matches!(&self.nth(1).kind, K::Ident(n) if n == w)
            && !self.nth(1).space_before
    }

    fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError {
            message: message.into(),
            span: self.tok().span,
        }
    }

    fn unexpected(&self, expected: &str) -> ParseError {
        self.error(format!(
            "expected {expected}, found {}",
            describe(self.kind())
        ))
    }

    fn expect(&mut self, k: TokenKind, what: &str) -> PResult<Token> {
        if self.kind() == &k {
            Ok(self.bump())
        } else {
            Err(self.unexpected(what))
        }
    }

    fn expect_ident(&mut self, what: &str) -> PResult<String> {
        match self.kind().clone() {
            K::Ident(n) => {
                self.bump();
                Ok(n)
            }
            _ => Err(self.unexpected(what)),
        }
    }

    fn expect_var(&mut self, what: &str) -> PResult<String> {
        match self.kind().clone() {
            K::Var(n) => {
                self.bump();
                Ok(n)
            }
            _ => Err(self.unexpected(what)),
        }
    }

    fn span_from(&self, start: Span) -> Span {
        start.join(self.prev_span)
    }

    fn skip_newlines(&mut self) {
        while self.at(&K::Newline) {
            self.bump();
        }
    }

    fn expect_terminator(&mut self) -> PResult<()> {
        match self.kind() {
            K::Newline => {
                self.bump();
                Ok(())
            }
            K::RBracket | K::Eof => Ok(()),
            _ => Err(self.error(format!(
                "expected end of line, found {}",
                describe(self.kind())
            ))),
        }
    }

    /// Skip to the end of the broken statement (or to the enclosing `]`).
    fn sync(&mut self) {
        let mut depth = 0usize;
        loop {
            match self.kind() {
                K::Eof => return,
                K::Newline if depth == 0 => {
                    self.bump();
                    return;
                }
                K::LParen | K::LBracket | K::LBrace => depth += 1,
                K::RBracket => {
                    if depth == 0 {
                        return; // closes the enclosing block
                    }
                    depth -= 1;
                }
                // A stray `)` or `}` belongs to the broken statement: skip it.
                K::RParen | K::RBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
        }
    }

    // ---- program and blocks -----------------------------------------------

    fn parse_program(&mut self) -> Program {
        let mut stmts = Vec::new();
        loop {
            self.skip_newlines();
            if self.at(&K::Eof) {
                break;
            }
            let before = self.pos;
            match self.parse_stmt() {
                Ok(s) => {
                    stmts.push(s);
                    if let Err(e) = self.expect_terminator() {
                        self.errors.push(e);
                        self.sync();
                    }
                }
                Err(e) => {
                    self.errors.push(e);
                    self.sync();
                    if self.pos == before {
                        self.bump();
                    }
                }
            }
        }
        Program { stmts }
    }

    /// `[ item* ]` where items are separated by new lines. Errors inside an
    /// item are recorded and parsing resumes at the next line.
    fn parse_bracketed<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> PResult<T>,
    ) -> PResult<(Vec<T>, Span)> {
        let open = self.expect(K::LBracket, "`[`")?;
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.kind(), K::RBracket | K::Eof) {
                break;
            }
            let before = self.pos;
            match item(self) {
                Ok(x) => {
                    items.push(x);
                    if let Err(e) = self.expect_terminator() {
                        self.errors.push(e);
                        self.sync();
                    }
                }
                Err(e) => {
                    self.errors.push(e);
                    self.sync();
                    if self.pos == before {
                        self.bump();
                    }
                }
            }
        }
        // At end of file the lexer already reported the unclosed `[`.
        let close = if self.at(&K::RBracket) {
            self.bump().span
        } else {
            self.prev_span
        };
        Ok((items, open.span.join(close)))
    }

    fn parse_block(&mut self) -> PResult<Block> {
        let (stmts, span) = self.parse_bracketed(|p| p.parse_stmt())?;
        Ok(Block { stmts, span })
    }

    // ---- statements -----------------------------------------------------

    fn parse_stmt(&mut self) -> PResult<Stmt> {
        let mut docs = Vec::new();
        while let K::DocComment(d) = self.kind().clone() {
            docs.push(d);
            self.bump();
            self.skip_newlines();
        }
        if !docs.is_empty() && matches!(self.kind(), K::RBracket | K::Eof) {
            return Err(self.error("a `///` doc comment must be followed by a statement"));
        }
        let start = self.tok().span;
        let kind = self.parse_stmt_kind()?;
        Ok(Stmt {
            kind,
            span: self.span_from(start),
            docs,
        })
    }

    fn at_modifier(&self) -> bool {
        match self.kind() {
            K::Ident(n) if is_modifier(n) => match &self.nth(1).kind {
                K::Var(_) | K::Command(_) => true,
                K::Ident(m) => is_modifier(m),
                _ => false,
            },
            _ => false,
        }
    }

    fn parse_modifiers(&mut self) -> Modifiers {
        let mut m = Modifiers::default();
        while self.at_modifier() {
            if let K::Ident(n) = self.bump().kind {
                match n.as_str() {
                    "hidden" => m.hidden = true,
                    "shared" => m.shared = true,
                    "over" => m.over = true,
                    _ => m.is_async = true,
                }
            }
        }
        m
    }

    fn parse_stmt_kind(&mut self) -> PResult<StmtKind> {
        if self.at_modifier() {
            let mods = self.parse_modifiers();
            return match self.kind() {
                K::Command(n) if n == "task" => Ok(StmtKind::Task(self.parse_task(mods)?)),
                _ => Err(self.error(
                    "modifiers such as `hidden` can only be used before `!task` or inside a `!thing`",
                )),
            };
        }
        match self.kind().clone() {
            K::Command(name) => self.parse_command_stmt(&name),
            K::Question => self.parse_if(),
            K::Star if matches!(self.nth(1).kind, K::Ident(_)) => {
                Ok(StmtKind::Element(self.parse_element()?))
            }
            K::Var(_) if self.nth(1).kind == K::Colon => self.parse_var_decl(VarMode::Let),
            _ => self.parse_expr_or_assign(),
        }
    }

    fn parse_command_stmt(&mut self, name: &str) -> PResult<StmtKind> {
        match name {
            "use" => {
                self.bump();
                self.parse_use()
            }
            "app" => {
                self.bump();
                let title = self.parse_expr_bp(0)?;
                let body = self.parse_block()?;
                Ok(StmtKind::App { title, body })
            }
            "window" => {
                self.bump();
                let title = self.parse_expr_bp(0)?;
                let mut props = Vec::new();
                while self.at(&K::Tilde) {
                    props.push(self.parse_prop()?);
                }
                let body = self.parse_block()?;
                Ok(StmtKind::Window { title, props, body })
            }
            "fixed" => {
                self.bump();
                self.parse_var_decl(VarMode::Fixed)
            }
            "live" => {
                self.bump();
                self.parse_var_decl(VarMode::Live)
            }
            "task" => Ok(StmtKind::Task(self.parse_task(Modifiers::default())?)),
            "thing" => Ok(StmtKind::Thing(self.parse_thing()?)),
            "rule" => Ok(StmtKind::Rule(self.parse_rule()?)),
            "record" => {
                self.bump();
                let name = self.expect_ident("a record name")?;
                let fields = self.parse_params()?;
                Ok(StmtKind::Record(RecordDecl { name, fields }))
            }
            "choice" => Ok(StmtKind::Choice(self.parse_choice()?)),
            "part" => {
                self.bump();
                let name = self.expect_ident("a part name")?;
                let params = if self.at(&K::LParen) {
                    self.parse_params()?
                } else {
                    Vec::new()
                };
                let body = self.parse_block()?;
                Ok(StmtKind::Part(PartDecl { name, params, body }))
            }
            "style" => {
                self.bump();
                let name = self.expect_ident("a style name")?;
                let (groups, _) = self.parse_bracketed(|p| {
                    let mut v = Vec::new();
                    while p.at(&K::Tilde) {
                        v.push(p.parse_prop()?);
                    }
                    if v.is_empty() {
                        Err(p.unexpected("a property such as `~fill(#fff)`"))
                    } else {
                        Ok(v)
                    }
                })?;
                Ok(StmtKind::Style(StyleDecl {
                    name,
                    props: groups.into_iter().flatten().collect(),
                }))
            }
            "theme" => {
                self.bump();
                let name = self.expect_ident("a theme name")?;
                let body = self.parse_block()?;
                Ok(StmtKind::Theme(ThemeDecl { name, body }))
            }
            "repeat" => {
                self.bump();
                let count = self.parse_expr_bp(0)?;
                let body = self.parse_block()?;
                Ok(StmtKind::Repeat { count, body })
            }
            "while" => {
                self.bump();
                let cond = self.parse_expr_bp(0)?;
                let body = self.parse_block()?;
                Ok(StmtKind::While { cond, body })
            }
            "each" => self.parse_each(),
            "stop" => {
                self.bump();
                Ok(StmtKind::Stop)
            }
            "skip" => {
                self.bump();
                Ok(StmtKind::Skip)
            }
            "give" => {
                self.bump();
                if matches!(self.kind(), K::Newline | K::RBracket | K::Eof) {
                    Ok(StmtKind::Give(None))
                } else {
                    Ok(StmtKind::Give(Some(self.parse_expr_bp(0)?)))
                }
            }
            "fail" => {
                self.bump();
                Ok(StmtKind::Fail(self.parse_expr_bp(0)?))
            }
            "try" => self.parse_try(),
            "spawn" => {
                self.bump();
                Ok(StmtKind::Spawn(self.parse_block()?))
            }
            "after" | "every" => {
                let repeating = name == "every";
                self.bump();
                let delay = self.parse_expr_bp(0)?;
                let body = self.parse_block()?;
                Ok(StmtKind::Timer {
                    repeating,
                    delay,
                    body,
                })
            }
            "open" => {
                self.bump();
                Ok(StmtKind::Open(self.parse_expr_bp(0)?))
            }
            "close" => {
                self.bump();
                Ok(StmtKind::Close(self.parse_expr_bp(0)?))
            }
            "catch" | "finally" => Err(self.error(format!(
                "`!{name}` must directly follow the block of a `!try`"
            ))),
            "init" => Err(self.error("`!init` can only be used inside a `!thing`")),
            _ => self.parse_expr_or_assign(),
        }
    }

    fn parse_use(&mut self) -> PResult<StmtKind> {
        match self.kind().clone() {
            K::Str(parts) => {
                self.bump();
                let mut text = String::new();
                for p in parts {
                    match p {
                        StrPart::Text(t) => text.push_str(&t),
                        StrPart::Interp { span, .. } => {
                            return Err(ParseError {
                                message: "a file path in `!use` cannot contain `{}`".into(),
                                span,
                            })
                        }
                    }
                }
                Ok(StmtKind::Use(UsePath::File(text)))
            }
            K::Ident(first) => {
                self.bump();
                let mut segs = vec![first];
                while self.eat(&K::Dot) {
                    segs.push(self.expect_ident("a module name")?);
                }
                Ok(StmtKind::Use(UsePath::Module(segs)))
            }
            _ => Err(self.unexpected("a module such as `std.math` or a file path")),
        }
    }

    fn parse_var_decl(&mut self, mode: VarMode) -> PResult<StmtKind> {
        let name = self.expect_var("a variable such as `$name`")?;
        let ty = if self.eat(&K::Colon) {
            Some(self.parse_type(true)?)
        } else {
            None
        };
        self.expect(K::Assign, "`<-`")?;
        let value = self.parse_expr_bp(0)?;
        Ok(StmtKind::VarDecl {
            mode,
            name,
            ty,
            value,
        })
    }

    fn parse_expr_or_assign(&mut self) -> PResult<StmtKind> {
        let e = self.parse_expr_bp(0)?;
        let op = match self.kind() {
            K::Assign => Some(AssignOp::Set),
            K::PlusEq => Some(AssignOp::Add),
            K::MinusEq => Some(AssignOp::Sub),
            K::StarEq => Some(AssignOp::Mul),
            K::SlashEq => Some(AssignOp::Div),
            _ => None,
        };
        let Some(op) = op else {
            return Ok(StmtKind::Expr(e));
        };
        if !is_assignable(&e) {
            return Err(ParseError {
                message: "cannot assign to this expression (use a variable, member or index)"
                    .into(),
                span: e.span,
            });
        }
        self.bump();
        let value = self.parse_expr_bp(0)?;
        Ok(StmtKind::Assign {
            target: e,
            op,
            value,
        })
    }

    fn parse_if(&mut self) -> PResult<StmtKind> {
        self.bump(); // ?
        let cond = self.parse_expr_bp(0)?;
        let body = self.parse_block()?;
        let mut branches = vec![(cond, body)];
        let mut else_block = None;
        loop {
            let (save_pos, save_prev) = (self.pos, self.prev_span);
            self.skip_newlines();
            if self.at_question_word("elif") {
                self.bump();
                self.bump();
                let c = self.parse_expr_bp(0)?;
                let b = self.parse_block()?;
                branches.push((c, b));
            } else if self.at_question_word("else") {
                self.bump();
                self.bump();
                else_block = Some(self.parse_block()?);
                break;
            } else {
                self.pos = save_pos;
                self.prev_span = save_prev;
                break;
            }
        }
        Ok(StmtKind::If {
            branches,
            else_block,
        })
    }

    fn parse_each(&mut self) -> PResult<StmtKind> {
        self.bump();
        self.expect(K::LParen, "`(`")?;
        let first = self.expect_var("a loop variable such as `$item`")?;
        let (index, item) = if self.eat(&K::Comma) {
            let second = self.expect_var("a loop variable such as `$item`")?;
            (Some(first), second)
        } else {
            (None, first)
        };
        self.expect(K::Keyword(Keyword::In), "`in`")?;
        let iter = self.parse_expr_bp(0)?;
        self.expect(K::RParen, "`)`")?;
        let body = self.parse_block()?;
        Ok(StmtKind::Each {
            index,
            item,
            iter,
            body,
        })
    }

    fn parse_try(&mut self) -> PResult<StmtKind> {
        self.bump();
        let body = self.parse_block()?;
        let mut catches = Vec::new();
        let mut finally = None;
        loop {
            let (save_pos, save_prev) = (self.pos, self.prev_span);
            self.skip_newlines();
            match self.kind().clone() {
                K::Command(n) if n == "catch" && finally.is_none() => {
                    self.bump();
                    self.expect(K::LParen, "`(`")?;
                    let name = self.expect_var("a variable such as `$e`")?;
                    self.expect(K::Colon, "`:`")?;
                    let ty = self.parse_type(false)?;
                    self.expect(K::RParen, "`)`")?;
                    let body = self.parse_block()?;
                    catches.push(Catch { name, ty, body });
                }
                K::Command(n) if n == "finally" && finally.is_none() => {
                    self.bump();
                    finally = Some(self.parse_block()?);
                }
                _ => {
                    self.pos = save_pos;
                    self.prev_span = save_prev;
                    break;
                }
            }
        }
        if catches.is_empty() && finally.is_none() {
            return Err(ParseError {
                message: "`!try` needs at least one `!catch` or a `!finally`".into(),
                span: body.span,
            });
        }
        Ok(StmtKind::Try {
            body,
            catches,
            finally,
        })
    }

    // ---- declarations ---------------------------------------------------

    fn parse_generics(&mut self) -> PResult<Vec<String>> {
        self.expect(K::Lt, "`<`")?;
        let mut names = Vec::new();
        loop {
            names.push(self.expect_ident("a type parameter name")?);
            if !self.eat(&K::Comma) {
                break;
            }
        }
        self.expect(K::Gt, "`>`")?;
        Ok(names)
    }

    fn parse_params(&mut self) -> PResult<Vec<Param>> {
        self.expect(K::LParen, "`(`")?;
        let mut params = Vec::new();
        while !self.at(&K::RParen) {
            if self.at(&K::Eof) {
                return Err(self.unexpected("`)`"));
            }
            let start = self.tok().span;
            let variadic = if self.at(&K::DotDot) && self.nth(1).kind == K::Dot {
                self.bump();
                self.bump();
                true
            } else {
                false
            };
            let name = self.expect_var("a parameter such as `$name`")?;
            let ty = if self.eat(&K::Colon) {
                Some(self.parse_type(true)?)
            } else {
                None
            };
            let default = if self.eat(&K::Eq) {
                Some(self.parse_expr_bp(0)?)
            } else {
                None
            };
            params.push(Param {
                name,
                ty,
                default,
                variadic,
                span: self.span_from(start),
            });
            if !self.eat(&K::Comma) {
                break;
            }
        }
        self.expect(K::RParen, "`)` or `,`")?;
        Ok(params)
    }

    fn parse_type(&mut self, allow_optional: bool) -> PResult<TypeRef> {
        let start = self.tok().span;
        let mut name = match self.kind().clone() {
            K::Ident(n) => {
                self.bump();
                n
            }
            K::Keyword(Keyword::None) => {
                self.bump();
                "none".to_string()
            }
            _ => return Err(self.unexpected("a type name")),
        };
        while self.at(&K::Dot) {
            self.bump();
            name.push('.');
            name.push_str(&self.expect_ident("a type name")?);
        }
        let mut args = Vec::new();
        if self.at(&K::Lt) {
            self.bump();
            loop {
                args.push(self.parse_type(true)?);
                if !self.eat(&K::Comma) {
                    break;
                }
            }
            self.expect(K::Gt, "`>`")?;
        }
        let optional = allow_optional && self.eat(&K::Question);
        Ok(TypeRef {
            name,
            args,
            optional,
            span: self.span_from(start),
        })
    }

    fn parse_task(&mut self, modifiers: Modifiers) -> PResult<TaskDecl> {
        self.bump(); // !task
        let name = self.expect_ident("a task name")?;
        let generics = if self.at(&K::Lt) {
            self.parse_generics()?
        } else {
            Vec::new()
        };
        let params = if self.at(&K::LParen) {
            Some(self.parse_params()?)
        } else {
            None
        };
        let ret = if self.eat(&K::Arrow) {
            Some(self.parse_type(true)?)
        } else {
            None
        };
        let body = if self.at(&K::LBracket) {
            Some(self.parse_block()?)
        } else {
            None
        };
        Ok(TaskDecl {
            modifiers,
            name,
            generics,
            params,
            ret,
            body,
        })
    }

    fn parse_thing(&mut self) -> PResult<ThingDecl> {
        self.bump();
        let name = self.expect_ident("a thing name")?;
        let generics = if self.at(&K::Lt) {
            self.parse_generics()?
        } else {
            Vec::new()
        };
        let mut bases = Vec::new();
        if self.eat(&K::Colon) {
            loop {
                bases.push(self.parse_type(false)?);
                if !self.eat(&K::Comma) {
                    break;
                }
            }
        }
        let (members, _) = self.parse_bracketed(|p| p.parse_member())?;
        Ok(ThingDecl {
            name,
            generics,
            bases,
            members,
        })
    }

    fn parse_member(&mut self) -> PResult<Member> {
        while matches!(self.kind(), K::DocComment(_)) {
            self.bump();
            self.skip_newlines();
        }
        let start = self.tok().span;
        let modifiers = self.parse_modifiers();
        match self.kind().clone() {
            K::Var(_) => {
                let name = self.expect_var("a field")?;
                let ty = if self.eat(&K::Colon) {
                    Some(self.parse_type(true)?)
                } else {
                    None
                };
                let default = if self.eat(&K::Assign) {
                    Some(self.parse_expr_bp(0)?)
                } else {
                    None
                };
                Ok(Member::Field {
                    modifiers,
                    name,
                    ty,
                    default,
                    span: self.span_from(start),
                })
            }
            K::Command(n) if n == "task" => Ok(Member::Task(self.parse_task(modifiers)?)),
            K::Command(n) if n == "init" => {
                self.bump();
                let params = if self.at(&K::LParen) {
                    self.parse_params()?
                } else {
                    Vec::new()
                };
                let body = self.parse_block()?;
                Ok(Member::Init {
                    params,
                    body,
                    span: self.span_from(start),
                })
            }
            _ => Err(self.unexpected("a field such as `$name`, `!task` or `!init`")),
        }
    }

    fn parse_rule(&mut self) -> PResult<RuleDecl> {
        self.bump();
        let name = self.expect_ident("a rule name")?;
        let (signatures, _) = self.parse_bracketed(|p| {
            if matches!(p.kind(), K::Command(n) if n == "task") {
                p.parse_task(Modifiers::default())
            } else {
                Err(p.unexpected("a `!task` signature"))
            }
        })?;
        Ok(RuleDecl { name, signatures })
    }

    fn parse_choice(&mut self) -> PResult<ChoiceDecl> {
        self.bump();
        let name = self.expect_ident("a choice name")?;
        let (variants, _) = self.parse_bracketed(|p| {
            let start = p.tok().span;
            let name = p.expect_ident("a variant name")?;
            let fields = if p.at(&K::LParen) {
                p.parse_params()?
            } else {
                Vec::new()
            };
            Ok(Variant {
                name,
                fields,
                span: p.span_from(start),
            })
        })?;
        Ok(ChoiceDecl { name, variants })
    }

    // ---- graphics ---------------------------------------------------------

    fn parse_args(&mut self) -> PResult<Vec<Arg>> {
        self.expect(K::LParen, "`(`")?;
        let mut args = Vec::new();
        while !self.at(&K::RParen) {
            if self.at(&K::Eof) {
                return Err(self.unexpected("`)`"));
            }
            let mut name = None;
            if let K::Ident(n) = self.kind().clone() {
                if self.nth(1).kind == K::Colon {
                    self.bump();
                    self.bump();
                    name = Some(n);
                }
            }
            let value = self.parse_expr_bp(0)?;
            args.push(Arg { name, value });
            if !self.eat(&K::Comma) {
                break;
            }
        }
        self.expect(K::RParen, "`)` or `,`")?;
        Ok(args)
    }

    fn parse_prop(&mut self) -> PResult<Prop> {
        let start = self.expect(K::Tilde, "`~`")?.span;
        let name = self.expect_ident("a property name")?;
        let args = if self.at_adjacent_lparen() {
            self.parse_args()?
        } else {
            Vec::new()
        };
        Ok(Prop {
            name,
            args,
            span: self.span_from(start),
        })
    }

    fn parse_element(&mut self) -> PResult<Element> {
        self.bump(); // *
        let name = self.expect_ident("an element name")?;
        let args = if self.at_adjacent_lparen() {
            self.parse_args()?
        } else {
            Vec::new()
        };
        let mut el = Element {
            name,
            args,
            position: None,
            props: Vec::new(),
            alias: None,
            events: Vec::new(),
            children: None,
        };
        loop {
            match self.kind().clone() {
                K::At => {
                    self.bump();
                    el.position = Some(self.parse_position()?);
                }
                K::Tilde => el.props.push(self.parse_prop()?),
                K::Keyword(Keyword::As) => {
                    self.bump();
                    el.alias = Some(self.expect_var("a variable such as `$label`")?);
                }
                K::FatArrow => el.events.push(self.parse_event()?),
                K::LBracket => {
                    el.children = Some(self.parse_block()?);
                    break;
                }
                _ => break,
            }
        }
        Ok(el)
    }

    fn parse_position(&mut self) -> PResult<Position> {
        match self.kind().clone() {
            K::LParen => {
                self.bump();
                let x = self.parse_expr_bp(0)?;
                self.expect(K::Comma, "`,`")?;
                let y = self.parse_expr_bp(0)?;
                self.expect(K::RParen, "`)`")?;
                Ok(Position::At(x, y))
            }
            K::Ident(first) => {
                self.bump();
                let mut name = first;
                while self.at(&K::Minus)
                    && !self.tok().space_before
                    && matches!(self.nth(1).kind, K::Ident(_))
                    && !self.nth(1).space_before
                {
                    self.bump();
                    name.push('-');
                    name.push_str(&self.expect_ident("an anchor name")?);
                }
                Ok(Position::Anchor(name))
            }
            _ => Err(self.unexpected("`(x, y)` or an anchor such as `center`")),
        }
    }

    fn parse_event(&mut self) -> PResult<Event> {
        let start = self.bump().span; // =>
        let name = self.expect_ident("an event name such as `click`")?;
        let args = if self.at_adjacent_lparen() {
            self.parse_args()?
        } else {
            Vec::new()
        };
        let body = self.parse_block()?;
        Ok(Event {
            name,
            args,
            body,
            span: self.span_from(start),
        })
    }

    // ---- match ------------------------------------------------------------

    fn parse_match(&mut self) -> PResult<ExprKind> {
        let subject = self.parse_expr_bp(0)?;
        let (arms, _) = self.parse_bracketed(|p| p.parse_arm())?;
        Ok(ExprKind::Match {
            subject: Box::new(subject),
            arms,
        })
    }

    fn parse_arm(&mut self) -> PResult<MatchArm> {
        let start = self.tok().span;
        let pattern = self.parse_pattern()?;
        let guard = if self.at_keyword(Keyword::When) {
            self.bump();
            Some(self.parse_expr_bp(0)?)
        } else {
            None
        };
        self.expect(K::FatArrow, "`=>`")?;
        let body = if self.at(&K::LBracket) {
            ArmBody::Block(self.parse_block()?)
        } else {
            ArmBody::Expr(self.parse_expr_bp(0)?)
        };
        Ok(MatchArm {
            pattern,
            guard,
            body,
            span: self.span_from(start),
        })
    }

    fn parse_pattern(&mut self) -> PResult<Pattern> {
        match self.kind().clone() {
            K::Ident(n) if n == "_" => {
                self.bump();
                Ok(Pattern::Wild)
            }
            K::Var(n) => {
                self.bump();
                Ok(Pattern::Bind(n))
            }
            K::Ident(n) => {
                self.bump();
                match self.kind() {
                    K::Var(_) => {
                        let name = self.expect_var("a variable")?;
                        Ok(Pattern::Typed { ty: n, name })
                    }
                    K::LParen if !self.tok().space_before => {
                        self.bump();
                        let mut args = Vec::new();
                        while !self.at(&K::RParen) {
                            if self.at(&K::Eof) {
                                return Err(self.unexpected("`)`"));
                            }
                            args.push(self.parse_pattern()?);
                            if !self.eat(&K::Comma) {
                                break;
                            }
                        }
                        self.expect(K::RParen, "`)` or `,`")?;
                        Ok(Pattern::Variant { name: n, args })
                    }
                    _ => Ok(Pattern::Variant {
                        name: n,
                        args: Vec::new(),
                    }),
                }
            }
            K::LParen => {
                self.bump();
                let mut items = Vec::new();
                while !self.at(&K::RParen) {
                    if self.at(&K::Eof) {
                        return Err(self.unexpected("`)`"));
                    }
                    items.push(self.parse_pattern()?);
                    if !self.eat(&K::Comma) {
                        break;
                    }
                }
                self.expect(K::RParen, "`)` or `,`")?;
                Ok(Pattern::Group(items))
            }
            K::Int(_)
            | K::Decimal(_)
            | K::Str(_)
            | K::Color(_)
            | K::Quantity { .. }
            | K::Minus
            | K::Keyword(Keyword::True)
            | K::Keyword(Keyword::False)
            | K::Keyword(Keyword::None) => {
                let start = self.parse_expr_bp(BP_ADD)?;
                let inclusive = match self.kind() {
                    K::DotDot => Some(false),
                    K::DotDotEq => Some(true),
                    _ => None,
                };
                match inclusive {
                    Some(inclusive) => {
                        self.bump();
                        let end = self.parse_expr_bp(BP_ADD)?;
                        Ok(Pattern::Range {
                            start,
                            end,
                            inclusive,
                        })
                    }
                    None => Ok(Pattern::Literal(start)),
                }
            }
            _ => Err(self.unexpected("a pattern")),
        }
    }

    // ---- expressions ------------------------------------------------------

    fn infix(&self) -> Option<(u8, u8, Infix)> {
        use BinOp::*;
        let bin = |l: u8, r: u8, op: BinOp| Some((l, r, Infix::Bin(op)));
        match self.kind() {
            K::Question => {
                if self.at_question_word("elif") || self.at_question_word("else") {
                    None
                } else {
                    Some((1, 0, Infix::Ternary))
                }
            }
            K::Pipe => bin(2, 3, Pipe),
            K::QuestionQuestion => bin(4, 4, Coalesce),
            K::Keyword(Keyword::Or) => bin(5, 6, Or),
            K::Keyword(Keyword::And) => bin(7, 8, And),
            K::EqEq => bin(10, 11, Eq),
            K::NotEq => bin(10, 11, NotEq),
            K::Lt => bin(10, 11, Lt),
            K::Gt => bin(10, 11, Gt),
            K::LtEq => bin(10, 11, LtEq),
            K::GtEq => bin(10, 11, GtEq),
            K::Keyword(Keyword::In) => bin(10, 11, In),
            K::Keyword(Keyword::Is) => Some((10, 11, Infix::Is)),
            K::DotDot => Some((12, 13, Infix::Range(false))),
            K::DotDotEq => Some((12, 13, Infix::Range(true))),
            K::Plus => bin(14, 15, Add),
            K::Minus => bin(14, 15, Sub),
            K::Star => bin(16, 17, Mul),
            K::Slash => bin(16, 17, Div),
            K::Percent => bin(16, 17, Mod),
            K::Ident(n) if n == "div" => bin(16, 17, IntDiv),
            K::StarStar => bin(20, 19, Pow),
            _ => None,
        }
    }

    fn parse_expr_bp(&mut self, min_bp: u8) -> PResult<Expr> {
        let mut lhs = self.parse_unary()?;
        while let Some((lbp, rbp, op)) = self.infix() {
            if lbp < min_bp {
                break;
            }
            let start = lhs.span;
            self.bump();
            lhs = match op {
                Infix::Ternary => {
                    let then = self.parse_expr_bp(0)?;
                    self.expect(K::Colon, "`:`")?;
                    let otherwise = self.parse_expr_bp(1)?;
                    Expr {
                        span: start.join(otherwise.span),
                        kind: ExprKind::Ternary {
                            cond: Box::new(lhs),
                            then: Box::new(then),
                            otherwise: Box::new(otherwise),
                        },
                    }
                }
                Infix::Is => {
                    let ty = self.parse_type(false)?;
                    Expr {
                        span: start.join(ty.span),
                        kind: ExprKind::Is {
                            expr: Box::new(lhs),
                            ty,
                        },
                    }
                }
                Infix::Range(inclusive) => {
                    let rhs = self.parse_expr_bp(rbp)?;
                    Expr {
                        span: start.join(rhs.span),
                        kind: ExprKind::Range {
                            start: Box::new(lhs),
                            end: Box::new(rhs),
                            inclusive,
                        },
                    }
                }
                Infix::Bin(op) => {
                    let rhs = self.parse_expr_bp(rbp)?;
                    Expr {
                        span: start.join(rhs.span),
                        kind: ExprKind::Binary {
                            op,
                            lhs: Box::new(lhs),
                            rhs: Box::new(rhs),
                        },
                    }
                }
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> PResult<Expr> {
        let t = self.tok().clone();
        match &t.kind {
            K::Minus => {
                self.bump();
                let e = self.parse_expr_bp(BP_NEG)?;
                Ok(Expr {
                    span: t.span.join(e.span),
                    kind: ExprKind::Unary {
                        op: UnOp::Neg,
                        expr: Box::new(e),
                    },
                })
            }
            K::Keyword(Keyword::Not) => {
                self.bump();
                let e = self.parse_expr_bp(BP_NOT)?;
                Ok(Expr {
                    span: t.span.join(e.span),
                    kind: ExprKind::Unary {
                        op: UnOp::Not,
                        expr: Box::new(e),
                    },
                })
            }
            K::Command(n) if n == "wait" => {
                self.bump();
                let e = self.parse_expr_bp(BP_NEG)?;
                Ok(Expr {
                    span: t.span.join(e.span),
                    kind: ExprKind::Wait(Box::new(e)),
                })
            }
            _ => {
                let p = self.parse_primary()?;
                self.parse_postfix(p)
            }
        }
    }

    fn parse_postfix(&mut self, mut e: Expr) -> PResult<Expr> {
        loop {
            let t = self.tok().clone();
            match &t.kind {
                K::LParen if !t.space_before => {
                    let args = self.parse_args()?;
                    e = Expr {
                        span: e.span.join(self.prev_span),
                        kind: ExprKind::Call {
                            callee: Box::new(e),
                            args,
                        },
                    };
                }
                K::LBracket if !t.space_before => {
                    self.bump();
                    let index = self.parse_expr_bp(0)?;
                    self.expect(K::RBracket, "`]`")?;
                    e = Expr {
                        span: e.span.join(self.prev_span),
                        kind: ExprKind::Index {
                            target: Box::new(e),
                            index: Box::new(index),
                        },
                    };
                }
                K::Dot | K::QuestionDot => {
                    let safe = t.kind == K::QuestionDot;
                    self.bump();
                    let name = match self.kind().clone() {
                        K::Ident(n) => {
                            self.bump();
                            n
                        }
                        K::Keyword(k) => {
                            self.bump();
                            keyword_text(k).to_string()
                        }
                        _ => return Err(self.unexpected("a member name")),
                    };
                    e = Expr {
                        span: e.span.join(self.prev_span),
                        kind: ExprKind::Member {
                            target: Box::new(e),
                            name,
                            safe,
                        },
                    };
                }
                K::Keyword(Keyword::With) => {
                    self.bump();
                    let fields = self.parse_args()?;
                    e = Expr {
                        span: e.span.join(self.prev_span),
                        kind: ExprKind::With {
                            target: Box::new(e),
                            fields,
                        },
                    };
                }
                K::Tilde if !t.space_before => {
                    self.bump();
                    let name = self.expect_ident("a style property name")?;
                    e = Expr {
                        span: e.span.join(self.prev_span),
                        kind: ExprKind::StyleMember {
                            target: Box::new(e),
                            name,
                        },
                    };
                }
                _ => break,
            }
        }
        Ok(e)
    }

    fn parse_primary(&mut self) -> PResult<Expr> {
        let t = self.tok().clone();
        let start = t.span;
        let kind = match t.kind {
            K::Int(v) => {
                self.bump();
                ExprKind::Int(v)
            }
            K::Decimal(v) => {
                self.bump();
                ExprKind::Decimal(v)
            }
            K::Quantity { value, unit } => {
                self.bump();
                ExprKind::Quantity { value, unit }
            }
            K::Color(c) => {
                self.bump();
                ExprKind::Color(c)
            }
            K::Str(parts) => {
                self.bump();
                ExprKind::Str(self.convert_str(parts))
            }
            K::Keyword(Keyword::True) => {
                self.bump();
                ExprKind::Bool(true)
            }
            K::Keyword(Keyword::False) => {
                self.bump();
                ExprKind::Bool(false)
            }
            K::Keyword(Keyword::None) => {
                self.bump();
                ExprKind::None
            }
            K::Keyword(Keyword::Me) => {
                self.bump();
                ExprKind::Me
            }
            K::Keyword(Keyword::Base) => {
                self.bump();
                ExprKind::Base
            }
            K::Var(name) => {
                if self.nth(1).kind == K::Arrow {
                    self.bump();
                    self.bump();
                    let body = self.parse_expr_bp(0)?;
                    ExprKind::Lambda {
                        params: vec![name],
                        body: Box::new(body),
                    }
                } else {
                    self.bump();
                    ExprKind::Var(name)
                }
            }
            K::Ident(name) => {
                self.bump();
                ExprKind::Ident(name)
            }
            K::LParen => return self.parse_paren(),
            K::LBrace => return self.parse_brace(),
            K::Command(name) => return self.parse_command_expr(&name),
            _ => return Err(self.unexpected("an expression")),
        };
        Ok(Expr {
            kind,
            span: self.span_from(start),
        })
    }

    fn is_lambda_paren(&self) -> bool {
        let mut i = 1;
        loop {
            match &self.nth(i).kind {
                K::RParen => return self.nth(i + 1).kind == K::Arrow,
                K::Var(_) => {
                    i += 1;
                    match &self.nth(i).kind {
                        K::Comma => i += 1,
                        K::RParen => {}
                        _ => return false,
                    }
                }
                _ => return false,
            }
        }
    }

    fn parse_paren(&mut self) -> PResult<Expr> {
        let start = self.tok().span;
        if self.is_lambda_paren() {
            self.bump();
            let mut params = Vec::new();
            while let K::Var(n) = self.kind().clone() {
                self.bump();
                params.push(n);
                if !self.eat(&K::Comma) {
                    break;
                }
            }
            self.expect(K::RParen, "`)`")?;
            self.expect(K::Arrow, "`->`")?;
            let body = self.parse_expr_bp(0)?;
            return Ok(Expr {
                kind: ExprKind::Lambda {
                    params,
                    body: Box::new(body),
                },
                span: self.span_from(start),
            });
        }
        self.bump(); // (
        if self.eat(&K::RParen) {
            return Ok(Expr {
                kind: ExprKind::Group(Vec::new()),
                span: self.span_from(start),
            });
        }
        let first = self.parse_expr_bp(0)?;
        if self.at(&K::Comma) {
            let mut items = vec![first];
            while self.eat(&K::Comma) {
                if self.at(&K::RParen) {
                    break;
                }
                items.push(self.parse_expr_bp(0)?);
            }
            self.expect(K::RParen, "`)` or `,`")?;
            Ok(Expr {
                kind: ExprKind::Group(items),
                span: self.span_from(start),
            })
        } else {
            self.expect(K::RParen, "`)`")?;
            Ok(first)
        }
    }

    fn parse_brace(&mut self) -> PResult<Expr> {
        let start = self.bump().span; // {
        if self.eat(&K::RBrace) {
            return Ok(Expr {
                kind: ExprKind::List(Vec::new()),
                span: self.span_from(start),
            });
        }
        if self.at(&K::Colon) && self.nth(1).kind == K::RBrace {
            self.bump();
            self.bump();
            return Ok(Expr {
                kind: ExprKind::Map(Vec::new()),
                span: self.span_from(start),
            });
        }
        let first = self.parse_expr_bp(0)?;
        let kind = if self.eat(&K::Colon) {
            let value = self.parse_expr_bp(0)?;
            let mut entries = vec![(first, value)];
            while self.eat(&K::Comma) {
                if self.at(&K::RBrace) {
                    break;
                }
                let k = self.parse_expr_bp(0)?;
                self.expect(K::Colon, "`:`")?;
                let v = self.parse_expr_bp(0)?;
                entries.push((k, v));
            }
            ExprKind::Map(entries)
        } else {
            let mut items = vec![first];
            while self.eat(&K::Comma) {
                if self.at(&K::RBrace) {
                    break;
                }
                items.push(self.parse_expr_bp(0)?);
            }
            ExprKind::List(items)
        };
        self.expect(K::RBrace, "`}` or `,`")?;
        Ok(Expr {
            kind,
            span: self.span_from(start),
        })
    }

    fn parse_command_expr(&mut self, name: &str) -> PResult<Expr> {
        let start = self.tok().span;
        match name {
            "new" => {
                self.bump();
                let ty = self.parse_type(false)?;
                let args = if self.at_adjacent_lparen() {
                    self.parse_args()?
                } else {
                    Vec::new()
                };
                Ok(Expr {
                    kind: ExprKind::New { ty, args },
                    span: self.span_from(start),
                })
            }
            "call" => {
                self.bump();
                let target = self.parse_unary()?;
                if matches!(target.kind, ExprKind::Call { .. }) {
                    Ok(target)
                } else {
                    Err(ParseError {
                        message: "`!call` must be followed by a call such as `!call f(1)`".into(),
                        span: target.span,
                    })
                }
            }
            "match" => {
                self.bump();
                let kind = self.parse_match()?;
                Ok(Expr {
                    kind,
                    span: self.span_from(start),
                })
            }
            n if is_statement_command(n) => Err(self.error(format!(
                "`!{n}` is a statement and cannot be used inside an expression"
            ))),
            _ => {
                self.bump();
                let args = if self.at_adjacent_lparen() {
                    Some(self.parse_args()?)
                } else {
                    None
                };
                Ok(Expr {
                    kind: ExprKind::Command {
                        name: name.to_string(),
                        args,
                    },
                    span: self.span_from(start),
                })
            }
        }
    }

    fn convert_str(&mut self, parts: Vec<StrPart>) -> Vec<StrPiece> {
        parts
            .into_iter()
            .map(|p| match p {
                StrPart::Text(t) => StrPiece::Text(t),
                StrPart::Interp { src, span } => {
                    StrPiece::Expr(Box::new(self.parse_fragment(&src, span)))
                }
            })
            .collect()
    }

    /// Parse the expression inside a string interpolation.
    fn parse_fragment(&mut self, src: &str, span: Span) -> Expr {
        let lexed = lex_fragment(src, span);
        for e in lexed.errors {
            self.errors.push(ParseError {
                message: e.message,
                span: e.span,
            });
        }
        let mut sub = Parser::new(lexed.tokens);
        let expr = match sub.parse_expr_bp(0) {
            Ok(e) => {
                if !sub.at(&K::Eof) {
                    let err = sub.error(format!(
                        "unexpected {} inside `{{}}` of a string",
                        describe(sub.kind())
                    ));
                    sub.errors.push(err);
                }
                e
            }
            Err(e) => {
                sub.errors.push(e);
                Expr {
                    kind: ExprKind::Error,
                    span,
                }
            }
        };
        self.errors.extend(sub.errors);
        expr
    }
}
