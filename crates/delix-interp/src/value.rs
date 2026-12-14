//! Runtime values and variable scopes.

use delix_ast::{Block, Expr, Param, TypeRef};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The body of a task or a lambda.
pub enum FuncBody {
    Block(Block),
    Expr(Expr),
}

/// A task or lambda together with the scope it was created in.
pub struct Function {
    pub name: Option<String>,
    pub params: Vec<Param>,
    pub ret: Option<TypeRef>,
    pub body: FuncBody,
    pub closure: Env,
}

#[derive(Clone)]
pub enum Value {
    None,
    Bool(bool),
    Int(i64),
    Decimal(f64),
    Str(String),
    List(Rc<RefCell<Vec<Value>>>),
    /// A fixed group such as `(10, 20)`.
    Group(Rc<Vec<Value>>),
    /// `start..end` where `end` is not included.
    Range(i64, i64),
    Func(Rc<Function>),
}

pub fn format_decimal(d: f64) -> String {
    if d.is_finite() && d.fract() == 0.0 && d.abs() < 1e15 {
        format!("{d:.1}")
    } else {
        format!("{d}")
    }
}

impl Value {
    /// The Delix name of the type.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::None => "none",
            Value::Bool(_) => "flag",
            Value::Int(_) => "count",
            Value::Decimal(_) => "decimal",
            Value::Str(_) => "word",
            Value::List(_) => "list",
            Value::Group(_) => "group",
            Value::Range(_, _) => "range",
            Value::Func(_) => "task",
        }
    }

    /// Text shown by `!print` and by string interpolation.
    pub fn display(&self) -> String {
        match self {
            Value::Str(s) => s.clone(),
            other => other.repr(),
        }
    }

    /// Text shown inside lists (words are quoted).
    pub fn repr(&self) -> String {
        match self {
            Value::None => "none".to_string(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Decimal(d) => format_decimal(*d),
            Value::Str(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")),
            Value::List(items) => {
                let parts: Vec<String> = items.borrow().iter().map(|v| v.repr()).collect();
                format!("{{{}}}", parts.join(", "))
            }
            Value::Group(items) => {
                let parts: Vec<String> = items.iter().map(|v| v.repr()).collect();
                if parts.len() == 1 {
                    format!("({},)", parts[0])
                } else {
                    format!("({})", parts.join(", "))
                }
            }
            Value::Range(a, b) => format!("{a}..{b}"),
            Value::Func(f) => match &f.name {
                Some(n) => format!("<task {n}>"),
                None => "<lambda>".to_string(),
            },
        }
    }
}

pub fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::None, Value::None) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Decimal(x), Value::Decimal(y)) => x == y,
        (Value::Int(x), Value::Decimal(y)) => (*x as f64) == *y,
        (Value::Decimal(x), Value::Int(y)) => *x == (*y as f64),
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Range(a1, a2), Value::Range(b1, b2)) => a1 == b1 && a2 == b2,
        (Value::List(x), Value::List(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let (x, y) = (x.borrow(), y.borrow());
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| values_equal(p, q))
        }
        (Value::Group(x), Value::Group(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| values_equal(p, q))
        }
        (Value::Func(x), Value::Func(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

// ---- types -----------------------------------------------------------------

/// Does `v` have the built-in type `name`? `None` if `name` is not a built-in type.
pub fn value_is_type(v: &Value, name: &str) -> Option<bool> {
    Some(match name {
        "any" => true,
        "count" => matches!(v, Value::Int(_)),
        "decimal" => matches!(v, Value::Decimal(_)),
        "word" => matches!(v, Value::Str(_)),
        "flag" => matches!(v, Value::Bool(_)),
        "none" => matches!(v, Value::None),
        "list" => matches!(v, Value::List(_)),
        "group" => matches!(v, Value::Group(_)),
        "range" => matches!(v, Value::Range(_, _)),
        "task" => matches!(v, Value::Func(_)),
        _ => return None,
    })
}

/// Check a value against a type annotation. A `count` is accepted where a
/// `decimal` is expected and converted. Names that are not built-in types
/// (user types, generics) are not checked yet.
pub fn coerce(ty: &TypeRef, v: Value) -> Result<Value, String> {
    if ty.optional && matches!(v, Value::None) {
        return Ok(v);
    }
    match value_is_type(&v, &ty.name) {
        None | Some(true) => Ok(v),
        Some(false) => match (&v, ty.name.as_str()) {
            (Value::Int(i), "decimal") => Ok(Value::Decimal(*i as f64)),
            _ => Err(format!(
                "expected {}, found {}",
                ty.to_text(),
                v.type_name()
            )),
        },
    }
}

// ---- scopes ----------------------------------------------------------------

pub struct Slot {
    pub value: Value,
    pub fixed: bool,
    pub ty: Option<TypeRef>,
}

pub struct Scope {
    vars: HashMap<String, Slot>,
    tasks: HashMap<String, Value>,
    parent: Option<Env>,
}

pub type Env = Rc<RefCell<Scope>>;

pub fn new_scope(parent: Option<Env>) -> Env {
    Rc::new(RefCell::new(Scope {
        vars: HashMap::new(),
        tasks: HashMap::new(),
        parent,
    }))
}

fn parent_of(scope: &Env) -> Option<Env> {
    scope.borrow().parent.clone()
}

/// Find a variable in this scope or any enclosing one.
pub fn lookup_var(env: &Env, name: &str) -> Option<Value> {
    let mut current = Some(env.clone());
    while let Some(scope) = current {
        if let Some(slot) = scope.borrow().vars.get(name) {
            return Some(slot.value.clone());
        }
        current = parent_of(&scope);
    }
    None
}

/// Find a task in this scope or any enclosing one.
pub fn lookup_task(env: &Env, name: &str) -> Option<Value> {
    let mut current = Some(env.clone());
    while let Some(scope) = current {
        if let Some(v) = scope.borrow().tasks.get(name) {
            return Some(v.clone());
        }
        current = parent_of(&scope);
    }
    None
}

pub fn has_var(env: &Env, name: &str) -> bool {
    let mut current = Some(env.clone());
    while let Some(scope) = current {
        if scope.borrow().vars.contains_key(name) {
            return true;
        }
        current = parent_of(&scope);
    }
    false
}

pub enum AssignResult {
    Done,
    Fixed,
    Missing,
    Mismatch(String),
}

/// Change an existing variable (in this scope or an enclosing one).
pub fn assign_var(env: &Env, name: &str, value: Value) -> AssignResult {
    let mut current = Some(env.clone());
    while let Some(scope) = current {
        {
            let mut s = scope.borrow_mut();
            if let Some(slot) = s.vars.get_mut(name) {
                if slot.fixed {
                    return AssignResult::Fixed;
                }
                let v = match &slot.ty {
                    Some(ty) => match coerce(ty, value) {
                        Ok(v) => v,
                        Err(m) => return AssignResult::Mismatch(m),
                    },
                    None => value,
                };
                slot.value = v;
                return AssignResult::Done;
            }
        }
        current = parent_of(&scope);
    }
    AssignResult::Missing
}

/// Create a variable in this scope. Returns false if the name already exists here.
pub fn declare_var(env: &Env, name: &str, value: Value, fixed: bool, ty: Option<TypeRef>) -> bool {
    let mut s = env.borrow_mut();
    if s.vars.contains_key(name) {
        return false;
    }
    s.vars.insert(name.to_string(), Slot { value, fixed, ty });
    true
}

/// Create a task in this scope. Returns false if the name already exists here.
pub fn declare_task(env: &Env, name: &str, value: Value) -> bool {
    let mut s = env.borrow_mut();
    if s.tasks.contains_key(name) {
        return false;
    }
    s.tasks.insert(name.to_string(), value);
    true
}
