//! Syntax tree for Delix (see `docs/GRAMMAR.md`).
//!
//! Notes for later stages:
//! * `$x <- value` is always parsed as [`StmtKind::Assign`] with [`AssignOp::Set`];
//!   semantic analysis decides whether it declares a new variable or updates one.
//!   [`StmtKind::VarDecl`] is produced only for `!fixed`, `!live` and typed declarations.
//! * A parenthesised single expression `(e)` is just `e`; `(a, b)` is a [`ExprKind::Group`].

mod pretty;

pub use delix_lexer::{Span, Unit};

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub stmts: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
    /// `///` lines directly before the statement.
    pub docs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UsePath {
    /// `!use std.math`
    Module(Vec<String>),
    /// `!use "other.dlx"`
    File(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarMode {
    Let,
    Fixed,
    Live,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Use(UsePath),
    App {
        title: Expr,
        body: Block,
    },
    Window {
        title: Expr,
        props: Vec<Prop>,
        body: Block,
    },
    VarDecl {
        mode: VarMode,
        name: String,
        ty: Option<TypeRef>,
        value: Expr,
    },
    Assign {
        target: Expr,
        op: AssignOp,
        value: Expr,
    },
    If {
        /// `?` and every `?elif`, in order.
        branches: Vec<(Expr, Block)>,
        else_block: Option<Block>,
    },
    Repeat {
        count: Expr,
        body: Block,
    },
    While {
        cond: Expr,
        body: Block,
    },
    Each {
        index: Option<String>,
        item: String,
        iter: Expr,
        body: Block,
    },
    Stop,
    Skip,
    Give(Option<Expr>),
    Fail(Expr),
    Try {
        body: Block,
        catches: Vec<Catch>,
        finally: Option<Block>,
    },
    Spawn(Block),
    Timer {
        /// `true` for `!every`, `false` for `!after`.
        repeating: bool,
        delay: Expr,
        body: Block,
    },
    Open(Expr),
    Close(Expr),
    Task(TaskDecl),
    Thing(ThingDecl),
    Rule(RuleDecl),
    Record(RecordDecl),
    Choice(ChoiceDecl),
    Part(PartDecl),
    Style(StyleDecl),
    Theme(ThemeDecl),
    Element(Element),
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Catch {
    pub name: String,
    pub ty: TypeRef,
    pub body: Block,
}

// ---- types and declarations ------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct TypeRef {
    /// Possibly dotted, e.g. `count` or `ui.Color`.
    pub name: String,
    pub args: Vec<TypeRef>,
    /// `T?`
    pub optional: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Option<TypeRef>,
    pub default: Option<Expr>,
    /// `...$rest`
    pub variadic: bool,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub hidden: bool,
    pub shared: bool,
    pub over: bool,
    pub is_async: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskDecl {
    pub modifiers: Modifiers,
    pub name: String,
    pub generics: Vec<String>,
    /// `None` for a computed property such as `!task info -> word [ ... ]`.
    pub params: Option<Vec<Param>>,
    pub ret: Option<TypeRef>,
    /// `None` for a signature (inside a `!rule`).
    pub body: Option<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThingDecl {
    pub name: String,
    pub generics: Vec<String>,
    pub bases: Vec<TypeRef>,
    pub members: Vec<Member>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Member {
    Field {
        modifiers: Modifiers,
        name: String,
        ty: Option<TypeRef>,
        default: Option<Expr>,
        span: Span,
    },
    Task(TaskDecl),
    Init {
        params: Vec<Param>,
        body: Block,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuleDecl {
    pub name: String,
    pub signatures: Vec<TaskDecl>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordDecl {
    pub name: String,
    pub fields: Vec<Param>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub name: String,
    pub fields: Vec<Param>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceDecl {
    pub name: String,
    pub variants: Vec<Variant>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StyleDecl {
    pub name: String,
    pub props: Vec<Prop>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeDecl {
    pub name: String,
    pub body: Block,
}

// ---- graphics ---------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub name: String,
    pub args: Vec<Arg>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Position {
    /// `@ (x, y)`
    At(Expr, Expr),
    /// `@ center`, `@ top-left`
    Anchor(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub name: String,
    pub args: Vec<Arg>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    /// `text`, `row`, `Counter` ...
    pub name: String,
    pub args: Vec<Arg>,
    pub position: Option<Position>,
    pub props: Vec<Prop>,
    /// `as $label`
    pub alias: Option<String>,
    pub events: Vec<Event>,
    pub children: Option<Block>,
}

// ---- expressions -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StrPiece {
    Text(String),
    Expr(Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    /// `a div b`
    IntDiv,
    Eq,
    NotEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    And,
    Or,
    In,
    /// `a ?? b`
    Coalesce,
    /// `a |> f`
    Pipe,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: ArmBody,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArmBody {
    Expr(Expr),
    Block(Block),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    /// `_`
    Wild,
    /// A literal expression (`0`, `"a"`, `true`, `none`, `-1`).
    Literal(Expr),
    Range {
        start: Expr,
        end: Expr,
        inclusive: bool,
    },
    /// `$x`
    Bind(String),
    /// `word $w`
    Typed { ty: String, name: String },
    /// `Circle($r)` or a bare name such as `Empty`.
    Variant { name: String, args: Vec<Pattern> },
    /// `($a, $b)`
    Group(Vec<Pattern>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Int(i64),
    Decimal(f64),
    Quantity {
        value: f64,
        unit: Unit,
    },
    /// `0xRRGGBBAA`
    Color(u32),
    Str(Vec<StrPiece>),
    Bool(bool),
    None,
    Me,
    Base,
    Var(String),
    Ident(String),
    Group(Vec<Expr>),
    List(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    Unary {
        op: UnOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
    },
    Ternary {
        cond: Box<Expr>,
        then: Box<Expr>,
        otherwise: Box<Expr>,
    },
    Is {
        expr: Box<Expr>,
        ty: TypeRef,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Arg>,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
    Member {
        target: Box<Expr>,
        name: String,
        /// `?.`
        safe: bool,
    },
    /// `$label~ink`
    StyleMember {
        target: Box<Expr>,
        name: String,
    },
    /// `$p with (x: 5.0)`
    With {
        target: Box<Expr>,
        fields: Vec<Arg>,
    },
    Lambda {
        params: Vec<String>,
        body: Box<Expr>,
    },
    New {
        ty: TypeRef,
        args: Vec<Arg>,
    },
    /// `!print("x")`, `!len($a)`, `!to(word, $n)` ... `args` is `None` without parentheses.
    Command {
        name: String,
        args: Option<Vec<Arg>>,
    },
    Wait(Box<Expr>),
    Match {
        subject: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    /// Placeholder left where the parser recovered from an error.
    Error,
}
