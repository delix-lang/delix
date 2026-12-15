use crate::token::{Keyword, Keyword as Kw, Span, StrPart, Token, TokenKind, Unit};

/// A problem found while lexing. Lexing continues after an error.
#[derive(Debug, Clone, PartialEq)]
pub struct LexError {
    pub message: String,
    pub span: Span,
}

impl LexError {
    /// Human readable report with the offending source line.
    pub fn render(&self, file: &str, src: &str) -> String {
        render_diagnostic(&self.message, self.span, file, src)
    }
}

/// Formats `error: message` with the source line and a caret under `span`.
pub fn render_diagnostic(message: &str, span: Span, file: &str, src: &str) -> String {
    render_diagnostic_as("error", message, span, file, src)
}

/// Like [`render_diagnostic`] with a custom label such as `warning`.
pub fn render_diagnostic_as(
    label: &str,
    message: &str,
    span: Span,
    file: &str,
    src: &str,
) -> String {
    let line_no = span.line as usize;
    let text = src.lines().nth(line_no.saturating_sub(1)).unwrap_or("");
    let width = line_no.to_string().len();
    let pad = " ".repeat(width);
    let col = span.col.saturating_sub(1) as usize;
    let span_chars = src
        .get(span.start..span.end)
        .map_or(1, |s| s.lines().next().unwrap_or("").chars().count());
    let carets = "^".repeat(span_chars.max(1));
    format!(
        "{label}: {message}\n{pad}--> {file}:{line}:{col1}\n{pad} |\n{line} | {text}\n{pad} | {sp}{carets}\n",
        line = line_no,
        col1 = span.col,
        sp = " ".repeat(col),
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct LexResult {
    /// Always ends with [`TokenKind::Eof`].
    pub tokens: Vec<Token>,
    pub errors: Vec<LexError>,
}

/// Lex a whole source file.
pub fn lex(src: &str) -> LexResult {
    Lexer::new(src).run()
}

/// Lex the source of a string interpolation. `origin` is the span reported
/// by [`StrPart::Interp`]; token spans are shifted to match the real file.
pub fn lex_fragment(src: &str, origin: Span) -> LexResult {
    let mut r = lex(src);
    for t in &mut r.tokens {
        t.span = shift(t.span, origin);
    }
    for e in &mut r.errors {
        e.span = shift(e.span, origin);
    }
    r
}

fn shift(s: Span, o: Span) -> Span {
    Span {
        start: o.start + s.start,
        end: o.start + s.end,
        line: o.line + s.line - 1,
        col: if s.line == 1 {
            o.col + s.col - 1
        } else {
            s.col
        },
    }
}

#[derive(Clone, Copy)]
struct Mark {
    byte: usize,
    line: u32,
    col: u32,
}

struct Lexer {
    chars: Vec<char>,
    offsets: Vec<usize>,
    pos: usize,
    line: u32,
    col: u32,
    tokens: Vec<Token>,
    errors: Vec<LexError>,
    stack: Vec<(char, Span)>,
    pending_nl: Option<Span>,
    space_before: bool,
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    // U+200C (ZWNJ) is common inside Persian words.
    c.is_alphanumeric() || c == '_' || c == '\u{200c}'
}

/// Tokens that, when ending a line, continue the statement on the next line.
fn ends_continuation(k: &TokenKind) -> bool {
    use TokenKind::*;
    matches!(
        k,
        Plus | Minus
            | Star
            | Slash
            | Percent
            | StarStar
            | PlusEq
            | MinusEq
            | StarEq
            | SlashEq
            | EqEq
            | NotEq
            | Lt
            | Gt
            | LtEq
            | GtEq
            | Assign
            | Arrow
            | FatArrow
            | Pipe
            | Eq
            | Comma
            | Colon
            | Question
            | QuestionQuestion
            | QuestionDot
            | Dot
            | At
            | LBracket
            | Keyword(Kw::And)
            | Keyword(Kw::Or)
            | Keyword(Kw::Not)
            | Keyword(Kw::In)
            | Keyword(Kw::Is)
    )
}

/// Tokens that, when starting a line, continue the previous statement.
fn starts_continuation(k: &TokenKind) -> bool {
    use TokenKind::*;
    matches!(
        k,
        Tilde
            | At
            | FatArrow
            | Pipe
            | Dot
            | QuestionQuestion
            | QuestionDot
            | RBracket
            | RParen
            | RBrace
            | Keyword(Kw::As)
            | Keyword(Kw::And)
            | Keyword(Kw::Or)
    )
}

impl Lexer {
    fn new(src: &str) -> Lexer {
        let mut offsets: Vec<usize> = src.char_indices().map(|(i, _)| i).collect();
        offsets.push(src.len());
        Lexer {
            chars: src.chars().collect(),
            offsets,
            pos: 0,
            line: 1,
            col: 1,
            tokens: Vec::new(),
            errors: Vec::new(),
            stack: Vec::new(),
            pending_nl: None,
            space_before: true,
        }
    }

    // ---- cursor helpers -------------------------------------------------

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.chars.get(self.pos + n).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn eat(&mut self, ch: char) -> bool {
        if self.peek() == Some(ch) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn mark(&self) -> Mark {
        Mark {
            byte: self.offsets[self.pos],
            line: self.line,
            col: self.col,
        }
    }

    fn span_from(&self, m: Mark) -> Span {
        Span {
            start: m.byte,
            end: self.offsets[self.pos],
            line: m.line,
            col: m.col,
        }
    }

    fn error(&mut self, message: impl Into<String>, span: Span) {
        self.errors.push(LexError {
            message: message.into(),
            span,
        });
    }

    // ---- main loop ------------------------------------------------------

    fn run(mut self) -> LexResult {
        loop {
            self.skip_trivia();
            let Some(c) = self.peek() else { break };
            let m = self.mark();
            if c == '\n' {
                self.bump();
                self.on_newline(m);
                self.space_before = true;
                continue;
            }
            if let Some(kind) = self.lex_token(c, m) {
                let span = self.span_from(m);
                self.push(kind, span);
            }
        }
        for (open, span) in std::mem::take(&mut self.stack) {
            self.error(format!("unclosed `{open}`"), span);
        }
        let end = self.mark();
        let span = Span {
            start: end.byte,
            end: end.byte,
            line: end.line,
            col: end.col,
        };
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            span,
            space_before: true,
        });
        LexResult {
            tokens: self.tokens,
            errors: self.errors,
        }
    }

    fn push(&mut self, kind: TokenKind, span: Span) {
        if let Some(nl) = self.pending_nl.take() {
            if !starts_continuation(&kind) {
                self.tokens.push(Token {
                    kind: TokenKind::Newline,
                    span: nl,
                    space_before: true,
                });
            }
        }
        let space_before = self.space_before;
        self.space_before = false;
        self.tokens.push(Token {
            kind,
            span,
            space_before,
        });
    }

    fn on_newline(&mut self, m: Mark) {
        if self.pending_nl.is_some() {
            return;
        }
        if matches!(self.stack.last(), Some(('(', _)) | Some(('{', _))) {
            return;
        }
        match self.tokens.last() {
            None => {}
            Some(t) if ends_continuation(&t.kind) => {}
            Some(_) => {
                self.pending_nl = Some(Span {
                    start: m.byte,
                    end: m.byte + 1,
                    line: m.line,
                    col: m.col,
                });
            }
        }
    }

    fn skip_trivia(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c != '\n' && c.is_whitespace() => {
                    self.bump();
                    self.space_before = true;
                }
                Some('/') if self.peek_at(1) == Some('/') => {
                    if self.peek_at(2) == Some('/') && self.peek_at(3) != Some('/') {
                        return; // doc comment: a real token
                    }
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                    self.space_before = true;
                }
                Some('/') if self.peek_at(1) == Some('*') => {
                    self.block_comment();
                    self.space_before = true;
                }
                _ => return,
            }
        }
    }

    fn block_comment(&mut self) {
        let m = self.mark();
        self.bump();
        self.bump();
        let mut depth = 1;
        while depth > 0 {
            match (self.peek(), self.peek_at(1)) {
                (None, _) => {
                    let sp = self.span_from(m);
                    self.error("unterminated block comment", sp);
                    return;
                }
                (Some('/'), Some('*')) => {
                    self.bump();
                    self.bump();
                    depth += 1;
                }
                (Some('*'), Some('/')) => {
                    self.bump();
                    self.bump();
                    depth -= 1;
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    fn lex_token(&mut self, c: char, m: Mark) -> Option<TokenKind> {
        match c {
            '"' => Some(self.lex_string(m)),
            '0'..='9' => Some(self.lex_number(m)),
            '#' => self.lex_color(m),
            '$' => self.lex_var(m),
            '!' => self.lex_bang(m),
            '/' if self.peek_at(1) == Some('/') => Some(self.lex_doc_comment()),
            c if is_ident_start(c) => {
                let name = self.read_ident();
                Some(match Keyword::parse(&name) {
                    Some(k) => TokenKind::Keyword(k),
                    None => TokenKind::Ident(name),
                })
            }
            _ => self.lex_symbol(c, m),
        }
    }

    fn read_ident(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if is_ident_continue(c) {
                s.push(c);
                self.bump();
            } else {
                break;
            }
        }
        s
    }

    fn lex_doc_comment(&mut self) -> TokenKind {
        self.bump();
        self.bump();
        self.bump();
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if c == '\n' {
                break;
            }
            s.push(c);
            self.bump();
        }
        TokenKind::DocComment(s.trim().to_string())
    }

    fn lex_var(&mut self, m: Mark) -> Option<TokenKind> {
        self.bump();
        if self.peek().is_some_and(is_ident_start) {
            Some(TokenKind::Var(self.read_ident()))
        } else {
            let sp = self.span_from(m);
            self.error("expected a variable name after `$`", sp);
            None
        }
    }

    fn lex_bang(&mut self, m: Mark) -> Option<TokenKind> {
        self.bump();
        if self.eat('=') {
            Some(TokenKind::NotEq)
        } else if self.peek().is_some_and(is_ident_start) {
            Some(TokenKind::Command(self.read_ident()))
        } else {
            let sp = self.span_from(m);
            self.error("`!` must be followed by a command name or `=`", sp);
            None
        }
    }

    fn lex_color(&mut self, m: Mark) -> Option<TokenKind> {
        self.bump();
        let mut hex = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_hexdigit() {
                hex.push(c);
                self.bump();
            } else {
                break;
            }
        }
        let mut trailing = false;
        while self.peek().is_some_and(is_ident_continue) {
            trailing = true;
            self.bump();
        }
        let sp = self.span_from(m);
        if hex.is_empty() || trailing || !matches!(hex.len(), 3 | 4 | 6 | 8) {
            self.error(
                "invalid color literal (use #rgb, #rgba, #rrggbb or #rrggbbaa)",
                sp,
            );
            return None;
        }
        let expanded: String = if hex.len() <= 4 {
            hex.chars().flat_map(|c| [c, c]).collect()
        } else {
            hex
        };
        let mut value = u32::from_str_radix(&expanded, 16).unwrap_or(0);
        if expanded.len() == 6 {
            value = (value << 8) | 0xFF;
        }
        Some(TokenKind::Color(value))
    }

    // ---- numbers --------------------------------------------------------

    fn read_digits(&mut self, out: &mut String) {
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                out.push(c);
                self.bump();
            } else if c == '_' && self.peek_at(1).is_some_and(|d| d.is_ascii_digit()) {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn lex_number(&mut self, m: Mark) -> TokenKind {
        if self.peek() == Some('0') {
            let radix = match self.peek_at(1) {
                Some('x') | Some('X') => 16,
                Some('b') | Some('B') => 2,
                _ => 0,
            };
            if radix != 0 && self.peek_at(2).is_some_and(|c| c.is_digit(radix)) {
                self.bump();
                self.bump();
                let mut digits = String::new();
                while let Some(c) = self.peek() {
                    if c.is_digit(radix) {
                        digits.push(c);
                        self.bump();
                    } else if c == '_' && self.peek_at(1).is_some_and(|d| d.is_digit(radix)) {
                        self.bump();
                    } else {
                        break;
                    }
                }
                return match i64::from_str_radix(&digits, radix) {
                    Ok(v) => TokenKind::Int(v),
                    Err(_) => {
                        let sp = self.span_from(m);
                        self.error("integer literal is too large", sp);
                        TokenKind::Int(0)
                    }
                };
            }
        }

        let mut text = String::new();
        self.read_digits(&mut text);
        let mut is_decimal = false;
        if self.peek() == Some('.') && self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
            is_decimal = true;
            text.push('.');
            self.bump();
            self.read_digits(&mut text);
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            let sign = matches!(self.peek_at(1), Some('+') | Some('-'));
            let digit_at = if sign { 2 } else { 1 };
            if self.peek_at(digit_at).is_some_and(|d| d.is_ascii_digit()) {
                is_decimal = true;
                text.push('e');
                self.bump();
                if sign {
                    text.push(self.bump().unwrap_or('+'));
                }
                self.read_digits(&mut text);
            }
        }

        let mut unit = None;
        if self.peek().is_some_and(|c| c.is_alphabetic()) {
            let mut s = String::new();
            while let Some(c) = self.peek() {
                if c.is_alphanumeric() || c == '_' {
                    s.push(c);
                    self.bump();
                } else {
                    break;
                }
            }
            unit = match s.as_str() {
                "px" => Some(Unit::Px),
                "ms" => Some(Unit::Ms),
                "s" => Some(Unit::S),
                "pct" => Some(Unit::Pct),
                "deg" => Some(Unit::Deg),
                _ => {
                    let sp = self.span_from(m);
                    self.error(
                        format!("unknown number suffix `{s}` (expected px, ms, s, pct or deg)"),
                        sp,
                    );
                    None
                }
            };
        }

        if let Some(unit) = unit {
            return TokenKind::Quantity {
                value: text.parse().unwrap_or(0.0),
                unit,
            };
        }
        if is_decimal {
            return TokenKind::Decimal(text.parse().unwrap_or(0.0));
        }
        match text.parse::<i64>() {
            Ok(v) => TokenKind::Int(v),
            Err(_) => {
                let sp = self.span_from(m);
                self.error("integer literal is too large", sp);
                TokenKind::Int(0)
            }
        }
    }

    // ---- strings --------------------------------------------------------

    fn lex_string(&mut self, m: Mark) -> TokenKind {
        let triple = self.peek_at(1) == Some('"') && self.peek_at(2) == Some('"');
        let quotes = if triple { 3 } else { 1 };
        for _ in 0..quotes {
            self.bump();
        }
        let cm = self.mark();
        let origin = Span {
            start: cm.byte,
            end: cm.byte,
            line: cm.line,
            col: cm.col,
        };
        let (raw, terminated) = self.scan_raw(triple);
        if !terminated {
            let sp = self.span_from(m);
            let hint = if triple {
                "unterminated string literal"
            } else {
                "unterminated string literal (use \"\"\" for multi-line text)"
            };
            self.error(hint, sp);
        }
        let parts = if triple {
            self.process(&dedent(&raw), origin, false)
        } else {
            self.process(&raw, origin, true)
        };
        TokenKind::Str(parts)
    }

    /// Collects the raw text up to the closing quote(s), keeping escapes and
    /// interpolations verbatim. Returns `(raw, terminated)`.
    fn scan_raw(&mut self, triple: bool) -> (String, bool) {
        let mut raw = String::new();
        loop {
            match self.peek() {
                None => return (raw, false),
                Some('\n') if !triple => return (raw, false),
                Some('\r') if triple => {
                    self.bump();
                }
                Some('"') => {
                    if triple {
                        if self.peek_at(1) == Some('"') && self.peek_at(2) == Some('"') {
                            for _ in 0..3 {
                                self.bump();
                            }
                            return (raw, true);
                        }
                        raw.push('"');
                        self.bump();
                    } else {
                        self.bump();
                        return (raw, true);
                    }
                }
                Some('\\') => {
                    raw.push('\\');
                    self.bump();
                    if let Some(c) = self.peek() {
                        if c != '\n' || triple {
                            raw.push(c);
                            self.bump();
                        }
                    }
                }
                Some('{') => {
                    raw.push('{');
                    self.bump();
                    if !self.scan_interp(&mut raw, triple) {
                        return (raw, false);
                    }
                }
                Some(c) => {
                    raw.push(c);
                    self.bump();
                }
            }
        }
    }

    fn scan_interp(&mut self, raw: &mut String, triple: bool) -> bool {
        let mut depth = 1;
        loop {
            match self.peek() {
                None => return false,
                Some('\n') if !triple => return false,
                Some('"') => {
                    raw.push('"');
                    self.bump();
                    if !self.scan_nested_string(raw, triple) {
                        return false;
                    }
                }
                Some('{') => {
                    depth += 1;
                    raw.push('{');
                    self.bump();
                }
                Some('}') => {
                    depth -= 1;
                    raw.push('}');
                    self.bump();
                    if depth == 0 {
                        return true;
                    }
                }
                Some(c) => {
                    raw.push(c);
                    self.bump();
                }
            }
        }
    }

    fn scan_nested_string(&mut self, raw: &mut String, triple: bool) -> bool {
        loop {
            match self.peek() {
                None => return false,
                Some('\n') if !triple => return false,
                Some('\\') => {
                    raw.push('\\');
                    self.bump();
                    if let Some(c) = self.peek() {
                        if c != '\n' {
                            raw.push(c);
                            self.bump();
                        }
                    }
                }
                Some('{') => {
                    raw.push('{');
                    self.bump();
                    if !self.scan_interp(raw, triple) {
                        return false;
                    }
                }
                Some('"') => {
                    raw.push('"');
                    self.bump();
                    return true;
                }
                Some(c) => {
                    raw.push(c);
                    self.bump();
                }
            }
        }
    }

    /// Resolves escapes and splits interpolations. When `exact` is true the
    /// interpolation spans are precise; otherwise they point at the string.
    fn process(&mut self, raw: &str, origin: Span, exact: bool) -> Vec<StrPart> {
        let cs: Vec<char> = raw.chars().collect();
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut i = 0;
        while i < cs.len() {
            match cs[i] {
                '\\' => {
                    i += 1;
                    match cs.get(i) {
                        Some('n') => text.push('\n'),
                        Some('t') => text.push('\t'),
                        Some('r') => text.push('\r'),
                        Some('0') => text.push('\0'),
                        Some(&c @ ('\\' | '"' | '{' | '}')) => text.push(c),
                        Some('u') => {
                            let mut ok = false;
                            if cs.get(i + 1) == Some(&'{') {
                                let mut j = i + 2;
                                let mut hex = String::new();
                                while j < cs.len() && cs[j] != '}' {
                                    hex.push(cs[j]);
                                    j += 1;
                                }
                                if j < cs.len() {
                                    if let Some(ch) =
                                        u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                                    {
                                        text.push(ch);
                                        ok = true;
                                    }
                                    i = j;
                                }
                            }
                            if !ok {
                                self.error("invalid unicode escape (use \\u{XXXX})", origin);
                            }
                        }
                        Some(other) => {
                            self.error(format!("unknown escape `\\{other}`"), origin);
                        }
                        None => {
                            self.error("string ends with a lone `\\`", origin);
                        }
                    }
                    i += 1;
                }
                '{' => match find_interp_end(&cs, i + 1) {
                    Some(end) => {
                        let src: String = cs[i + 1..end].iter().collect();
                        if src.trim().is_empty() {
                            self.error("empty interpolation `{}`", origin);
                        } else {
                            if !text.is_empty() {
                                parts.push(StrPart::Text(std::mem::take(&mut text)));
                            }
                            let span = if exact {
                                let off: usize = cs[..=i].iter().map(|c| c.len_utf8()).sum();
                                Span {
                                    start: origin.start + off,
                                    end: origin.start + off + src.len(),
                                    line: origin.line,
                                    col: origin.col + i as u32 + 1,
                                }
                            } else {
                                origin
                            };
                            parts.push(StrPart::Interp { src, span });
                        }
                        i = end + 1;
                    }
                    None => {
                        text.push('{');
                        i += 1;
                    }
                },
                c => {
                    text.push(c);
                    i += 1;
                }
            }
        }
        if !text.is_empty() || parts.is_empty() {
            parts.push(StrPart::Text(text));
        }
        parts
    }

    // ---- symbols --------------------------------------------------------

    fn lex_symbol(&mut self, c: char, m: Mark) -> Option<TokenKind> {
        use TokenKind::*;
        self.bump();
        let kind = match c {
            '(' | '[' | '{' => {
                let sp = self.span_from(m);
                self.stack.push((c, sp));
                match c {
                    '(' => LParen,
                    '[' => LBracket,
                    _ => LBrace,
                }
            }
            ')' | ']' | '}' => {
                let open = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if matches!(self.stack.last(), Some((o, _)) if *o == open) {
                    self.stack.pop();
                } else {
                    let sp = self.span_from(m);
                    self.error(format!("unmatched `{c}`"), sp);
                    return None;
                }
                match c {
                    ')' => RParen,
                    ']' => RBracket,
                    _ => RBrace,
                }
            }
            ',' => Comma,
            ':' => Colon,
            '@' => At,
            '~' => Tilde,
            '%' => Percent,
            '.' => {
                if self.eat('.') {
                    if self.eat('=') {
                        DotDotEq
                    } else {
                        DotDot
                    }
                } else {
                    Dot
                }
            }
            '?' => {
                if self.eat('?') {
                    QuestionQuestion
                } else if self.eat('.') {
                    QuestionDot
                } else {
                    Question
                }
            }
            '+' => {
                if self.eat('=') {
                    PlusEq
                } else {
                    Plus
                }
            }
            '-' => {
                if self.eat('>') {
                    Arrow
                } else if self.eat('=') {
                    MinusEq
                } else {
                    Minus
                }
            }
            '*' => {
                if self.eat('*') {
                    StarStar
                } else if self.eat('=') {
                    StarEq
                } else {
                    Star
                }
            }
            '/' => {
                if self.eat('=') {
                    SlashEq
                } else {
                    Slash
                }
            }
            '<' => {
                if self.eat('-') {
                    Assign
                } else if self.eat('=') {
                    LtEq
                } else {
                    Lt
                }
            }
            '>' => {
                if self.eat('=') {
                    GtEq
                } else {
                    Gt
                }
            }
            '=' => {
                if self.eat('=') {
                    EqEq
                } else if self.eat('>') {
                    FatArrow
                } else {
                    Eq
                }
            }
            '|' => {
                if self.eat('>') {
                    Pipe
                } else {
                    let sp = self.span_from(m);
                    self.error("unexpected `|` (did you mean `|>`?)", sp);
                    return None;
                }
            }
            ';' => {
                let sp = self.span_from(m);
                self.error(
                    "Delix does not use `;` - end a statement with a new line",
                    sp,
                );
                return None;
            }
            other => {
                let sp = self.span_from(m);
                self.error(format!("unexpected character `{other}`"), sp);
                return None;
            }
        };
        Some(kind)
    }
}

/// Index of the `}` matching an interpolation that starts at `start`.
fn find_interp_end(cs: &[char], start: usize) -> Option<usize> {
    let mut depth = 1;
    let mut i = start;
    while i < cs.len() {
        match cs[i] {
            '"' => i = skip_string(cs, i + 1)?,
            '{' => {
                depth += 1;
                i += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// Index just after the closing quote of a string whose body starts at `i`.
fn skip_string(cs: &[char], mut i: usize) -> Option<usize> {
    while i < cs.len() {
        match cs[i] {
            '\\' => i += 2,
            '{' => i = find_interp_end(cs, i + 1)? + 1,
            '"' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

/// Removes the common indentation of a multi-line string and the blank
/// first/last lines that surround the text.
fn dedent(raw: &str) -> String {
    let mut lines: Vec<&str> = raw.split('\n').collect();
    if lines.len() > 1 && lines[0].trim().is_empty() {
        lines.remove(0);
    }
    if lines.len() > 1 && lines[lines.len() - 1].trim().is_empty() {
        lines.pop();
    }
    let indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.chars().take_while(|c| c.is_whitespace()).count())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|l| {
            if l.trim().is_empty() {
                String::new()
            } else {
                l.chars().skip(indent).collect()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
