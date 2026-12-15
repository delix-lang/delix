//! The tree-walking evaluator.

use crate::error::{err, R};
use crate::ops::{binary_op, convert, index_value, list_index};
use crate::value::{
    assign_var, coerce, declare_task, declare_var, has_var, lookup_task, lookup_var, new_scope,
    value_is_type, AssignResult, Env, FuncBody, Function, Value,
};
use delix_ast::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::rc::Rc;

/// Deepest allowed nesting of task calls (protects against endless recursion).
const MAX_DEPTH: usize = 2000;

enum Flow {
    Normal,
    Stop(Span),
    Skip(Span),
    Give(Value, Span),
}

pub struct Interpreter {
    /// `Some` when the output is collected instead of printed.
    out: Option<String>,
    input: VecDeque<String>,
    depth: usize,
}

impl Default for Interpreter {
    fn default() -> Self {
        Self::new()
    }
}

fn unsupported<T>(what: &str, milestone: &str, span: Span) -> R<T> {
    err(
        format!("{what} is not supported yet (planned for {milestone})"),
        span,
    )
}

fn assign_binop(op: AssignOp) -> BinOp {
    match op {
        AssignOp::Add => BinOp::Add,
        AssignOp::Sub => BinOp::Sub,
        AssignOp::Mul => BinOp::Mul,
        _ => BinOp::Div,
    }
}

impl Interpreter {
    /// An interpreter that prints to standard output and reads standard input.
    pub fn new() -> Interpreter {
        Interpreter {
            out: None,
            input: VecDeque::new(),
            depth: 0,
        }
    }

    /// An interpreter that collects its output (see [`Interpreter::output`])
    /// and reads `!input` lines from `input`. Useful for tests.
    pub fn capture(input: &str) -> Interpreter {
        Interpreter {
            out: Some(String::new()),
            input: input.lines().map(String::from).collect(),
            depth: 0,
        }
    }

    /// Everything printed so far (only for [`Interpreter::capture`]).
    pub fn output(&self) -> &str {
        self.out.as_deref().unwrap_or("")
    }

    pub fn run(&mut self, program: &Program) -> R<()> {
        let env = new_scope(None);
        let flow = self.exec_stmts(&program.stmts, &env);
        if self.out.is_none() {
            let _ = std::io::stdout().flush();
        }
        match flow? {
            Flow::Normal => Ok(()),
            Flow::Stop(sp) => err("`!stop` can only be used inside a loop", sp),
            Flow::Skip(sp) => err("`!skip` can only be used inside a loop", sp),
            Flow::Give(_, sp) => err("`!give` can only be used inside a `!task`", sp),
        }
    }

    fn write(&mut self, s: &str) {
        match &mut self.out {
            Some(buf) => buf.push_str(s),
            None => print!("{s}"),
        }
    }

    // ---- statements ---------------------------------------------------------

    fn exec_stmts(&mut self, stmts: &[Stmt], env: &Env) -> R<Flow> {
        // Tasks can be used before the line that declares them.
        for s in stmts {
            if let StmtKind::Task(t) = &s.kind {
                self.declare_task_decl(t, env, s.span)?;
            }
        }
        for s in stmts {
            if matches!(s.kind, StmtKind::Task(_)) {
                continue;
            }
            match self.exec_stmt(s, env)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_block(&mut self, block: &Block, env: &Env) -> R<Flow> {
        let scope = new_scope(Some(env.clone()));
        self.exec_stmts(&block.stmts, &scope)
    }

    fn declare_task_decl(&mut self, t: &TaskDecl, env: &Env, span: Span) -> R<()> {
        if t.modifiers.is_async {
            return unsupported("`async` tasks", "M11", span);
        }
        let Some(body) = &t.body else {
            return err(format!("task `{}` has no body", t.name), span);
        };
        let func = Function {
            name: Some(t.name.clone()),
            params: t.params.clone().unwrap_or_default(),
            ret: t.ret.clone(),
            body: FuncBody::Block(body.clone()),
            closure: env.clone(),
        };
        if !declare_task(env, &t.name, Value::Func(Rc::new(func))) {
            return err(
                format!("task `{}` is already declared in this scope", t.name),
                span,
            );
        }
        Ok(())
    }

    fn exec_stmt(&mut self, s: &Stmt, env: &Env) -> R<Flow> {
        let span = s.span;
        match &s.kind {
            StmtKind::VarDecl {
                mode,
                name,
                ty,
                value,
            } => {
                let mut v = self.eval(value, env)?;
                if let Some(ty) = ty {
                    v = match coerce(ty, v) {
                        Ok(v) => v,
                        Err(m) => return err(format!("`${name}`: {m}"), value.span),
                    };
                }
                let fixed = *mode == VarMode::Fixed;
                if !declare_var(env, name, v, fixed, ty.clone()) {
                    return err(format!("`${name}` is already declared in this scope"), span);
                }
                Ok(Flow::Normal)
            }
            StmtKind::Assign { target, op, value } => {
                self.exec_assign(target, *op, value, env, span)?;
                Ok(Flow::Normal)
            }
            StmtKind::If {
                branches,
                else_block,
            } => {
                for (cond, block) in branches {
                    if self.eval_cond(cond, env, "a condition")? {
                        return self.exec_block(block, env);
                    }
                }
                match else_block {
                    Some(block) => self.exec_block(block, env),
                    None => Ok(Flow::Normal),
                }
            }
            StmtKind::Repeat { count, body } => {
                let n = match self.eval(count, env)? {
                    Value::Int(n) if n >= 0 => n,
                    Value::Int(_) => {
                        return err("`!repeat` needs a count of 0 or more", count.span)
                    }
                    other => {
                        return err(
                            format!("`!repeat` needs a count, found {}", other.type_name()),
                            count.span,
                        )
                    }
                };
                for _ in 0..n {
                    match self.exec_block(body, env)? {
                        Flow::Normal | Flow::Skip(_) => {}
                        Flow::Stop(_) => break,
                        give @ Flow::Give(..) => return Ok(give),
                    }
                }
                Ok(Flow::Normal)
            }
            StmtKind::While { cond, body } => {
                while self.eval_cond(cond, env, "the condition of `!while`")? {
                    match self.exec_block(body, env)? {
                        Flow::Normal | Flow::Skip(_) => {}
                        Flow::Stop(_) => break,
                        give @ Flow::Give(..) => return Ok(give),
                    }
                }
                Ok(Flow::Normal)
            }
            StmtKind::Each {
                index,
                item,
                iter,
                body,
            } => {
                let source = self.eval(iter, env)?;
                let items = iterate(&source, iter.span)?;
                for (i, v) in items.enumerate() {
                    let scope = new_scope(Some(env.clone()));
                    if let Some(ix) = index {
                        declare_var(&scope, ix, Value::Int(i as i64), false, None);
                    }
                    declare_var(&scope, item, v, false, None);
                    match self.exec_stmts(&body.stmts, &scope)? {
                        Flow::Normal | Flow::Skip(_) => {}
                        Flow::Stop(_) => break,
                        give @ Flow::Give(..) => return Ok(give),
                    }
                }
                Ok(Flow::Normal)
            }
            StmtKind::Stop => Ok(Flow::Stop(span)),
            StmtKind::Skip => Ok(Flow::Skip(span)),
            StmtKind::Give(value) => {
                let v = match value {
                    Some(e) => self.eval(e, env)?,
                    None => Value::None,
                };
                Ok(Flow::Give(v, span))
            }
            StmtKind::Expr(e) => {
                self.eval(e, env)?;
                Ok(Flow::Normal)
            }
            StmtKind::Task(_) => Ok(Flow::Normal),
            StmtKind::Use(_) => unsupported("`!use`", "M7", span),
            StmtKind::App { .. }
            | StmtKind::Window { .. }
            | StmtKind::Element(_)
            | StmtKind::Part(_)
            | StmtKind::Style(_)
            | StmtKind::Theme(_)
            | StmtKind::Open(_)
            | StmtKind::Close(_) => unsupported("the graphical interface", "M9", span),
            StmtKind::Thing(_) | StmtKind::Rule(_) | StmtKind::Record(_) | StmtKind::Choice(_) => {
                unsupported("things, rules, records and choices", "M6", span)
            }
            StmtKind::Try { .. } | StmtKind::Fail(_) => {
                unsupported("`!try` and `!fail`", "M6", span)
            }
            StmtKind::Spawn(_) | StmtKind::Timer { .. } => {
                unsupported("`!spawn`, `!after` and `!every`", "M11", span)
            }
        }
    }

    fn exec_assign(
        &mut self,
        target: &Expr,
        op: AssignOp,
        value: &Expr,
        env: &Env,
        span: Span,
    ) -> R<()> {
        let rhs = self.eval(value, env)?;
        match &target.kind {
            ExprKind::Var(name) => {
                if op == AssignOp::Set {
                    if has_var(env, name) {
                        self.assign_existing(env, name, rhs, span)
                    } else {
                        declare_var(env, name, rhs, false, None);
                        Ok(())
                    }
                } else {
                    let Some(cur) = lookup_var(env, name) else {
                        return err(format!("unknown variable `${name}`"), target.span);
                    };
                    let new = binary_op(assign_binop(op), cur, rhs, span)?;
                    self.assign_existing(env, name, new, span)
                }
            }
            ExprKind::Index { target: t, index } => {
                let container = self.eval(t, env)?;
                let idx = self.eval(index, env)?;
                match container {
                    Value::List(items) => {
                        let len = items.borrow().len();
                        let k = list_index(&idx, len, index.span)?;
                        let new = if op == AssignOp::Set {
                            rhs
                        } else {
                            let cur = items.borrow()[k].clone();
                            binary_op(assign_binop(op), cur, rhs, span)?
                        };
                        items.borrow_mut()[k] = new;
                        Ok(())
                    }
                    other => err(
                        format!("cannot change the items of a {}", other.type_name()),
                        t.span,
                    ),
                }
            }
            ExprKind::Member { .. } => unsupported("changing a member", "M6", span),
            _ => unsupported("changing a style property", "M9", span),
        }
    }

    fn assign_existing(&mut self, env: &Env, name: &str, value: Value, span: Span) -> R<()> {
        match assign_var(env, name, value) {
            AssignResult::Done => Ok(()),
            AssignResult::Fixed => err(format!("`${name}` is fixed and cannot be changed"), span),
            AssignResult::Missing => err(format!("unknown variable `${name}`"), span),
            AssignResult::Mismatch(m) => err(format!("`${name}`: {m}"), span),
        }
    }

    // ---- expressions --------------------------------------------------------

    fn eval_cond(&mut self, e: &Expr, env: &Env, what: &str) -> R<bool> {
        match self.eval(e, env)? {
            Value::Bool(b) => Ok(b),
            other => err(
                format!(
                    "{what} must be a flag (true or false), found {}",
                    other.type_name()
                ),
                e.span,
            ),
        }
    }

    fn eval(&mut self, e: &Expr, env: &Env) -> R<Value> {
        let span = e.span;
        match &e.kind {
            ExprKind::Int(i) => Ok(Value::Int(*i)),
            ExprKind::Decimal(d) => Ok(Value::Decimal(*d)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::None => Ok(Value::None),
            ExprKind::Str(pieces) => {
                let mut out = String::new();
                for p in pieces {
                    match p {
                        StrPiece::Text(t) => out.push_str(t),
                        StrPiece::Expr(x) => out.push_str(&self.eval(x, env)?.display()),
                    }
                }
                Ok(Value::Str(out))
            }
            ExprKind::Var(name) => match lookup_var(env, name) {
                Some(v) => Ok(v),
                None => err(
                    format!("unknown variable `${name}` (create it first with `${name} <- value`)"),
                    span,
                ),
            },
            ExprKind::Ident(name) => match lookup_task(env, name) {
                Some(v) => Ok(v),
                None => err(format!("unknown name `{name}`"), span),
            },
            ExprKind::Group(items) => {
                let mut out = Vec::with_capacity(items.len());
                for i in items {
                    out.push(self.eval(i, env)?);
                }
                Ok(Value::Group(Rc::new(out)))
            }
            ExprKind::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for i in items {
                    out.push(self.eval(i, env)?);
                }
                Ok(Value::List(Rc::new(RefCell::new(out))))
            }
            ExprKind::Unary { op, expr } => {
                let v = self.eval(expr, env)?;
                match (op, v) {
                    (UnOp::Neg, Value::Int(i)) => match i.checked_neg() {
                        Some(n) => Ok(Value::Int(n)),
                        None => err("number is too large (integer overflow)", span),
                    },
                    (UnOp::Neg, Value::Decimal(d)) => Ok(Value::Decimal(-d)),
                    (UnOp::Neg, other) => {
                        err(format!("cannot negate a {}", other.type_name()), span)
                    }
                    (UnOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                    (UnOp::Not, other) => err(
                        format!("`not` needs a flag, found {}", other.type_name()),
                        span,
                    ),
                }
            }
            ExprKind::Binary { op, lhs, rhs } => self.eval_binary(*op, lhs, rhs, env, span),
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let a = self.eval(start, env)?;
                let b = self.eval(end, env)?;
                match (a, b) {
                    (Value::Int(a), Value::Int(b)) => {
                        let end = if *inclusive {
                            match b.checked_add(1) {
                                Some(x) => x,
                                None => return err("number is too large (integer overflow)", span),
                            }
                        } else {
                            b
                        };
                        Ok(Value::Range(a, end))
                    }
                    (a, b) => err(
                        format!(
                            "a range needs two counts, found {} and {}",
                            a.type_name(),
                            b.type_name()
                        ),
                        span,
                    ),
                }
            }
            ExprKind::Ternary {
                cond,
                then,
                otherwise,
            } => {
                if self.eval_cond(cond, env, "the condition of `? :`")? {
                    self.eval(then, env)
                } else {
                    self.eval(otherwise, env)
                }
            }
            ExprKind::Is { expr, ty } => {
                let v = self.eval(expr, env)?;
                if ty.optional && matches!(v, Value::None) {
                    return Ok(Value::Bool(true));
                }
                match value_is_type(&v, &ty.name) {
                    Some(b) => Ok(Value::Bool(b)),
                    None => err(format!("unknown type `{}`", ty.name), ty.span),
                }
            }
            ExprKind::Call { callee, args } => {
                let func = self.resolve_callee(callee, env)?;
                let (positional, named) = self.eval_args(args, env)?;
                self.call_function(&func, positional, named, span)
            }
            ExprKind::Index { target, index } => {
                let t = self.eval(target, env)?;
                let i = self.eval(index, env)?;
                index_value(&t, &i, span)
            }
            ExprKind::Lambda { params, body } => {
                let params = params
                    .iter()
                    .map(|name| Param {
                        name: name.clone(),
                        ty: None,
                        default: None,
                        variadic: false,
                        span,
                    })
                    .collect();
                Ok(Value::Func(Rc::new(Function {
                    name: None,
                    params,
                    ret: None,
                    body: FuncBody::Expr((**body).clone()),
                    closure: env.clone(),
                })))
            }
            ExprKind::Command { name, args } => self.eval_command(name, args.as_deref(), env, span),
            ExprKind::Quantity { .. } => {
                unsupported("values with units such as `500ms`", "M10", span)
            }
            ExprKind::Color(_) => unsupported("colors", "M9", span),
            ExprKind::Map(_) => unsupported("maps", "M5", span),
            ExprKind::Match { .. } => unsupported("`!match`", "M5", span),
            ExprKind::Member { .. } => {
                unsupported("members and methods such as `.name`", "M5", span)
            }
            ExprKind::StyleMember { .. } => {
                unsupported("style properties such as `$a~ink`", "M9", span)
            }
            ExprKind::With { .. } | ExprKind::New { .. } | ExprKind::Me | ExprKind::Base => {
                unsupported("things and records", "M6", span)
            }
            ExprKind::Wait(_) => unsupported("`!wait`", "M11", span),
            ExprKind::Error => err("internal error: the program has a syntax error", span),
        }
    }

    fn eval_binary(
        &mut self,
        op: BinOp,
        lhs: &Expr,
        rhs: &Expr,
        env: &Env,
        span: Span,
    ) -> R<Value> {
        match op {
            BinOp::And => {
                if !self.eval_cond(lhs, env, "an operand of `and`")? {
                    return Ok(Value::Bool(false));
                }
                Ok(Value::Bool(self.eval_cond(
                    rhs,
                    env,
                    "an operand of `and`",
                )?))
            }
            BinOp::Or => {
                if self.eval_cond(lhs, env, "an operand of `or`")? {
                    return Ok(Value::Bool(true));
                }
                Ok(Value::Bool(self.eval_cond(
                    rhs,
                    env,
                    "an operand of `or`",
                )?))
            }
            BinOp::Coalesce => {
                let l = self.eval(lhs, env)?;
                if matches!(l, Value::None) {
                    self.eval(rhs, env)
                } else {
                    Ok(l)
                }
            }
            BinOp::Pipe => {
                let l = self.eval(lhs, env)?;
                match &rhs.kind {
                    ExprKind::Call { callee, args } => {
                        let func = self.resolve_callee(callee, env)?;
                        let (mut positional, named) = self.eval_args(args, env)?;
                        positional.insert(0, l);
                        self.call_function(&func, positional, named, span)
                    }
                    _ => {
                        let target = match &rhs.kind {
                            ExprKind::Ident(_) => self.resolve_callee(rhs, env)?,
                            _ => {
                                let v = self.eval(rhs, env)?;
                                self.callable(v, rhs.span)?
                            }
                        };
                        self.call_function(&target, vec![l], Vec::new(), span)
                    }
                }
            }
            _ => {
                let l = self.eval(lhs, env)?;
                let r = self.eval(rhs, env)?;
                binary_op(op, l, r, span)
            }
        }
    }

    // ---- calls ----------------------------------------------------------------

    fn callable(&self, v: Value, span: Span) -> R<Rc<Function>> {
        match v {
            Value::Func(f) => Ok(f),
            other => err(
                format!("cannot call a value of type {}", other.type_name()),
                span,
            ),
        }
    }

    fn resolve_callee(&mut self, callee: &Expr, env: &Env) -> R<Rc<Function>> {
        match &callee.kind {
            ExprKind::Ident(name) => match lookup_task(env, name) {
                Some(v) => self.callable(v, callee.span),
                None => err(format!("unknown task `{name}`"), callee.span),
            },
            ExprKind::Member { .. } => unsupported("methods such as `.name()`", "M5", callee.span),
            _ => {
                let v = self.eval(callee, env)?;
                self.callable(v, callee.span)
            }
        }
    }

    #[allow(clippy::type_complexity)]
    fn eval_args(
        &mut self,
        args: &[Arg],
        env: &Env,
    ) -> R<(Vec<Value>, Vec<(String, Value, Span)>)> {
        let mut positional = Vec::new();
        let mut named: Vec<(String, Value, Span)> = Vec::new();
        for a in args {
            let v = self.eval(&a.value, env)?;
            match &a.name {
                Some(n) => named.push((n.clone(), v, a.value.span)),
                None => {
                    if !named.is_empty() {
                        return err(
                            "positional arguments must come before named arguments",
                            a.value.span,
                        );
                    }
                    positional.push(v);
                }
            }
        }
        Ok((positional, named))
    }

    fn call_function(
        &mut self,
        func: &Rc<Function>,
        positional: Vec<Value>,
        mut named: Vec<(String, Value, Span)>,
        span: Span,
    ) -> R<Value> {
        if self.depth >= MAX_DEPTH {
            return err(
                "too many nested calls (is there an endless recursion?)",
                span,
            );
        }
        let fname = func.name.clone().unwrap_or_else(|| "lambda".to_string());
        if let Some((n, _, sp)) = named
            .iter()
            .find(|(n, _, _)| !func.params.iter().any(|p| p.name == *n))
        {
            return err(format!("`{fname}` has no argument called `{n}`"), *sp);
        }
        let scope = new_scope(Some(func.closure.clone()));
        let mut pos = positional.into_iter();
        for p in &func.params {
            let value = if p.variadic {
                let mut items = Vec::new();
                for v in pos.by_ref() {
                    items.push(match &p.ty {
                        Some(ty) => match coerce(ty, v) {
                            Ok(v) => v,
                            Err(m) => {
                                return err(
                                    format!("argument `{}` of `{fname}`: {m}", p.name),
                                    span,
                                )
                            }
                        },
                        None => v,
                    });
                }
                Value::List(Rc::new(RefCell::new(items)))
            } else if let Some(v) = pos.next() {
                v
            } else if let Some(i) = named.iter().position(|(n, _, _)| *n == p.name) {
                named.remove(i).1
            } else if let Some(d) = &p.default {
                self.eval(d, &scope)?
            } else {
                return err(
                    format!("missing argument `{}` when calling `{fname}`", p.name),
                    span,
                );
            };
            let value = match &p.ty {
                Some(ty) if !p.variadic => match coerce(ty, value) {
                    Ok(v) => v,
                    Err(m) => return err(format!("argument `{}` of `{fname}`: {m}", p.name), span),
                },
                _ => value,
            };
            let slot_ty = if p.variadic { None } else { p.ty.clone() };
            declare_var(&scope, &p.name, value, false, slot_ty);
        }
        if pos.next().is_some() {
            return err(
                format!(
                    "`{fname}` takes {} argument(s) but more were given",
                    func.params.len()
                ),
                span,
            );
        }
        if let Some((n, _, sp)) = named.first() {
            let msg = if func.params.iter().any(|p| p.name == *n) {
                format!("argument `{n}` was given twice")
            } else {
                format!("`{fname}` has no argument called `{n}`")
            };
            return err(msg, *sp);
        }

        self.depth += 1;
        let result = self.run_body(func, &scope, span);
        self.depth -= 1;
        let value = result?;
        match &func.ret {
            Some(ty) => match coerce(ty, value) {
                Ok(v) => Ok(v),
                Err(m) => err(format!("task `{fname}` should give a value: {m}"), span),
            },
            None => Ok(value),
        }
    }

    fn run_body(&mut self, func: &Function, scope: &Env, span: Span) -> R<Value> {
        match &func.body {
            FuncBody::Expr(e) => self.eval(e, scope),
            FuncBody::Block(b) => match self.exec_stmts(&b.stmts, scope)? {
                Flow::Normal => Ok(Value::None),
                Flow::Give(v, _) => Ok(v),
                Flow::Stop(sp) => err("`!stop` can only be used inside a loop", sp),
                Flow::Skip(sp) => err("`!skip` can only be used inside a loop", sp),
            },
        }
        .map_err(|mut e| {
            if e.span == Span::default() {
                e.span = span;
            }
            e
        })
    }

    // ---- built-in commands ------------------------------------------------------

    fn eval_command(
        &mut self,
        name: &str,
        args: Option<&[Arg]>,
        env: &Env,
        span: Span,
    ) -> R<Value> {
        let args = args.unwrap_or(&[]);
        if let Some(a) = args.iter().find(|a| a.name.is_some()) {
            return err(
                format!("`!{name}` does not take named arguments"),
                a.value.span,
            );
        }
        match name {
            "print" => {
                let mut parts = Vec::new();
                for a in args {
                    parts.push(self.eval(&a.value, env)?.display());
                }
                let mut line = parts.join(" ");
                line.push('\n');
                self.write(&line);
                Ok(Value::None)
            }
            "len" => {
                let v = self.eval_one(name, args, env, span)?;
                match v {
                    Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
                    Value::List(items) => Ok(Value::Int(items.borrow().len() as i64)),
                    Value::Group(items) => Ok(Value::Int(items.len() as i64)),
                    Value::Range(a, b) => Ok(Value::Int((b - a).max(0))),
                    other => err(
                        format!(
                            "`!len` needs a word, list or range, found {}",
                            other.type_name()
                        ),
                        span,
                    ),
                }
            }
            "type" => {
                let v = self.eval_one(name, args, env, span)?;
                Ok(Value::Str(v.type_name().to_string()))
            }
            "to" => {
                if args.len() != 2 {
                    return err("`!to` needs a type and a value, e.g. `!to(word, $x)`", span);
                }
                let ExprKind::Ident(type_name) = &args[0].value.kind else {
                    return err(
                        "the first argument of `!to` must be a type name such as `word` or `count`",
                        args[0].value.span,
                    );
                };
                let v = self.eval(&args[1].value, env)?;
                convert(type_name, &v, span)
            }
            "range" => {
                let mut nums = Vec::new();
                for a in args {
                    match self.eval(&a.value, env)? {
                        Value::Int(i) => nums.push(i),
                        other => {
                            return err(
                                format!("`!range` needs counts, found {}", other.type_name()),
                                a.value.span,
                            )
                        }
                    }
                }
                match nums.as_slice() {
                    [n] => Ok(Value::Range(0, *n)),
                    [a, b] => Ok(Value::Range(*a, *b)),
                    _ => err(
                        "`!range` needs one or two counts, e.g. `!range(5)` or `!range(2, 8)`",
                        span,
                    ),
                }
            }
            "input" => {
                if args.len() > 1 {
                    return err("`!input` takes at most one argument (the prompt)", span);
                }
                if let Some(a) = args.first() {
                    let prompt = self.eval(&a.value, env)?.display();
                    self.write(&prompt);
                    if self.out.is_none() {
                        let _ = std::io::stdout().flush();
                    }
                }
                let line = if self.out.is_some() {
                    self.input.pop_front().unwrap_or_default()
                } else {
                    let mut buf = String::new();
                    let _ = std::io::stdin().lock().read_line(&mut buf);
                    buf.trim_end_matches(['\n', '\r']).to_string()
                };
                Ok(Value::Str(line))
            }
            other => err(format!("unknown command `!{other}`"), span),
        }
    }

    fn eval_one(&mut self, name: &str, args: &[Arg], env: &Env, span: Span) -> R<Value> {
        if args.len() != 1 {
            return err(format!("`!{name}` needs exactly one argument"), span);
        }
        self.eval(&args[0].value, env)
    }
}

/// The values a `!each` loop walks over.
fn iterate(v: &Value, span: Span) -> R<Box<dyn Iterator<Item = Value>>> {
    match v {
        Value::List(items) => Ok(Box::new(items.borrow().clone().into_iter())),
        Value::Group(items) => {
            let items = items.clone();
            Ok(Box::new((0..items.len()).map(move |i| items[i].clone())))
        }
        Value::Range(a, b) => Ok(Box::new((*a..*b).map(Value::Int))),
        Value::Str(s) => Ok(Box::new(
            s.chars()
                .map(|c| Value::Str(c.to_string()))
                .collect::<Vec<_>>()
                .into_iter(),
        )),
        other => err(
            format!("`!each` cannot walk over a {}", other.type_name()),
            span,
        ),
    }
}
