//! Arithmetic, comparison, indexing and conversions on values.

use crate::error::{err, R};
use crate::value::{values_equal, Value};
use delix_ast::{BinOp, Span};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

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

/// Apply a binary operator to two values (not `and`, `or`, `??`, `|>`).
pub fn binary_op(op: BinOp, l: Value, r: Value, span: Span) -> R<Value> {
    match op {
        BinOp::Eq => Ok(Value::Bool(values_equal(&l, &r))),
        BinOp::NotEq => Ok(Value::Bool(!values_equal(&l, &r))),
        BinOp::Lt | BinOp::Gt | BinOp::LtEq | BinOp::GtEq => compare(op, &l, &r, span),
        BinOp::In => contains(&l, &r, span),
        BinOp::Add
        | BinOp::Sub
        | BinOp::Mul
        | BinOp::Div
        | BinOp::Mod
        | BinOp::Pow
        | BinOp::IntDiv => arithmetic(op, &l, &r, span),
        BinOp::And | BinOp::Or | BinOp::Coalesce | BinOp::Pipe => {
            err("internal error: operator handled elsewhere", span)
        }
    }
}

fn compare(op: BinOp, l: &Value, r: &Value, span: Span) -> R<Value> {
    let ord: Option<Ordering> = match (l, r) {
        (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
        (Value::Int(a), Value::Decimal(b)) => (*a as f64).partial_cmp(b),
        (Value::Decimal(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
        (Value::Decimal(a), Value::Decimal(b)) => a.partial_cmp(b),
        (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
        _ => {
            return err(
                format!("cannot compare {} with {}", l.type_name(), r.type_name()),
                span,
            );
        }
    };
    let Some(ord) = ord else {
        return Ok(Value::Bool(false));
    };
    let result = match op {
        BinOp::Lt => ord == Ordering::Less,
        BinOp::Gt => ord == Ordering::Greater,
        BinOp::LtEq => ord != Ordering::Greater,
        _ => ord != Ordering::Less,
    };
    Ok(Value::Bool(result))
}

fn contains(item: &Value, container: &Value, span: Span) -> R<Value> {
    match (item, container) {
        (_, Value::List(items)) => Ok(Value::Bool(
            items.borrow().iter().any(|v| values_equal(v, item)),
        )),
        (_, Value::Group(items)) => Ok(Value::Bool(items.iter().any(|v| values_equal(v, item)))),
        (Value::Str(a), Value::Str(b)) => Ok(Value::Bool(b.contains(a.as_str()))),
        (Value::Int(x), Value::Range(a, b)) => Ok(Value::Bool((*a..*b).contains(x))),
        _ => err(
            format!(
                "`in` cannot look for {} inside {}",
                item.type_name(),
                container.type_name()
            ),
            span,
        ),
    }
}

fn arithmetic(op: BinOp, l: &Value, r: &Value, span: Span) -> R<Value> {
    match (l, r) {
        (Value::Int(a), Value::Int(b)) => int_arith(op, *a, *b, span),
        (Value::Int(a), Value::Decimal(b)) => decimal_arith(op, *a as f64, *b, span),
        (Value::Decimal(a), Value::Int(b)) => decimal_arith(op, *a, *b as f64, span),
        (Value::Decimal(a), Value::Decimal(b)) => decimal_arith(op, *a, *b, span),
        (Value::Str(a), Value::Str(b)) if op == BinOp::Add => Ok(Value::Str(format!("{a}{b}"))),
        (Value::List(a), Value::List(b)) if op == BinOp::Add => {
            let mut items = a.borrow().clone();
            items.extend(b.borrow().iter().cloned());
            Ok(Value::List(Rc::new(RefCell::new(items))))
        }
        _ => {
            let text_involved = matches!(l, Value::Str(_)) || matches!(r, Value::Str(_));
            let hint = if op == BinOp::Add && text_involved {
                " (to join text with other values use \"{...}\" or !to(word, x))"
            } else {
                ""
            };
            err(
                format!(
                    "cannot use `{}` with {} and {}{}",
                    op_text(op),
                    l.type_name(),
                    r.type_name(),
                    hint
                ),
                span,
            )
        }
    }
}

fn overflow<T>(span: Span) -> R<T> {
    err("number is too large (integer overflow)", span)
}

fn int_arith(op: BinOp, a: i64, b: i64, span: Span) -> R<Value> {
    match op {
        BinOp::Add => match a.checked_add(b) {
            Some(v) => Ok(Value::Int(v)),
            None => overflow(span),
        },
        BinOp::Sub => match a.checked_sub(b) {
            Some(v) => Ok(Value::Int(v)),
            None => overflow(span),
        },
        BinOp::Mul => match a.checked_mul(b) {
            Some(v) => Ok(Value::Int(v)),
            None => overflow(span),
        },
        BinOp::Div => {
            if b == 0 {
                return err("division by zero", span);
            }
            Ok(Value::Decimal(a as f64 / b as f64))
        }
        BinOp::Mod => {
            if b == 0 {
                return err("division by zero", span);
            }
            match a.checked_rem(b) {
                Some(r) => {
                    let fixed = if r != 0 && ((r < 0) != (b < 0)) {
                        r + b
                    } else {
                        r
                    };
                    Ok(Value::Int(fixed))
                }
                None => overflow(span),
            }
        }
        BinOp::IntDiv => {
            if b == 0 {
                return err("division by zero", span);
            }
            match (a.checked_div(b), a.checked_rem(b)) {
                (Some(q), Some(r)) => {
                    let fixed = if r != 0 && ((a < 0) != (b < 0)) {
                        q - 1
                    } else {
                        q
                    };
                    Ok(Value::Int(fixed))
                }
                _ => overflow(span),
            }
        }
        BinOp::Pow => {
            if b >= 0 {
                match u32::try_from(b).ok().and_then(|e| a.checked_pow(e)) {
                    Some(v) => Ok(Value::Int(v)),
                    None => overflow(span),
                }
            } else {
                Ok(Value::Decimal((a as f64).powf(b as f64)))
            }
        }
        _ => err("internal error: not an arithmetic operator", span),
    }
}

fn decimal_arith(op: BinOp, a: f64, b: f64, span: Span) -> R<Value> {
    let v = match op {
        BinOp::Add => a + b,
        BinOp::Sub => a - b,
        BinOp::Mul => a * b,
        BinOp::Div | BinOp::Mod | BinOp::IntDiv if b == 0.0 => {
            return err("division by zero", span);
        }
        BinOp::Div => a / b,
        BinOp::Mod => a - b * (a / b).floor(),
        BinOp::IntDiv => (a / b).floor(),
        BinOp::Pow => a.powf(b),
        _ => return err("internal error: not an arithmetic operator", span),
    };
    Ok(Value::Decimal(v))
}

// ---- indexing ----------------------------------------------------------------

/// Turn a (possibly negative) index into a position inside `len` items.
pub fn list_index(index: &Value, len: usize, span: Span) -> R<usize> {
    let Value::Int(i) = index else {
        return err(
            format!("an index must be a count, found {}", index.type_name()),
            span,
        );
    };
    let len_i = len as i64;
    let k = if *i < 0 { *i + len_i } else { *i };
    if !(0..len_i).contains(&k) {
        return err(format!("index {i} is out of range (length is {len})"), span);
    }
    Ok(k as usize)
}

/// Bounds of a slice `a..b` over `len` items; negative values count from the end.
fn slice_bounds(a: i64, b: i64, len: usize) -> (usize, usize) {
    let l = len as i64;
    let norm = |x: i64| -> usize {
        let y = if x < 0 { x + l } else { x };
        y.clamp(0, l) as usize
    };
    let (s, e) = (norm(a), norm(b));
    if s > e {
        (s, s)
    } else {
        (s, e)
    }
}

/// `target[index]`
pub fn index_value(target: &Value, index: &Value, span: Span) -> R<Value> {
    match (target, index) {
        (Value::List(items), Value::Range(a, b)) => {
            let items = items.borrow();
            let (s, e) = slice_bounds(*a, *b, items.len());
            Ok(Value::List(Rc::new(RefCell::new(items[s..e].to_vec()))))
        }
        (Value::List(items), i) => {
            let items = items.borrow();
            let k = list_index(i, items.len(), span)?;
            Ok(items[k].clone())
        }
        (Value::Group(items), Value::Range(a, b)) => {
            let (s, e) = slice_bounds(*a, *b, items.len());
            Ok(Value::Group(Rc::new(items[s..e].to_vec())))
        }
        (Value::Group(items), i) => {
            let k = list_index(i, items.len(), span)?;
            Ok(items[k].clone())
        }
        (Value::Str(text), Value::Range(a, b)) => {
            let chars: Vec<char> = text.chars().collect();
            let (s, e) = slice_bounds(*a, *b, chars.len());
            Ok(Value::Str(chars[s..e].iter().collect()))
        }
        (Value::Str(text), i) => {
            let chars: Vec<char> = text.chars().collect();
            let k = list_index(i, chars.len(), span)?;
            Ok(Value::Str(chars[k].to_string()))
        }
        (Value::Range(a, b), i) => {
            let len = (*b - *a).max(0) as usize;
            let k = list_index(i, len, span)?;
            Ok(Value::Int(*a + k as i64))
        }
        _ => err(format!("cannot index into a {}", target.type_name()), span),
    }
}

// ---- conversions ---------------------------------------------------------------

fn cannot_convert<T>(v: &Value, to: &str, span: Span) -> R<T> {
    err(format!("cannot turn {} into a {to}", v.repr_short()), span)
}

impl Value {
    /// Short description used in conversion errors.
    fn repr_short(&self) -> String {
        match self {
            Value::Str(_) | Value::Int(_) | Value::Decimal(_) | Value::Bool(_) => {
                format!("{} ({})", self.repr(), self.type_name())
            }
            other => format!("a {}", other.type_name()),
        }
    }
}

/// `!to(type, value)`
pub fn convert(type_name: &str, v: &Value, span: Span) -> R<Value> {
    match type_name {
        "word" => Ok(Value::Str(v.display())),
        "count" => match v {
            Value::Int(_) => Ok(v.clone()),
            Value::Decimal(d) if d.is_finite() && d.abs() < 9.2e18 => {
                Ok(Value::Int(d.trunc() as i64))
            }
            Value::Bool(b) => Ok(Value::Int(i64::from(*b))),
            Value::Str(s) => match s.trim().parse::<i64>() {
                Ok(i) => Ok(Value::Int(i)),
                Err(_) => cannot_convert(v, "count", span),
            },
            _ => cannot_convert(v, "count", span),
        },
        "decimal" => match v {
            Value::Decimal(_) => Ok(v.clone()),
            Value::Int(i) => Ok(Value::Decimal(*i as f64)),
            Value::Str(s) => match s.trim().parse::<f64>() {
                Ok(d) => Ok(Value::Decimal(d)),
                Err(_) => cannot_convert(v, "decimal", span),
            },
            _ => cannot_convert(v, "decimal", span),
        },
        "flag" => match v {
            Value::Bool(_) => Ok(v.clone()),
            Value::Int(i) => Ok(Value::Bool(*i != 0)),
            Value::Str(s) => match s.trim() {
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                _ => cannot_convert(v, "flag", span),
            },
            _ => cannot_convert(v, "flag", span),
        },
        "list" => match v {
            Value::List(_) => Ok(v.clone()),
            Value::Group(items) => Ok(Value::List(Rc::new(RefCell::new(items.to_vec())))),
            Value::Range(a, b) => Ok(Value::List(Rc::new(RefCell::new(
                (*a..*b).map(Value::Int).collect(),
            )))),
            Value::Str(s) => Ok(Value::List(Rc::new(RefCell::new(
                s.chars().map(|c| Value::Str(c.to_string())).collect(),
            )))),
            _ => cannot_convert(v, "list", span),
        },
        other => err(
            format!("`!to` cannot convert to `{other}` (use word, count, decimal, flag or list)"),
            span,
        ),
    }
}
