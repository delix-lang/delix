//! Token definitions for Delix.

/// A region of source text. `start`/`end` are byte offsets; `line`/`col`
/// are 1-based and refer to the start of the region (`col` counts characters).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: u32,
    pub col: u32,
}

impl Span {
    /// Region from the start of `self` to the end of `other`.
    pub fn join(self, other: Span) -> Span {
        Span {
            start: self.start,
            end: other.end.max(self.end),
            line: self.line,
            col: self.col,
        }
    }
}

/// Unit suffix of a quantity literal such as `500ms` or `50pct`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Px,
    Ms,
    S,
    Pct,
    Deg,
}

/// Reserved words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    And,
    Or,
    Not,
    In,
    Is,
    True,
    False,
    None,
    Me,
    Base,
    When,
    As,
    Of,
    With,
}

impl Keyword {
    pub fn parse(s: &str) -> Option<Keyword> {
        Some(match s {
            "and" => Keyword::And,
            "or" => Keyword::Or,
            "not" => Keyword::Not,
            "in" => Keyword::In,
            "is" => Keyword::Is,
            "true" => Keyword::True,
            "false" => Keyword::False,
            "none" => Keyword::None,
            "me" => Keyword::Me,
            "base" => Keyword::Base,
            "when" => Keyword::When,
            "as" => Keyword::As,
            "of" => Keyword::Of,
            "with" => Keyword::With,
            _ => return None,
        })
    }
}

/// A piece of a string literal.
#[derive(Debug, Clone, PartialEq)]
pub enum StrPart {
    /// Literal text (escapes already resolved).
    Text(String),
    /// Source of an interpolation `{...}`; lex it with [`crate::lex_fragment`].
    Interp { src: String, span: Span },
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // literals
    Int(i64),
    Decimal(f64),
    Quantity {
        value: f64,
        unit: Unit,
    },
    /// `#rrggbbaa` packed as `0xRRGGBBAA`.
    Color(u32),
    Str(Vec<StrPart>),

    // names
    Ident(String),
    /// `$name` (stored without the `$`).
    Var(String),
    /// `!name` (stored without the `!`).
    Command(String),
    Keyword(Keyword),

    // delimiters
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,

    // punctuation
    Comma,
    Colon,
    Dot,
    DotDot,
    DotDotEq,
    At,
    Tilde,
    Question,
    QuestionQuestion,
    QuestionDot,

    // operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    StarStar,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    EqEq,
    NotEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    /// `<-`
    Assign,
    /// `->`
    Arrow,
    /// `=>`
    FatArrow,
    /// `|>`
    Pipe,
    /// `=`
    Eq,

    /// `/// text`
    DocComment(String),
    /// End of a statement (collapsed; see the lexical rules in `docs/SPEC.md`).
    Newline,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    /// True if whitespace, a comment or a newline precedes this token.
    /// The parser uses it to tell an index `$a[0]` from a block `$a [`.
    pub space_before: bool,
}
