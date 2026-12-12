//! Compact S-expression rendering, used by tests and debugging tools.

use crate::*;
use std::fmt::Write;

impl TypeRef {
    pub fn to_text(&self) -> String {
        let mut s = self.name.clone();
        if !self.args.is_empty() {
            let inner: Vec<String> = self.args.iter().map(|a| a.to_text()).collect();
            let _ = write!(s, "<{}>", inner.join(", "));
        }
        if self.optional {
            s.push('?');
        }
        s
    }
}

fn args_text(args: &[Arg]) -> String {
    args.iter()
        .map(|a| match &a.name {
            Some(n) => format!(" {n}:{}", a.value.to_sexpr()),
            None => format!(" {}", a.value.to_sexpr()),
        })
        .collect()
}

fn unit_text(u: Unit) -> &'static str {
    match u {
        Unit::Px => "px",
        Unit::Ms => "ms",
        Unit::S => "s",
        Unit::Pct => "pct",
        Unit::Deg => "deg",
    }
}

fn bin_text(op: BinOp) -> &'static str {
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

impl Expr {
    /// Fully parenthesised rendering that makes precedence visible.
    pub fn to_sexpr(&self) -> String {
        match &self.kind {
            ExprKind::Int(v) => v.to_string(),
            ExprKind::Decimal(v) => format!("{v:?}"),
            ExprKind::Quantity { value, unit } => format!("{value}{}", unit_text(*unit)),
            ExprKind::Color(c) => format!("#{c:08x}"),
            ExprKind::Str(parts) => {
                let mut s = String::from("\"");
                for p in parts {
                    match p {
                        StrPiece::Text(t) => s.push_str(t),
                        StrPiece::Expr(e) => {
                            let _ = write!(s, "{{{}}}", e.to_sexpr());
                        }
                    }
                }
                s.push('"');
                s
            }
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::None => "none".into(),
            ExprKind::Me => "me".into(),
            ExprKind::Base => "base".into(),
            ExprKind::Var(n) => format!("${n}"),
            ExprKind::Ident(n) => n.clone(),
            ExprKind::Group(items) => {
                let inner: Vec<String> = items.iter().map(|e| e.to_sexpr()).collect();
                format!("(group {})", inner.join(" ")).replace("(group )", "(group)")
            }
            ExprKind::List(items) => {
                let inner: Vec<String> = items.iter().map(|e| e.to_sexpr()).collect();
                format!("(list {})", inner.join(" ")).replace("(list )", "(list)")
            }
            ExprKind::Map(entries) => {
                let inner: Vec<String> = entries
                    .iter()
                    .map(|(k, v)| format!("{}:{}", k.to_sexpr(), v.to_sexpr()))
                    .collect();
                format!("(map {})", inner.join(" ")).replace("(map )", "(map)")
            }
            ExprKind::Unary { op, expr } => {
                let o = if *op == UnOp::Neg { "neg" } else { "not" };
                format!("({o} {})", expr.to_sexpr())
            }
            ExprKind::Binary { op, lhs, rhs } => {
                format!("({} {} {})", bin_text(*op), lhs.to_sexpr(), rhs.to_sexpr())
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let o = if *inclusive { "..=" } else { ".." };
                format!("({o} {} {})", start.to_sexpr(), end.to_sexpr())
            }
            ExprKind::Ternary {
                cond,
                then,
                otherwise,
            } => format!(
                "(? {} {} {})",
                cond.to_sexpr(),
                then.to_sexpr(),
                otherwise.to_sexpr()
            ),
            ExprKind::Is { expr, ty } => format!("(is {} {})", expr.to_sexpr(), ty.to_text()),
            ExprKind::Call { callee, args } => {
                format!("(call {}{})", callee.to_sexpr(), args_text(args))
            }
            ExprKind::Index { target, index } => {
                format!("(index {} {})", target.to_sexpr(), index.to_sexpr())
            }
            ExprKind::Member { target, name, safe } => {
                let o = if *safe { "?." } else { "." };
                format!("({o} {} {name})", target.to_sexpr())
            }
            ExprKind::StyleMember { target, name } => {
                format!("(~ {} {name})", target.to_sexpr())
            }
            ExprKind::With { target, fields } => {
                format!("(with {}{})", target.to_sexpr(), args_text(fields))
            }
            ExprKind::Lambda { params, body } => {
                let ps: Vec<String> = params.iter().map(|p| format!("${p}")).collect();
                format!("(lambda ({}) {})", ps.join(" "), body.to_sexpr())
            }
            ExprKind::New { ty, args } => format!("(new {}{})", ty.to_text(), args_text(args)),
            ExprKind::Command { name, args } => match args {
                Some(a) => format!("(!{name}{})", args_text(a)),
                None => format!("!{name}"),
            },
            ExprKind::Wait(e) => format!("(wait {})", e.to_sexpr()),
            ExprKind::Match { subject, arms } => {
                format!("(match {} arms={})", subject.to_sexpr(), arms.len())
            }
            ExprKind::Error => "<error>".into(),
        }
    }
}
