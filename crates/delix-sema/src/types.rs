//! The types the analyzer knows about.

use delix_ast::{BinOp, TypeRef};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    None,
    Bool,
    Int,
    Decimal,
    Str,
    List,
    Group,
    Range,
    Task,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::None => "none",
            Kind::Bool => "flag",
            Kind::Int => "count",
            Kind::Decimal => "decimal",
            Kind::Str => "word",
            Kind::List => "list",
            Kind::Group => "group",
            Kind::Range => "range",
            Kind::Task => "task",
        }
    }
}

/// What is known about the type of an expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    /// Unknown: nothing is checked.
    Any,
    One(Kind),
    /// A value of the kind or `none` (`T?`).
    Maybe(Kind),
}

impl Ty {
    pub fn name(self) -> String {
        match self {
            Ty::Any => "any".to_string(),
            Ty::One(k) => k.name().to_string(),
            Ty::Maybe(k) => format!("{}?", k.name()),
        }
    }

    /// The type written in a program. Names that are not built-in types
    /// (user types, generics) are `Any`.
    pub fn from_type_ref(t: &TypeRef) -> Ty {
        let kind = match t.name.as_str() {
            "count" => Kind::Int,
            "decimal" => Kind::Decimal,
            "word" => Kind::Str,
            "flag" => Kind::Bool,
            "none" => Kind::None,
            "list" => Kind::List,
            "group" => Kind::Group,
            "range" => Kind::Range,
            "task" => Kind::Task,
            _ => return Ty::Any,
        };
        if t.optional && kind != Kind::None {
            Ty::Maybe(kind)
        } else {
            Ty::One(kind)
        }
    }
}

/// Can a value of type `actual` be stored where `declared` is expected?
/// A `count` is accepted for a `decimal`. Unknown types always fit.
pub fn compatible(declared: Ty, actual: Ty) -> bool {
    let one = |d: Kind, a: Kind| d == a || (d == Kind::Decimal && a == Kind::Int);
    match (declared, actual) {
        (Ty::Any, _) | (_, Ty::Any) => true,
        (Ty::One(d), Ty::One(a)) => one(d, a),
        (Ty::One(d), Ty::Maybe(a)) => one(d, a),
        (Ty::Maybe(d), Ty::One(a)) => a == Kind::None || one(d, a),
        (Ty::Maybe(d), Ty::Maybe(a)) => one(d, a),
    }
}

/// The type of `a` or `b` when both are possible (e.g. the two branches of `? :`).
pub fn join(a: Ty, b: Ty) -> Ty {
    if a == b {
        a
    } else {
        Ty::Any
    }
}

fn op_text(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Mod => "%",
        BinOp::Pow => "**",
        BinOp::IntDiv => "div",
        BinOp::Eq => "==",
        BinOp::NotEq => "!=",
        BinOp::Lt => "<",
        BinOp::Gt => ">",
        BinOp::LtEq => "<=",
        BinOp::GtEq => ">=",
        BinOp::And => "and",
        BinOp::Or => "or",
        BinOp::In => "in",
        BinOp::Coalesce => "??",
        BinOp::Pipe => "|>",
    }
}

fn numeric(k: Kind) -> bool {
    matches!(k, Kind::Int | Kind::Decimal)
}

/// Result type of a binary operator (not `and`, `or`, `??`, `|>`), or the
/// same error message the interpreter would give.
pub fn binary_result(op: BinOp, l: Ty, r: Ty) -> Result<Ty, String> {
    let boolean = Ty::One(Kind::Bool);
    match op {
        BinOp::Eq | BinOp::NotEq => Ok(boolean),
        BinOp::Lt | BinOp::Gt | BinOp::LtEq | BinOp::GtEq => match (l, r) {
            (Ty::One(a), Ty::One(b)) => {
                if (numeric(a) && numeric(b)) || (a == Kind::Str && b == Kind::Str) {
                    Ok(boolean)
                } else {
                    Err(format!("cannot compare {} with {}", a.name(), b.name()))
                }
            }
            _ => Ok(boolean),
        },
        BinOp::In => {
            if let (Ty::One(item), Ty::One(container)) = (l, r) {
                let ok = match container {
                    Kind::List | Kind::Group => true,
                    Kind::Str => item == Kind::Str,
                    Kind::Range => item == Kind::Int,
                    _ => false,
                };
                if !ok {
                    return Err(format!(
                        "`in` cannot look for {} inside {}",
                        item.name(),
                        container.name()
                    ));
                }
            }
            Ok(boolean)
        }
        BinOp::Add
        | BinOp::Sub
        | BinOp::Mul
        | BinOp::Div
        | BinOp::Mod
        | BinOp::Pow
        | BinOp::IntDiv => {
            let (Ty::One(a), Ty::One(b)) = (l, r) else {
                return Ok(Ty::Any);
            };
            let int = Ty::One(Kind::Int);
            let dec = Ty::One(Kind::Decimal);
            match (a, b) {
                (Kind::Int, Kind::Int) => Ok(match op {
                    BinOp::Div => dec,
                    BinOp::Pow => Ty::Any, // a negative exponent gives a decimal
                    _ => int,
                }),
                (x, y) if numeric(x) && numeric(y) => Ok(dec),
                (Kind::Str, Kind::Str) if op == BinOp::Add => Ok(Ty::One(Kind::Str)),
                (Kind::List, Kind::List) if op == BinOp::Add => Ok(Ty::One(Kind::List)),
                _ => {
                    let hint = if op == BinOp::Add && (a == Kind::Str || b == Kind::Str) {
                        " (to join text with other values use \"{...}\" or !to(word, x))"
                    } else {
                        ""
                    };
                    Err(format!(
                        "cannot use `{}` with {} and {}{}",
                        op_text(op),
                        a.name(),
                        b.name(),
                        hint
                    ))
                }
            }
        }
        BinOp::And | BinOp::Or | BinOp::Coalesce | BinOp::Pipe => Ok(Ty::Any),
    }
}
